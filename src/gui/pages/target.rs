//! What something of a site can be installed into, for the pages that ask.

use std::path::PathBuf;

use iced::widget::{Id, column, row};
use iced::{Center, Fill};
use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::compatible_loaders;
use rmlib::extra::server::Servers;

use super::Env;
use crate::gui::effect::Do;
use crate::gui::games::Spec;
use crate::gui::route::Destination;
use crate::gui::strings::{self, catalog as words};
use crate::gui::widgets::Element;
use crate::gui::widgets::button::surface;
use crate::gui::widgets::data::list;
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::input;
use crate::shared::curseforge::Site;
use crate::shared::library::{self, TargetKind};
use crate::shared::modrinth::Installed;
use crate::shared::text::sanitize;

#[derive(Clone, Debug)]
pub struct Target {
    pub to: Destination,
    pub name: String,
    pub dir: PathBuf,
    pub game: Option<String>,
    /// As Modrinth names them; its own is first. None takes anything.
    pub loaders: Vec<String>,
}

/// Which builds fit: the game version and the loaders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    pub game: Option<String>,
    pub loaders: Vec<String>,
}

impl Target {
    pub fn about(&self) -> String {
        let kind = match self.to {
            Destination::Instance(_) => words::instance(),
            Destination::Server(_) => words::server(),
            Destination::Folder(_) => words::folder(),
        };
        let mut text = vec![kind.to_string()];
        text.extend(self.game.as_deref().map(sanitize));
        text.extend(self.loaders.first().map(|l| sanitize(l)));
        text.join(" · ")
    }

    /// For a project of this type, as Modrinth names it.
    pub fn fit(&self, kind: &str) -> Fit {
        let server = matches!(self.to, Destination::Server(_));
        let loaders = match kind {
            "modpack" | "world" => return Fit::default(),
            // A server core already says all it takes
            "mod" | "plugin" if server => self.loaders.clone(),
            "mod" => self
                .loaders
                .iter()
                .flat_map(|l| compatible_loaders(l))
                .collect(),
            _ => Vec::new(),
        };
        Fit {
            game: self.game.clone(),
            loaders,
        }
    }

    /// The key of the game that must not run while it changes.
    pub fn key(&self) -> String {
        match &self.to {
            Destination::Instance(name) => Spec::instance_key(name),
            Destination::Server(name) => format!("server:{name}"),
            Destination::Folder(path) => Spec::instance_key(&path.display().to_string()),
        }
    }
}

fn servers() -> Vec<Target> {
    let Ok(servers) = Servers::load() else {
        return Vec::new();
    };
    let one = |name: String| {
        let server = servers.get(&name).ok()?;
        // Only what something can be looked up for
        let loaders = server.content().ok()??.loaders();
        if loaders.is_empty() {
            return None;
        }
        Some(Target {
            to: Destination::Server(name.clone()),
            name,
            game: Some(server.config.version_id.clone()),
            loaders: loaders.iter().map(|l| l.to_string()).collect(),
            dir: server.dir,
        })
    };
    let names = servers.names().unwrap_or_default();
    names.into_iter().filter_map(one).collect()
}

/// Instances, the last played first, then folders and servers. Reads the disk.
fn read(instances: &Instances, only_instances: bool) -> Vec<Target> {
    let mut rows = library::rows(instances, Vec::new(), only_instances).unwrap_or_default();
    rows.sort_by_key(|row| std::cmp::Reverse(row.last_played));
    rows.sort_by_key(|row| row.target.kind != TargetKind::Instance);
    let rows = rows.into_iter().filter(|row| !row.broken);
    let mut all: Vec<Target> = rows
        .filter_map(|row| {
            let target = row.target;
            let to = match target.kind {
                TargetKind::Instance => Destination::Instance(target.name.clone()),
                TargetKind::Directory => Destination::Folder(target.dir.clone()),
                TargetKind::Version => return None,
            };
            Some(Target {
                to,
                name: target.name,
                dir: target.dir,
                game: target.version,
                loaders: target.loader.map(str::to_string).into_iter().collect(),
            })
        })
        .collect();
    if !only_instances {
        all.extend(servers());
    }
    all
}

/// [`read`] in the background.
pub async fn load(
    instances: impl FnOnce() -> crate::shared::Outcome<Instances> + Send + 'static,
    only_instances: bool,
) -> Vec<Target> {
    let work = move || instances().map(|i| read(&i, only_instances));
    let done = tokio::task::spawn_blocking(work).await;
    done.ok().and_then(Result::ok).unwrap_or_default()
}

/// The files of the target that the site knows.
pub async fn installed(site: Site, dir: PathBuf) -> Vec<Installed> {
    // Data packs lie in the worlds of a game, or in the world of a server
    let folders = [
        "mods",
        "plugins",
        "resourcepacks",
        "shaderpacks",
        "saves/*/datapacks",
        "*/datapacks",
    ];
    match site {
        Site::Modrinth => crate::shared::modrinth::installed(&dir, &folders).await,
        Site::CurseForge => crate::shared::curseforge::installed(&dir, &folders).await,
    }
}

pub fn focus<M: Send + 'static>(id: &'static str) -> Do<M> {
    Do::Run(iced::widget::operation::focus(Id::new(id)))
}

/// The dialog to choose one.
pub fn dialog<'a, M: Clone + 'a>(
    env: &'a Env,
    site: Site,
    targets: &'a [Target],
    find: &'a str,
    on_find: impl Fn(String) -> M + 'a,
    on_choice: impl Fn(Destination) -> M,
    close: M,
) -> Dialog<'a, M> {
    let ui = &env.ui;
    let wanted = find.to_lowercase();
    let field = input::field(
        ui,
        "catalog-target",
        words::find_target(),
        find,
        false,
        on_find,
    );
    let mut targets = targets.iter().filter(|t| t.to.takes(site)).peekable();
    let none = targets.peek().is_none();
    let fits = targets.filter(|t| t.name.to_lowercase().contains(&wanted));
    let rows = fits.map(|t| {
        let content = row![
            ui.text(sanitize(&t.name)).font(ui.fonts.medium).width(Fill),
            ui.small(t.about()).color(ui.c.text_muted)
        ]
        .spacing(12)
        .align_y(Center);
        let choose = Some(on_choice(t.to.clone()));
        surface(ui, content, None, 0.0, choose)
            .padding([ui.size.row_y, 8.0])
            .into()
    });
    let body: Element<'a, M> = if none {
        ui.muted(words::no_target()).into()
    } else {
        column![field, list(ui, rows)].spacing(8).into()
    };
    Dialog {
        title: words::into().into(),
        body,
        buttons: vec![
            crate::gui::widgets::button::text_button(ui, strings::close())
                .on_press(close.clone())
                .into(),
        ],
        close,
        drawer: false,
    }
}
