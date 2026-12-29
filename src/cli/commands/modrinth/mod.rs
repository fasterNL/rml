pub mod deps;
pub mod install;
pub mod install_datapack;
pub mod install_hash;
pub mod install_mrpack;
pub mod install_version;
pub mod members;
pub mod output;
pub mod project;
pub mod project_by_hash;
pub mod search;
pub mod tags;
pub mod team;
pub mod user;
pub mod user_projects;
pub mod version;
pub mod version_by_hash;
pub mod versions;

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct ModrinthArgs {
    #[arg(short = 'j', long, global = true, help = "Output raw JSON")]
    pub json: bool,

    #[command(subcommand)]
    pub subcommand: ModrinthCommands,
}

#[derive(Subcommand, Debug)]
pub enum ModrinthCommands {
    /// Find projects by query and filters
    Search(search::SearchCliArgs),
    /// Show a project by ID or slug
    Project(project::ProjectArgs),
    #[command(name = "project-by-hash")]
    /// Find the project for a file hash
    ProjectByHash(project_by_hash::ProjectByHashArgs),
    /// List compatible project versions
    Versions(versions::VersionsArgs),
    /// Show a project release
    Version(version::VersionArgs),
    #[command(name = "version-by-hash")]
    /// Find a release by file hash
    VersionByHash(version_by_hash::VersionByHashArgs),
    /// List project dependencies
    Deps(deps::DepsArgs),
    /// List project contributors
    Members(members::MembersArgs),
    /// Show user information
    User(user::UserArgs),
    #[command(name = "user-projects")]
    /// List projects by user
    UserProjects(user_projects::UserProjectsArgs),
    /// Show project team members
    Team(team::TeamArgs),
    /// List available filter values
    Tags(tags::TagsArgs),
    /// Install the selected content
    Install(install::InstallArgs),
    #[command(name = "install-version")]
    /// Install a specific release
    InstallVersion(install_version::InstallVersionArgs),
    #[command(name = "install-mrpack")]
    /// Install a Modrinth .mrpack archive
    InstallMrpack(install_mrpack::InstallMrpackArgs),
    #[command(name = "install-hash")]
    /// Install a release by file hash
    InstallHash(install_hash::InstallHashArgs),
    #[command(name = "install-datapack")]
    /// Install a datapack into a world
    InstallDatapack(install_datapack::InstallDatapackArgs),
}

#[derive(Args, Debug, Default)]
#[cfg_attr(
    all(feature = "instances", feature = "resman-mods", feature = "server"),
    command(group(clap::ArgGroup::new("planned").args(["instance", "server"])))
)]
#[cfg_attr(
    all(feature = "instances", feature = "resman-mods", not(feature = "server")),
    command(group(clap::ArgGroup::new("planned").args(["instance"])))
)]
#[cfg_attr(
    all(feature = "server", not(feature = "resman-mods")),
    command(group(clap::ArgGroup::new("planned").args(["server"])))
)]
pub struct InstallFlags {
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "install_dir", "minecraft_version", "loader", "overwrite"],
        help = "Install mods into an instance: show the plan, keep a snapshot (install, install-version)",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance: Option<String>,
    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "install_dir", "minecraft_version", "loader", "overwrite"],
        help = "Install into the mods or plugins of a server of yours",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,
    #[cfg(any(
        feature = "server",
        all(feature = "instances", feature = "resman-mods")
    ))]
    #[arg(
        short,
        long,
        requires = "planned",
        help = "With --instance or --server: do not ask for confirmation"
    )]
    pub yes: bool,
    #[cfg(any(
        feature = "server",
        all(feature = "instances", feature = "resman-mods")
    ))]
    #[arg(
        long,
        requires = "planned",
        help = "With --instance or --server: proceed despite incompatibilities and unmet dependencies"
    )]
    pub allow_incompatible: bool,

    #[arg(long, value_name = "DIR", help = "Game directory for installation")]
    pub game_path: Option<PathBuf>,
    #[arg(long, value_name = "DIR", help = "Explicit installation directory")]
    pub install_dir: Option<PathBuf>,

    #[arg(
        long = "game-version",
        alias = "mc",
        value_name = "VERSION",
        help = "Minecraft version filter",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub minecraft_version: Option<String>,

    #[arg(long, value_name = "LOADER", help = "Mod loader filter", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::modrinth_loaders))]
    pub loader: Option<String>,

    #[arg(
        long = "version-type",
        value_enum,
        value_name = "TYPE",
        help = "release | beta | alpha"
    )]
    pub version_type: Option<ReleaseType>,

    #[arg(long, help = "Also install required dependencies")]
    pub deps: bool,

    #[arg(long, help = "Overwrite existing files")]
    pub overwrite: bool,
}

impl InstallFlags {
    pub fn to_params(
        &self,
        game_path: Option<PathBuf>,
    ) -> Result<rmlib::extra::modrinth::dto::InstallParams, String> {
        let version_type = self.version_type.map(Into::into);
        Ok(rmlib::extra::modrinth::dto::InstallParams {
            game_path,
            install_dir: self.install_dir.clone(),
            minecraft_version: self.minecraft_version.clone(),
            loader: self.loader.clone(),
            fallback_loaders: self
                .loader
                .iter()
                .flat_map(|l| rmlib::extra::modrinth::fallback_loaders(l))
                .map(|l| l.to_string())
                .collect(),
            version_type,
            install_required_dependencies: self.deps,
            overwrite: self.overwrite,
        })
    }
}

