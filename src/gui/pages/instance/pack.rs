//! The modpack an instance was made of: its update from its site and its repair.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{column, row};
use iced::{Center, Fill, Task};
use rmlib::extra::curseforge::{BlockedFile, CurseForge, CurseForgeError, ReleaseType};
use rmlib::extra::instances::{
    Instances, KeptReason, PackError, PackEvent, PackPlan, PackRepairOptions, PackUpdateOptions,
    download_curseforge_pack, download_pack_version,
};
use rmlib::extra::modrinth::VersionType;

use super::{InstancePage, Message as Page, Open, form};
use crate::gui::effect::{Do, Effect};
use crate::gui::pages::Env;
use crate::gui::pages::curseforge::{self, Browser};
use crate::gui::strings::{curseforge as cf_words, instance as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::Element;
use crate::gui::widgets::data::badge;
use crate::gui::widgets::dialog::Dialog;
use crate::shared::curseforge::key;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

/// Lines of a plan that are drawn; a pack can have thousands of files.
const SHOWN: usize = 200;

/// What would be done, with the downloaded archive it is read from.
#[derive(Debug, Default)]
pub struct Planned {
    /// `None` if there is nothing newer.
    plan: Option<PackPlan>,
    /// A newer version that is not taken, for a later Minecraft.
    later: Option<String>,
    /// The newer version, if it is only for a browser.
    closed: Vec<BlockedFile>,
    /// Files are missing that CurseForge could not be asked for.
    lacks: bool,
    key_error: Option<String>,
    archive: Option<Arc<(tempfile::TempDir, PathBuf)>>,
}

impl Planned {
    fn blocked(&self) -> &[BlockedFile] {
        let plan = self.plan.as_ref();
        plan.map_or(&self.closed, |plan| &plan.blocked)
    }

    fn verdict(&self, repair: bool) -> Option<&'static str> {
        if !self.closed.is_empty() {
            Some(cf_words::pack_newer())
        } else if self.lacks || !self.blocked().is_empty() {
            None
        } else if repair {
            Some(words::pack_whole())
        } else {
            Some(words::up_to_date())
        }
    }
}

#[derive(Debug)]
pub(super) struct Asked {
    repair: bool,
    /// The downloads were searched too.
    looked: bool,
    asked: u64,
    plan: Option<Outcome<Arc<Planned>>>,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// Whether to repair instead of updating.
    Ask(bool),
    /// Repair with what is among the downloads.
    Finish,
    Look,
    Browser(Browser),
    Planned(u64, Outcome<Arc<Planned>>),
    Apply,
}

async fn repair(
    instances: Instances,
    name: &str,
    client: Outcome<CurseForge>,
    downloads: Option<PathBuf>,
) -> Outcome<Arc<Planned>> {
    let mut options = PackRepairOptions::default();
    let mut key_error = None;
    if instances.is_from_curseforge(name) {
        match client {
            Ok(client) => options.curseforge = Some(client),
            Err(e) => key_error = Some(e),
        }
        options.downloads = downloads;
    }
    let plan = instances.plan_pack_repair(name, &options).await;
    let plan = plan.map_err(error)?;
    let needs_key = plan.kept.iter().any(|k| k.reason == KeptReason::NeedsKey);
    let lacks = needs_key || !instances.awaited_files(name).is_empty();
    Ok(Arc::new(Planned {
        plan: Some(plan),
        lacks: lacks && key_error.is_some(),
        key_error: key_error.filter(|e| lacks || !curseforge::no_key(e)),
        ..Planned::default()
    }))
}

async fn newer(
    instances: &Instances,
    client: &CurseForge,
    name: &str,
    downloads: Option<&Path>,
) -> Outcome<Planned> {
    let found = instances.curseforge_update(client, name, ReleaseType::Release);
    let found = found.await.map_err(error)?;
    let later = found.later_minecraft.map(|file| {
        words::pack_later(
            &clean(&file.display_name),
            &clean(&file.minecraft_versions().join(", ")),
        )
    });
    let mut newer = Planned {
        later,
        ..Planned::default()
    };
    let Some(file) = found.update else {
        return Ok(newer);
    };
    let dir = tempfile::tempdir().map_err(error)?;
    let archive =
        download_curseforge_pack(client, &found.project, &file, dir.path(), downloads).await;
    match archive {
        Ok(archive) => newer.archive = Some(Arc::new((dir, archive))),
        Err(PackError::CurseForge(CurseForgeError::Blocked(file))) => newer.closed = vec![*file],
        Err(e) => return Err(error(e)),
    }
    Ok(newer)
}

