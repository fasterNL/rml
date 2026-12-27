//! Searching CurseForge, and plans with its files.

use rmlib::extra::curseforge::{
    Asset, FileFilters, Project, ProjectClass, ProjectFile, ReleaseType, SearchOptions, SearchSort,
    downloads_dir,
};
use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::compatible_loaders;

use super::super::app::{
    DependencyRequest, DependencyRow, Hit, Outcome, Page, PlanRequest, PlanView, Planned,
    ProjectView, ReleaseRow, SearchRequest, Site,
};
use super::super::images::Source;
use super::super::text::clean;
use super::{error, instances};
use crate::cli::commands::curseforge::{key, project};
use crate::cli::html;

fn number(id: &str) -> Outcome<u32> {
    let no_number = |_| format!("{id:?} is not the number of a project");
    id.parse().map_err(no_number)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

/// One version can have spaces itself: `1.14 Pre-Release 1`.
pub fn versions(text: &str) -> Vec<String> {
    let all = words(text);
    let is_version = |word: &String| word.starts_with(|c: char| c.is_ascii_digit());
    match all.iter().all(is_version) {
        true => all,
        false => vec![text.to_string()],
    }
}

fn day(date: &str) -> String {
    clean(date.get(..10).unwrap_or(""))
}

fn picture(asset: Option<&Asset>) -> Option<Source> {
    let asset = asset?;
    let urls = [&asset.thumbnail_url, &asset.url];
    let url = urls.into_iter().find(|url| !url.is_empty())?;
    Some(Source::Url(url.clone()))
}

fn hit(project: Project) -> Hit {
    let authors: Vec<&str> = project.authors.iter().map(|a| a.name.as_str()).collect();
    Hit {
        site: Site::CurseForge,
        id: project.id.to_string(),
        kind: project.class().map_or("other", ProjectClass::as_str).into(),
        title: clean(&project.name),
        author: clean(&authors.join(", ")),
        description: clean(&project.summary),
        categories: project.categories.iter().map(|c| clean(&c.name)).collect(),
        downloads: project.download_count,
        follows: project.thumbs_up_count,
        updated: day(&project.date_modified),
        icon: picture(project.logo.as_ref()),
    }
}

pub async fn find(request: &SearchRequest) -> Outcome<(Vec<Hit>, u64)> {
    let mut options = SearchOptions::default();
    options.query = Some(request.query.clone());
    let mut classes = ProjectClass::ALL.iter().copied();
    options.class = classes.find(|class| class.as_str() == request.kind);
    options.game_versions = versions(&request.game_version);
    if !options.game_versions.is_empty() {
        options.loaders = words(&request.loader);
    }
    for category in words(&request.category) {
        let no_number = |_| format!("the category {category} is not a number");
        options
            .categories
            .push(category.parse().map_err(no_number)?);
    }
    options.sort = match request.index.as_str() {
        "relevance" => Some(SearchSort::Relevance),
        "popularity" => Some(SearchSort::Popularity),
        "downloads" => Some(SearchSort::Downloads),
        "updated" => Some(SearchSort::Updated),
        "newest" => Some(SearchSort::Newest),
        "rating" => Some(SearchSort::Rating),
        "name" => Some(SearchSort::Name),
        "author" => Some(SearchSort::Author),
        _ => None,
    };
    options.page = Some(request.page);
    options.limit = Some(request.limit);
    let found = key::client()?.search(&options).await.map_err(error)?;
    let hits = found.hits.into_iter().map(hit).collect();
    Ok((hits, found.total_hits))
}

pub async fn details(id: &str) -> Outcome<ProjectView> {
    let client = key::client()?;
    let id = number(id)?;
    let (project, description) = tokio::join!(client.project(id), client.description(id));
    let project = project.map_err(error)?;
    let kind = project.class().map_or("other", ProjectClass::as_str);
    let launchers = match project.allow_mod_distribution {
        Some(false) => "only a browser may download it",
        _ => "",
    };
    let mut facts = vec![
        ("Type", kind.to_string()),
        ("Downloads", project.download_count.to_string()),
        ("Likes", project.thumbs_up_count.to_string()),
        ("Minecraft", clean(&project::versions(&project).join(", "))),
        ("Updated", day(&project.date_modified)),
        ("Files", launchers.to_string()),
        ("Page", clean(&project.links.website_url)),
    ];
    facts.retain(|(_, value)| !value.is_empty());
    let mut lines = vec![clean(&project.summary), String::new()];
    match description {
        Ok(page) => lines.extend(html::text(&page)),
        Err(e) => lines.push(format!("no description: {}", error(e))),
    }
    let gallery = project.screenshots.iter().filter_map(|shot| {
        let small = picture(Some(shot))?;
        let source = match small {
            Source::Url(small) if !shot.url.is_empty() && shot.url != small => Source::Shot {
                full: shot.url.clone(),
                small,
            },
            only => only,
        };
        Some((source, clean(&shot.title)))
    });
    let gallery = gallery.collect();
    Ok(ProjectView {
        page: Page::new(clean(&project.name), lines),
        hit: hit(project),
        facts,
        gallery,
        picture: None,
    })
}

/// The newest first.
async fn files(id: &str, game: &str, loader: &str) -> Outcome<Vec<ProjectFile>> {
    let mut filters = FileFilters::default();
    filters.channel = ReleaseType::Alpha;
    let games = versions(game);
    // CurseForge is asked for one at most
    if let [one] = &games[..] {
        filters.game_version = Some(one.clone());
    }
    let loaders = loader.split_whitespace().flat_map(compatible_loaders);
    filters.loaders = loaders.collect();
    let files = key::client()?.project_files(number(id)?, &filters).await;
    let mut files = files.map_err(error)?;
    let fits = |file: &ProjectFile| games.iter().any(|game| file.supports_game_version(game));
    files.retain(|file| games.is_empty() || fits(file));
    if files.is_empty() {
        return Err(match [game, loader].join(" ").trim() {
            "" => "this project has no files".into(),
            fits => format!("no file of this project is for {fits}"),
        });
    }
    Ok(files)
}

pub async fn releases(id: &str, game: &str, loader: &str) -> Outcome<Vec<ReleaseRow>> {
    let row = |file: ProjectFile| {
        let games = file.minecraft_versions();
        ReleaseRow {
            id: file.id.to_string(),
            number: clean(&file.display_name),
            channel: file.channel().as_str().into(),
            date: day(&file.file_date),
            games: clean(&games.join(", ")),
            loaders: file.loaders().join(", "),
        }
    };
    let files = files(id, game, loader).await?;
    Ok(files.into_iter().map(row).collect())
}

pub async fn dependencies(request: &DependencyRequest) -> Outcome<(String, Vec<DependencyRow>)> {
    let client = key::client()?;
    let id = number(&request.project.id)?;
    let file = match &request.version {
        Some(file) => client.file(id, number(file)?).await.map_err(error)?,
        None => {
            let mut all = files(&request.project.id, &request.game, &request.loader).await?;
            let release = all.iter().position(|f| f.channel() == ReleaseType::Release);
            all.swap_remove(release.unwrap_or(0))
        }
    };
    let title = clean(&format!("{} {}", request.project.title, file.display_name));
    let ids: Vec<u32> = file.dependencies.iter().map(|d| d.mod_id).collect();
    let projects = client.projects(&ids).await.map_err(error)?;
    let mut rows: Vec<DependencyRow> = Vec::new();
    for dependency in &file.dependencies {
        let known = projects.iter().find(|p| p.id == dependency.mod_id);
        let hit = match known {
            Some(project) => hit(project.clone()),
            None => Hit {
                title: dependency.mod_id.to_string(),
                description: "not on CurseForge".into(),
                ..Hit::default()
            },
        };
        rows.push(DependencyRow {
            hit,
            kind: dependency.as_str().into(),
            // The plan finds out
            installed: false,
        });
    }
    let order = ["required", "optional", "incompatible"];
    rows.sort_by_key(|r| order.iter().position(|k| *k == r.kind).unwrap_or(9));
    Ok((title, rows))
}

pub async fn plan(instances: Instances, request: PlanRequest) -> Outcome<PlanView> {
    let downloads = request.downloads.then(downloads_dir);
    let name = &request.instance;
    let mut view = match &request.what {
        Planned::Upgrade(kind) => {
            instances::plan_upgrade(instances, name, *kind, downloads).await?
        }
        Planned::Install(wanted) => {
            let (client, channel) = (key::client()?, ReleaseType::Release);
            let plan = instances
                .plan_curseforge_install(&client, name, wanted, channel, downloads.as_deref())
                .await;
            instances::plan_view(instances::INSTALL, plan.map_err(error)?)
        }
    };
    if let Some(again) = &mut view.again {
        *again = request;
    }
    Ok(view)
}
