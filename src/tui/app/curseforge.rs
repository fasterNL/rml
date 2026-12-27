//! What the search does otherwise on CurseForge.

use rmlib::extra::instances::UpgradeKind;

use super::super::form::Invocation;
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Site {
    #[default]
    Modrinth,
    CurseForge,
}

impl Site {
    pub fn title(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::CurseForge => "CurseForge",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Modrinth => Self::CurseForge,
            Self::CurseForge => Self::Modrinth,
        }
    }

    /// As the search commands name them.
    pub fn sorts(self) -> &'static [&'static str] {
        match self {
            Self::Modrinth => &["relevance", "downloads", "follows", "newest", "updated"],
            Self::CurseForge => &[
                "relevance",
                "popularity",
                "downloads",
                "updated",
                "newest",
                "rating",
                "name",
                "author",
            ],
        }
    }

    pub fn search_command(self) -> &'static str {
        match self {
            Self::Modrinth => "modrinth search",
            Self::CurseForge => "curseforge search",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRequest {
    pub instance: String,
    pub what: Planned,
    /// Files for a browser are looked for among the downloads.
    pub downloads: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Planned {
    /// Projects, each with its file if one was chosen.
    Install(Vec<(u32, Option<u32>)>),
    Upgrade(UpgradeKind),
}

impl App {
    pub(super) fn curseforge_menu(&mut self) {
        let form = |path| Act::Form(path, Vec::new());
        let mut items = Vec::new();
        if let Some(name) = self.instance() {
            let into = Act::Form("curseforge install", vec![("instance", name)]);
            items.push(("Install into the instance, with a plan", into));
        }
        items.extend([
            ("Install with options", form("curseforge install")),
            ("Files of this project", form("curseforge files")),
            ("One file of this project", form("curseforge file")),
            ("Find out what a file is", form("curseforge identify")),
            ("Categories", form("curseforge categories")),
        ]);
        self.open_menu("CurseForge", items);
    }

    pub(super) fn install_several_files(&mut self, ids: &[String]) -> Vec<Effect> {
        let Some(target) = self.target().cloned() else {
            self.error("nothing to install into: make an instance first (1, n)");
            return Vec::new();
        };
        let numbers = ids.iter().filter_map(|id| Some((id.parse().ok()?, None)));
        if target.kind == TargetKind::Instance && target.loader.is_some() {
            return self.plan_curseforge(target.name, Planned::Install(numbers.collect()));
        }
        let all = ids.join(" ");
        self.open_form(
            "curseforge install",
            &[("deps", "true"), ("targets", all.as_str())],
        )
    }

    fn plan_curseforge(&mut self, instance: String, what: Planned) -> Vec<Effect> {
        self.plan_again(PlanRequest {
            instance,
            what,
            downloads: false,
        })
    }

    pub(super) fn plan_again(&mut self, request: PlanRequest) -> Vec<Effect> {
        let text = match request.downloads {
            true => "looking through the downloads",
            false => "planning the installation",
        };
        self.fetch(text, |n| Effect::PlanCurseforge(n, Box::new(request)))
    }

    pub(super) fn install_file(&mut self, hit: &Hit, release: &ReleaseRow) -> Vec<Effect> {
        let (project, file) = (&hit.id, &release.id);
        if hit.kind == "modpack" {
            let words = ["instance", "install", "--curseforge"].map(String::from);
            let mut args = words.to_vec();
            args.extend([format!("--version={file}"), "--".into(), project.clone()]);
            let lines = vec![format!(
                "Install '{}' {} as a new instance?",
                hit.title, release.number
            )];
            let install = Effect::Exec(Invocation::new(args));
            self.confirm("Install modpack", lines, install);
            return Vec::new();
        }
        let Some(target) = self.target().cloned() else {
            return Vec::new();
        };
        let numbers = (project.parse().ok(), file.parse().ok());
        if let (Some(project), Some(file)) = numbers
            && hit.kind == "mod"
            && target.kind == TargetKind::Instance
        {
            let wanted = vec![(project, Some(file))];
            return self.plan_curseforge(target.name, Planned::Install(wanted));
        }
        let needs_loader = hit.kind == "mod";
        let known = target.version.is_some() && (!needs_loader || target.loader.is_some());
        let simple = matches!(hit.kind.as_str(), "mod" | "resourcepack" | "shader");
        let (Some(version), true, Some(dir)) =
            (&target.version, known && simple, target.dir.to_str())
        else {
            // It asks for the folder
            return self.open_form(
                "curseforge install",
                &[("targets", project), ("file", file)],
            );
        };
        let mut args = vec![
            "curseforge".to_string(),
            "install".into(),
            format!("--file={file}"),
            format!("--game-path={dir}"),
            format!("--game-version={version}"),
            "--deps".into(),
        ];
        if let (true, Some(loader)) = (needs_loader, target.loader) {
            args.push(format!("--loader={loader}"));
        }
        args.extend(["--".into(), project.clone()]);
        let lines = vec![format!(
            "Install '{}' {} into {}?",
            hit.title, release.number, target.name
        )];
        self.confirm("Install", lines, Effect::Exec(Invocation::new(args)));
        Vec::new()
    }
}