async fn update(
    instances: Instances,
    name: &str,
    before: Option<Arc<Planned>>,
    downloads: Option<PathBuf>,
) -> Outcome<Arc<Planned>> {
    let client = key::client()?;
    let newer = match before.filter(|before| before.archive.is_some()) {
        Some(before) => Planned {
            later: before.later.clone(),
            archive: before.archive.clone(),
            ..Planned::default()
        },
        None => newer(&instances, &client, name, downloads.as_deref()).await?,
    };
    let Some(archive) = newer.archive.clone() else {
        return Ok(Arc::new(newer));
    };
    let mut options = PackUpdateOptions::default();
    options.curseforge = Some(client);
    options.downloads = downloads;
    let plan = instances.plan_pack_update(name, &archive.1, &options).await;
    Ok(Arc::new(Planned {
        plan: Some(plan.map_err(error)?),
        ..newer
    }))
}

async fn plan(
    instances: Instances,
    name: String,
    repairs: bool,
    before: Option<Arc<Planned>>,
    downloads: Option<PathBuf>,
) -> Outcome<Arc<Planned>> {
    if repairs {
        return repair(instances, &name, key::client(), downloads).await;
    }
    if instances.is_from_curseforge(&name) {
        return update(instances, &name, before, downloads).await;
    }
    let found = instances.pack_update(&name, VersionType::Release).await;
    let found = found.map_err(error)?;
    let later = found.later_minecraft.map(|v| {
        words::pack_later(
            &clean(&v.version_number),
            &clean(&v.game_versions.join(", ")),
        )
    });
    let Some(version) = found.update else {
        return Ok(Arc::new(Planned {
            later,
            ..Planned::default()
        }));
    };
    let dir = tempfile::tempdir().map_err(error)?;
    let archive = download_pack_version(&version, dir.path()).await;
    let archive = archive.map_err(error)?;
    let options = PackUpdateOptions::default();
    let plan = instances.plan_pack_update(&name, &archive, &options).await;
    Ok(Arc::new(Planned {
        plan: Some(plan.map_err(error)?),
        later,
        archive: Some(Arc::new((dir, archive))),
        ..Planned::default()
    }))
}

impl InstancePage {
    pub(super) fn pack_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        self.menu = None;
        match message {
            Message::Ask(repair) => self.plan_pack(repair, false, None, env),
            Message::Finish => self.plan_pack(true, true, None, env),
            Message::Look => match &self.open {
                Some(Open::Pack(open)) => {
                    let before = open.plan.iter().flatten().next().cloned();
                    self.plan_pack(open.repair, true, before, env)
                }
                _ => Effect::none(),
            },
            Message::Browser(act) => act.effect(),
            Message::Planned(asked, made) => {
                if let Some(Open::Pack(open)) = &mut self.open
                    && open.asked == asked
                {
                    open.plan = Some(made);
                }
                Effect::none()
            }
            Message::Apply => self.apply_pack(env),
        }
    }

    fn plan_pack(
        &mut self,
        repair: bool,
        looked: bool,
        before: Option<Arc<Planned>>,
        env: &Env,
    ) -> Effect<Page> {
        self.asked_plan += 1;
        let asked = self.asked_plan;
        self.open = Some(Open::Pack(Asked {
            repair,
            looked,
            asked,
            plan: None,
        }));
        let (name, instances) = (self.name.clone(), env.instances());
        let downloads = env.searched(looked);
        Do::Run(Task::future(async move {
            let made = match instances() {
                Ok(instances) => plan(instances, name, repair, before, downloads).await,
                Err(e) => Err(e),
            };
            Page::Pack(Message::Planned(asked, made.map_err(|e| clean(&e))))
        }))
        .into()
    }

    fn apply_pack(&mut self, env: &Env) -> Effect<Page> {
        if let Some(refused) = self.refused(env) {
            return refused;
        }
        let Some(Open::Pack(open)) = &self.open else {
            return Effect::none();
        };
        let Some(Ok(planned)) = &open.plan else {
            return Effect::none();
        };
        if planned.plan.as_ref().is_none_or(PackPlan::is_empty) {
            return Effect::none();
        }
        let word = if open.repair {
            words::pack_repair()
        } else {
            words::pack_update()
        };
        let title = format!("{word} {}", sanitize(&self.name));
        let (planned, instances) = (planned.clone(), env.instances());
        self.open = None;
        let job = Job::online(title, Changed::Library, move |progress| async move {
            let Some(plan) = &planned.plan else {
                return Ok(String::new());
            };
            let told = progress.clone();
            let apply = async {
                let instances = instances()?;
                let done = instances.apply_pack(plan, move |event| match event {
                    PackEvent::Downloading { done, total } => {
                        told.stage(words::pack_downloading(done, total));
                    }
                    PackEvent::BackingUpWorld(world) => told.stage(clean(&world)),
                    PackEvent::WorldBackup(world) => {
                        told.stage(words::pack_backup(world.percent().into()));
                    }
                    PackEvent::Installing(file) => {
                        // Files change from here on
                        told.whole(true);
                        told.stage(clean(&file));
                    }
                    _ => {}
                });
                done.await.map_err(error)
            };
            let done = progress.bytes.track(apply).await?;
            Ok(words::pack_done(done.updated, done.added, done.removed))
        })
        .holds(self.game_key());
        Do::Start(job).into()
    }
}

