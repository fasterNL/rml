//! What the pages show of CurseForge.

use std::path::Path;

use iced::widget::text::Wrapping;
use iced::widget::{column, row};
use iced::{Center, Fill};
use rmlib::extra::curseforge::{BlockedFile, Project, ProjectClass, SearchOptions};
use rmlib::extra::instances::{ModSource, UpgradePlan};
use rmlib::extra::modrinth::SearchHit;

use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::strings::{catalog, curseforge as words};
use crate::gui::theme::Ui;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::list;
use crate::gui::widgets::feedback::{self, Kind};
use crate::shared::curseforge::{key, picture};
use crate::shared::images::Source;
use crate::shared::library::short;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

const CONSOLE: &str = "https://console.curseforge.com";
/// Files for a browser that are listed; a modpack can have hundreds.
const SHOWN: usize = 50;

/// What can be done with a page on the web.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Browser {
    Open(String),
    Copy(String),
}

impl Browser {
    pub fn effect<M: Send + 'static>(self) -> Effect<M> {
        match self {
            Self::Open(page) => Do::Open(page.into()).into(),
            Self::Copy(page) => Effect::from(Do::Run(iced::clipboard::write(page)))
                .and_all(Effect::toast(Kind::Info, catalog::copied())),
        }
    }
}

pub fn url(picture: Option<Source>) -> Option<String> {
    match picture? {
        Source::Url(url) => Some(url),
        _ => None,
    }
}

pub fn kind(project: &Project) -> &'static str {
    project.class().map_or("other", ProjectClass::as_str)
}

pub fn hit(project: &Project) -> SearchHit {
    let authors: Vec<&str> = project.authors.iter().map(|a| a.name.as_str()).collect();
    SearchHit {
        project_id: project.id.to_string(),
        project_type: kind(project).into(),
        slug: project.slug.clone(),
        author: authors.join(", "),
        title: project.name.clone(),
        description: project.summary.clone(),
        categories: Vec::new(),
        display_categories: project.categories.iter().map(|c| clean(&c.name)).collect(),
        versions: Vec::new(),
        downloads: project.download_count,
        follows: project.thumbs_up_count,
        icon_url: url(picture(project.logo.as_ref())),
        date_created: project.date_created.clone(),
        date_modified: project.date_modified.clone(),
        latest_version: None,
        license: String::new(),
        client_side: None,
        server_side: None,
        gallery: Vec::new(),
    }
}

pub async fn search(options: &SearchOptions) -> Outcome<(Vec<Project>, u64)> {
    let found = key::client()?.search(options).await.map_err(error)?;
    Ok((found.hits, found.total_hits))
}

/// The type of project, the number and the name of each category.
pub async fn categories() -> Outcome<Vec<(String, String, String)>> {
    let mut all = key::client()?.categories(None).await.map_err(error)?;
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let all = all.into_iter().filter(|c| c.is_class != Some(true));
    let known = all.filter_map(|category| {
        let class = ProjectClass::from_id(category.class_id?)?;
        let name = clean(&category.name);
        Some((class.as_str().to_string(), category.id.to_string(), name))
    });
    Ok(known.collect())
}

pub fn no_key(e: &str) -> bool {
    e == key::MISSING
}

fn get_key<'a, M: Clone + 'a>(ui: &'a Ui, on: impl Fn(Browser) -> M) -> Element<'a, M> {
    text_button(ui, words::get_key())
        .icon(Icon::External)
        .on_press(on(Browser::Open(CONSOLE.into())))
        .into()
}

pub fn needs_key<'a, M: Clone + 'a>(ui: &'a Ui, on: impl Fn(Browser) -> M) -> Element<'a, M> {
    let buttons = vec![get_key(ui, on)];
    feedback::empty(
        ui,
        block("chest"),
        words::no_key(),
        words::no_key_text(),
        buttons,
    )
}

pub fn failed<'a, M: Clone + 'a>(
    ui: &'a Ui,
    e: &'a str,
    on: impl Fn(Browser) -> M,
) -> Element<'a, M> {
    if !no_key(e) {
        return ui.text(e).color(ui.c.error.text).into();
    }
    column![ui.muted(words::no_key_text()), get_key(ui, on)]
        .spacing(12)
        .into()
}

pub fn with_site(plan: &UpgradePlan, site: ModSource, text: String) -> String {
    match plan.asked_curseforge {
        true => format!("{text} · {site}"),
        false => text,
    }
}

/// The files for a browser. `looked` if `downloads` was searched for them.
pub fn blocked<'a, M: Clone + 'a>(
    ui: &'a Ui,
    files: &'a [BlockedFile],
    downloads: &Path,
    looked: bool,
    on: impl Fn(Browser) -> M,
    look: M,
) -> Option<Element<'a, M>> {
    if files.is_empty() {
        return None;
    }
    let rows = files.iter().take(SHOWN).map(|file| {
        let name = column![
            clamp(ui, sanitize(&file.file_name), 1).font(ui.fonts.medium),
            clamp(ui, sanitize(&file.title), 1)
                .size(ui.sm())
                .color(ui.c.text_muted)
        ]
        .width(Fill);
        let open = text_button(ui, words::open_page())
            .small()
            .icon(Icon::External)
            .on_press(on(Browser::Open(file.page.clone())));
        let copy = on(Browser::Copy(file.page.clone()));
        let copy = icon_button(ui, Icon::Link, catalog::copy_link(), true, copy);
        row![name, open, copy]
            .spacing(8)
            .align_y(Center)
            .padding([ui.size.row_y, 0.0])
            .into()
    });
    let rows = list(ui, rows);
    let more = files.len().saturating_sub(SHOWN);
    let more = (more > 0).then(|| ui.muted(crate::gui::strings::instance::pack_more(more)));
    let folder = sanitize(&short(downloads));
    let folder = if looked {
        words::not_downloaded(&folder)
    } else {
        words::looks_into(&folder)
    };
    let folder = ui.small(folder).width(Fill);
    // A path has nowhere to break
    let folder = folder.wrapping(Wrapping::WordOrGlyph);
    let look = text_button(ui, words::look())
        .icon(Icon::Search)
        .on_press(look);
    let look = row![look, folder].spacing(12).align_y(Center);
    let head = column![
        ui.text(words::browser_files(files.len()))
            .font(ui.fonts.medium),
        ui.small(words::browser_help())
    ]
    .spacing(2);
    let all = column![head, rows, more, look].spacing(8);
    Some(all.padding(iced::padding::top(8)).into())
}