#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum ReleaseType {
    Release,
    Beta,
    Alpha,
}
impl From<ReleaseType> for rmlib::extra::modrinth::dto::VersionType {
    fn from(value: ReleaseType) -> Self {
        match value {
            ReleaseType::Release => Self::Release,
            ReleaseType::Beta => Self::Beta,
            ReleaseType::Alpha => Self::Alpha,
        }
    }
}

#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum ProjectKind {
    Mod,
    Modpack,
    Resourcepack,
    Shader,
    Datapack,
    World,
    Plugin,
}
impl From<ProjectKind> for rmlib::extra::modrinth::dto::ProjectType {
    fn from(value: ProjectKind) -> Self {
        match value {
            ProjectKind::Mod => Self::Mod,
            ProjectKind::Modpack => Self::Modpack,
            ProjectKind::Resourcepack => Self::Resourcepack,
            ProjectKind::Shader => Self::Shader,
            ProjectKind::Datapack => Self::Datapack,
            ProjectKind::World => Self::World,
            ProjectKind::Plugin => Self::Plugin,
        }
    }
}

#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum Index {
    Relevance,
    Downloads,
    Follows,
    Newest,
    Updated,
}
impl From<Index> for rmlib::extra::modrinth::dto::SearchIndex {
    fn from(value: Index) -> Self {
        match value {
            Index::Relevance => Self::Relevance,
            Index::Downloads => Self::Downloads,
            Index::Follows => Self::Follows,
            Index::Newest => Self::Newest,
            Index::Updated => Self::Updated,
        }
    }
}

#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum Side {
    Required,
    Optional,
    Unsupported,
    Unknown,
}
impl From<Side> for rmlib::extra::modrinth::dto::SideSupport {
    fn from(value: Side) -> Self {
        match value {
            Side::Required => Self::Required,
            Side::Optional => Self::Optional,
            Side::Unsupported => Self::Unsupported,
            Side::Unknown => Self::Unknown,
        }
    }
}

/// Plans adding projects, or one version of one, to a server, asks and applies it.
#[cfg(feature = "server")]
async fn into_server(flags: &InstallFlags, name: &str, wanted: Wanted<'_>, json: bool) {
    use crate::cli::commands::plan;
    use rmlib::extra::modrinth::version;

    let servers = plan::servers();
    plan::need_loader(&servers, name);
    plan::recover(&servers, name);
    let planned = match wanted {
        Wanted::Projects(targets) => {
            let ids = project_ids(targets).await;
            let release = rmlib::extra::modrinth::VersionType::Release;
            let channel = flags.version_type.map_or(release, Into::into);
            servers.plan_content_install(name, &ids, channel).await
        }
        Wanted::Version(id) => {
            let found = version::get_version(id)
                .await
                .unwrap_or_else(|e| crate::cli::fail(e));
            servers
                .plan_content_version_install(name, &found.project_id, &found.id)
                .await
        }
    };
    let planned = planned.unwrap_or_else(|e| plan::server_fail(e));
    let answers = plan::Answers {
        check: false,
        yes: flags.yes,
        allow_incompatible: flags.allow_incompatible,
        json,
    };
    plan::apply_to_server(&servers, planned, answers).await;
}

/// Plans adding mods, or one version of one, to an instance, asks and applies it.
#[cfg(all(feature = "instances", feature = "resman-mods"))]
async fn into_instance(flags: &InstallFlags, name: &str, wanted: Wanted<'_>, json: bool) {
    use crate::cli::commands::instance::{instances, snapshot::report};
    use crate::cli::commands::plan;
    use rmlib::extra::modrinth::version;

    let instances = instances();
    instances
        .snapshots(name)
        .and_then(|snapshots| snapshots.recover(report))
        .unwrap_or_else(|e| crate::cli::fail(e));
    let planned = match wanted {
        Wanted::Projects(targets) => {
            let ids = project_ids(targets).await;
            let release = rmlib::extra::modrinth::VersionType::Release;
            let channel = flags.version_type.map_or(release, Into::into);
            instances.plan_mods_install(name, &ids, channel).await
        }
        Wanted::Version(id) => {
            let found = version::get_version(id)
                .await
                .unwrap_or_else(|e| crate::cli::fail(e));
            instances
                .plan_mod_version_install(name, &found.project_id, &found.id)
                .await
        }
    };
    let planned = planned.unwrap_or_else(|e| crate::cli::fail(e));
    let answers = plan::Answers {
        check: false,
        yes: flags.yes,
        allow_incompatible: flags.allow_incompatible,
        json,
    };
    plan::apply_to_instance(&instances, planned, answers).await;
}

/// The ids of these projects, given by id or slug.
#[cfg(any(
    feature = "server",
    all(feature = "instances", feature = "resman-mods")
))]
async fn project_ids(targets: &[String]) -> Vec<String> {
    use rmlib::extra::modrinth::Project;

    let found = rmlib::extra::modrinth::project::get_projects(targets)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    let mut ids = Vec::new();
    for target in targets {
        let is_it = |p: &&Project| p.id == *target || p.slug.eq_ignore_ascii_case(target);
        let Some(project) = found.iter().find(is_it) else {
            let target = crate::cli::text::sanitize(target);
            crate::cli::fail(format!("{target:?}: not found: project/{target}"))
        };
        if !ids.contains(&project.id) {
            ids.push(project.id.clone());
        }
    }
    ids
}

#[cfg(any(
    feature = "server",
    all(feature = "instances", feature = "resman-mods")
))]
enum Wanted<'a> {
    Projects(&'a [String]),
    Version(&'a str),
}