pub(super) fn dialog<'a>(env: &'a Env, open: &'a Asked) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let title = if open.repair {
        words::pack_repair()
    } else {
        words::pack_update()
    };
    let browser = |act| Page::Pack(Message::Browser(act));
    let planned = match &open.plan {
        None => return form(env, title, ui.muted(words::checking()), None),
        Some(Err(e)) => return form(env, title, curseforge::failed(ui, e, browser), None),
        Some(Ok(planned)) => planned,
    };
    let later = planned.later.as_deref().map(|text| ui.muted(text));
    let files = curseforge::blocked(
        ui,
        planned.blocked(),
        &env.downloads(),
        open.looked,
        browser,
        Page::Pack(Message::Look),
    );
    let key_error = planned.key_error.as_deref().map(|e| {
        let title = planned.lacks.then(|| ui.text(cf_words::key_for_rest()));
        column![title, curseforge::failed(ui, e, browser)].spacing(8)
    });
    let Some(plan) = planned.plan.as_ref().filter(|plan| !plan.is_empty()) else {
        let text = planned.verdict(open.repair).map(|text| ui.text(text));
        let body = column![text, later, key_error, files].spacing(12);
        return form(env, title, body, None);
    };
    let mut lines: Vec<(_, &'static str, String)> = Vec::new();
    let steps = [
        (&plan.minecraft, "Minecraft"),
        (&plan.loader, crate::gui::strings::shared::label("Loader")),
    ];
    for (step, what) in steps {
        if let Some(step) = step {
            let text = format!("{what}: {} → {}", step.from, step.to);
            lines.push((
                Some(ui.c.info),
                crate::gui::strings::shared::mark("version"),
                text,
            ));
        }
    }
    // First what of the user is lost
    for file in &plan.replaced {
        let text = format!("{}: {}", file.path, file.reason.as_str());
        lines.push((
            Some(ui.c.warning),
            crate::gui::strings::shared::mark("yours, replaced"),
            text,
        ));
    }
    for file in &plan.removed {
        lines.push((
            Some(ui.c.error),
            crate::gui::strings::shared::mark("remove"),
            file.clone(),
        ));
    }
    for file in &plan.updated {
        let text = if file.file == file.new_file {
            file.file.clone()
        } else {
            format!("{} → {}", file.file, file.new_file)
        };
        lines.push((
            Some(ui.c.info),
            crate::gui::strings::shared::mark("update"),
            text,
        ));
    }
    for file in &plan.added {
        lines.push((
            Some(ui.c.success),
            crate::gui::strings::shared::mark("add"),
            file.clone(),
        ));
    }
    for file in &plan.kept {
        let text = format!("{}: {}", file.path, file.reason.as_str());
        lines.push((None, crate::gui::strings::shared::mark("kept"), text));
    }
    for file in &plan.left_out {
        let mark = crate::gui::strings::shared::mark("left out");
        lines.push((None, mark, file.to_string()));
    }
    let more = lines.len().saturating_sub(SHOWN);
    let drawn = lines.into_iter().take(SHOWN).map(|(tone, mark, text)| {
        let text = ui.text(clean(&text)).width(Fill);
        let line: Element<'a, Page> = row![badge(ui, tone, None, mark), text]
            .spacing(8)
            .align_y(Center)
            .into();
        line
    });
    let body = column![
        later,
        column(drawn).spacing(6),
        (more > 0).then(|| ui.muted(words::pack_more(more))),
        key_error,
        files,
        ui.muted(words::pack_note()),
    ]
    .spacing(12);
    let go = (title, false, Page::Pack(Message::Apply));
    form(env, title, body, Some(go))
}

#[cfg(test)]
pub async fn repair_without_key(
    instances: Instances,
    name: &str,
    e: &str,
) -> (Option<String>, Option<&'static str>) {
    let planned = repair(instances, name, Err(e.into()), None).await.unwrap();
    (planned.key_error.clone(), planned.verdict(true))
}
