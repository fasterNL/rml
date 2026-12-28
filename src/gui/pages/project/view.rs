//! Drawing the page of a project.

use iced::widget::{column, container, image, rich_text, row, space, span};
use iced::{Center, Fill};
use rmlib::extra::modrinth::Version;

use super::plan::{self, Plan};
use super::text::{Block, Piece};
use super::{Data, Message, Open, PART, Planned, ProjectPage, Tab};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::{Env, Header, curseforge, target};
use crate::gui::route::{Route, Section};
use crate::gui::strings::{self, catalog as words, curseforge as cf_words};
use crate::gui::tasks::{Entry, State};
use crate::gui::theme::{LG, XL};
use crate::gui::widgets::button::{icon_button, surface, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{badge, list};
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback::progress;
use crate::gui::widgets::input::{self, check, select, switch};
use crate::gui::widgets::path;
use crate::gui::widgets::{Element, picture, rule, slot};
use crate::shared::curseforge::Site;
use crate::shared::images::Source;
use crate::shared::text::{clean, clean_lines, sanitize};

/// A choice of a filter: all, or one.
#[derive(Clone, PartialEq, Eq)]
struct Filter(Option<String>, &'static str);

impl std::fmt::Display for Filter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_deref().unwrap_or(self.1))
    }
}

fn filter<'a>(
    env: &Env,
    all: &'static str,
    values: Vec<String>,
    chosen: &Option<String>,
    on_choice: fn(Option<String>) -> Message,
) -> Element<'a, Message> {
    let mut options = vec![Filter(None, all)];
    options.extend(values.into_iter().map(|v| Filter(Some(v), all)));
    let chosen = Some(Filter(chosen.clone(), all));
    select(&env.ui, options, chosen, move |f| on_choice(f.0))
}

fn distinct<'a>(values: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for value in values {
        if !all.contains(value) {
            all.push(value.clone());
        }
    }
    all
}

fn date(text: &str) -> String {
    sanitize(text.get(..10).unwrap_or(text))
}

fn made_for(version: &Version) -> String {
    let games = match (version.game_versions.first(), version.game_versions.last()) {
        (Some(old), Some(new)) if old != new => format!("{old} – {new}"),
        (Some(only), _) => only.clone(),
        _ => String::new(),
    };
    clean(&format!("{games} · {}", version.loaders.join(", ")))
}

fn busy(env: &Env, project: &str) -> bool {
    env.tasks.about(project).is_some_and(Entry::active)
}

impl ProjectPage {
    pub(super) fn top<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let section = Route::Section(Section::Modrinth);
        let crumbs = vec![(self.site.title().to_string(), section)];
        let Some(data) = self.data() else {
            return Header {
                crumbs,
                ..Header::new(sanitize(&self.id))
            };
        };
        let project = &data.project;
        let own = project
            .icon_url
            .clone()
            .and_then(|url| env.images.get(&Source::Url(url)));
        let (link, json) = (sanitize(&data.page()), data.json());
        let copy = |shape, word, text| icon_button(ui, shape, word, false, Message::Copy(text));
        // One install at a time: how far it is stands below
        let idle = !busy(env, &project.id);
        // What is offered first depends on what the target already has
        let install: Element<'a, Message> = match (self.here(), self.update_to()) {
            (None, _) => text_button(ui, words::install())
                .icon(Icon::Download)
                .primary()
                .on_press_maybe(idle.then(|| Message::Install(self.version.clone())))
                .into(),
            (Some(_), Some(newer)) => text_button(
                ui,
                format!("{} {}", words::update_to(), sanitize(&newer.version_number)),
            )
            .icon(Icon::ArrowUp)
            .primary()
            .on_press_maybe(idle.then(|| Message::Install(Some(newer.id.clone()))))
            .into(),
            (Some(_), None) => text_button(ui, words::other_versions())
                .ghost()
                .on_press(Message::Tab(Tab::Versions))
                .into(),
        };
        let actions = vec![
            install,
            copy(Icon::Link, words::copy_link(), link),
            copy(Icon::Copy, words::copy_id(), project.id.clone()),
            copy(Icon::Terminal, words::copy_json(), json),
        ];
        let target = self.target().map_or_else(
            || words::no_target().to_string(),
            |t| format!("{}: {} ({})", words::into(), sanitize(&t.name), t.about()),
        );
        let target = text_button(ui, target)
            .icon(Icon::Folder)
            .on_press(Message::Choose);
        let have: Option<Element<'a, Message>> = self.here().map(|have| {
            row![
                badge(
                    ui,
                    Some(ui.c.success),
                    Some(Icon::Check),
                    words::installed()
                ),
                ui.text(sanitize(&have.number))
            ]
            .spacing(6)
            .align_y(Center)
            .into()
        });
        let fits: Option<Element<'a, Message>> =
            (data.kind() != "modpack" && have.is_none()).then(|| match self.suggested() {
                Some(v) => ui
                    .muted(format!("{} {}", words::fits(), sanitize(&v.version_number)))
                    .into(),
                None => ui.text(words::no_file()).color(ui.c.warning.text).into(),
            });
        let deps = self.deps.as_ref().and_then(|d| d.as_ref().ok());
        let tabs = [
            (Tab::About, words::about(), None),
            (Tab::Versions, words::versions(), Some(data.versions.len())),
            (
                Tab::Dependencies,
                words::dependencies(),
                deps.map(|d| d.len()),
            ),
        ];
        Header {
            crumbs,
            subtitle: clean(&project.description),
            lead: Some(slot(
                ui,
                64.0,
                picture(own.unwrap_or_else(|| block("unknown")), 64.0),
            )),
            actions,
            toolbar: Some(
                column![
                    row![target, have, fits].spacing(12).align_y(Center).wrap(),
                    self.job(env, &project.id)
                ]
                .spacing(8)
                .into(),
            ),
            tabs: Some(input::tabs(ui, tabs, self.tab, Message::Tab)),
            ..Header::new(clean(&project.title))
        }
    }

    /// How far the install of this project is, or how it ended.
    fn job<'a>(&self, env: &'a Env, project: &str) -> Option<Element<'a, Message>> {
        let ui = &env.ui;
        let entry = env.tasks.about(project)?;
        let (ink, detail) = match &entry.state {
            State::Failed(e) => (
                ui.c.error.text,
                format!("{}. {e}", strings::task_failed_word()),
            ),
            State::Done(_) => (ui.c.success.text, entry.detail()),
            _ => (ui.c.text_muted, entry.detail()),
        };
        let button = if entry.can_stop() {
            let stop = Message::StopJob(entry.id);
            Some(text_button(ui, strings::stop()).small().on_press(stop))
        } else if entry.active() {
            None
        } else {
            let dismiss = Message::DismissJob(entry.id);
            Some(
                text_button(ui, strings::dismiss())
                    .small()
                    .on_press(dismiss),
            )
        };
        let bar = (entry.state == State::Running).then(|| progress(ui, entry.share(), 6.0));
        let words_of = column![
            ui.text(entry.title.as_str()).font(ui.fonts.medium),
            ui.small(detail).color(ink),
            bar
        ]
        .spacing(4)
        .width(Fill);
        let content = row![words_of, button].spacing(12).align_y(Center);
        let fill = ui.c.raised;
        Some(
            container(content)
                .padding(10)
                .style(move |_| container::background(fill))
                .into(),
        )
    }

    pub(super) fn body<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Message> {
        match self.tab {
            Tab::About => self.about(env, data),
            Tab::Versions => self.versions(env, data),
            Tab::Dependencies => self.dependencies(env),
        }
    }

    fn about<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Message> {
        let ui = &env.ui;
        let project = &data.project;
        let shots = project.gallery.iter().map(|shot| {
            let source = Source::Url(shot.url.clone());
            let content: Element<'a, Message> = match env.images.get(&source) {
                Some(found) => image(found.handle.clone()).height(108).into(),
                None => container(ui.muted(words::loading()))
                    .center_x(180)
                    .center_y(108)
                    .into(),
            };
            surface(
                ui,
                content,
                Some(ui.c.raised),
                ui.size.radius,
                Some(Message::Picture(source)),
            )
            .padding(4)
            .into()
        });
        let blocks = data.about.iter().map(|one| self.block(env, one));
        let main = column![
            (!project.gallery.is_empty()).then(|| row(shots).spacing(8).wrap()),
            column(blocks).spacing(10)
        ]
        .spacing(16);

        let numbers = [
            (words::downloads_word(), project.downloads.to_string()),
            (
                match self.site {
                    Site::Modrinth => words::followers(),
                    Site::CurseForge => cf_words::likes(),
                },
                project.followers.to_string(),
            ),
            (words::client_side(), clean(&project.client_side)),
            (words::server_side(), clean(&project.server_side)),
            (words::loader(), clean(&project.loaders.join(", "))),
            (
                words::game_version(),
                match (project.game_versions.first(), project.game_versions.last()) {
                    (Some(old), Some(new)) => clean(&format!("{old} – {new}")),
                    _ => String::new(),
                },
            ),
            (
                words::license(),
                project
                    .license
                    .as_ref()
                    .map_or_else(String::new, |l| clean(&l.id)),
            ),
            (
                words::updated(),
                project.updated.as_deref().map_or_else(String::new, date),
            ),
        ];
        let facts = numbers.into_iter().filter(|(_, v)| !v.is_empty());
        let facts = facts.map(|(name, value)| {
            row![
                container(ui.text(name).color(ui.c.text_quiet)).width(144),
                ui.text(value).width(Fill)
            ]
            .spacing(8)
            .into()
        });
        let links = [
            (words::source(), &project.source_url),
            (words::issues(), &project.issues_url),
            (words::wiki(), &project.wiki_url),
            (words::discord(), &project.discord_url),
        ];
        let page = match self.site {
            Site::Modrinth => words::page(),
            Site::CurseForge => cf_words::page(),
        };
        let links = std::iter::once((page, Some(data.page())))
            .chain(links.map(|(word, url)| (word, url.clone())));
        let links = links.filter_map(|(word, url)| {
            let url = super::text::web(url.as_deref()?)?;
            Some(
                text_button(ui, word)
                    .small()
                    .icon(Icon::External)
                    .on_press(Message::Link(url))
                    .into(),
            )
        });
        let team = data.team.iter().filter_map(|member| {
            let name = clean(&member.user.as_ref()?.username);
            Some(
                row![
                    ui.text(name).width(Fill),
                    ui.small(clean(&member.role)).color(ui.c.text_quiet)
                ]
                .spacing(8)
                .into(),
            )
        });
        let side = column![
            column(facts).spacing(7),
            ui.heading(words::links(), LG),
            row(links).spacing(6).wrap(),
            (!data.team.is_empty()).then(|| ui.heading(words::team(), LG)),
            column(team).spacing(4)
        ]
        .spacing(12);
        if ui.page_width() < 720.0 {
            return column![side, main].spacing(24).into();
        }
        row![container(main).width(Fill), container(side).width(272)]
            .spacing(24)
            .into()
    }

    fn block<'a>(&'a self, env: &'a Env, one: &'a Block) -> Element<'a, Message> {
        let ui = &env.ui;
        let rich = |pieces: &'a [Piece]| -> Element<'a, Message> {
            let spans: Vec<_> = pieces
                .iter()
                .map(|p| {
                    let piece = span(p.text.as_str());
                    match &p.link {
                        Some(link) => piece
                            .link(link.clone())
                            .color(ui.c.accent_text)
                            .underline(true),
                        None => piece,
                    }
                })
                .collect();
            rich_text(spans)
                .on_link_click(Message::Link)
                .size(ui.md())
                .font(ui.fonts.normal)
                .width(Fill)
                .into()
        };
        match one {
            Block::Heading(level, text) => {
                let size = if *level <= 2 { XL } else { LG };
                ui.heading(text.as_str(), size).into()
            }
            Block::Text(pieces) => rich(pieces),
            Block::Item(pieces) => row![ui.text("•"), rich(pieces)].spacing(8).into(),
            Block::Code(code) => container(ui.text(code.as_str()).font(ui.fonts.mono))
                .width(Fill)
                .padding(10)
                .style(move |_| container::background(ui.c.sunken))
                .into(),
            Block::Picture(url) => match env.images.get(&Source::Url(url.clone())) {
                Some(found) => image(found.handle.clone()).into(),
                None => space().into(),
            },
            Block::Rule => rule(ui),
        }
    }

    fn versions<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Message> {
        let ui = &env.ui;
        let idle = !busy(env, &data.project.id);
        let all = &data.versions;
        let fit = self.fit();
        let filters = &self.filters;
        let games = distinct(all.iter().flat_map(|v| v.game_versions.iter().rev()));
        let loaders = distinct(all.iter().flat_map(|v| v.loaders.iter()));
        let channels = ["release", "beta", "alpha"].map(String::from).to_vec();
        let bar = row![
            filter(
                env,
                words::all_versions(),
                games,
                &filters.game,
                Message::Game
            ),
            filter(
                env,
                words::all_loaders(),
                loaders,
                &filters.loader,
                Message::Loader
            ),
            filter(
                env,
                words::all_channels(),
                channels,
                &filters.channel,
                Message::Channel
            ),
            space().width(Fill),
            switch(ui, words::only_fits(), filters.fits, Message::Fits),
        ]
        .spacing(8)
        .align_y(Center);
        let shown = all.iter().filter(|v| {
            filters
                .game
                .as_ref()
                .is_none_or(|g| v.game_versions.contains(g))
                && filters
                    .loader
                    .as_ref()
                    .is_none_or(|l| v.loaders.contains(l))
                && filters
                    .channel
                    .as_ref()
                    .is_none_or(|c| v.version_type == *c)
                && (!filters.fits || plan::fits(v, &fit))
        });
        let shown: Vec<&Version> = shown.collect();
        if shown.is_empty() {
            let none = ui.muted(words::no_versions_text());
            return column![bar, ui.heading(words::no_versions(), LG), none]
                .spacing(12)
                .into();
        }
        let suggested = self.suggested().map(|v| v.id.clone());
        let count = PART + self.more;
        let rows = shown.iter().take(count).map(|v| {
            let chosen = suggested.as_ref() == Some(&v.id);
            let tone = if plan::fits(v, &fit) {
                badge(ui, Some(ui.c.success), None, words::fits())
            } else {
                badge(ui, None, None, words::no_fit())
            };
            let name = column![
                clamp(ui, sanitize(&v.version_number), 1).font(if chosen {
                    ui.fonts.bold
                } else {
                    ui.fonts.medium
                }),
                clamp(ui, made_for(v), 1)
                    .size(ui.sm())
                    .color(ui.c.text_muted)
            ]
            .width(Fill);
            let content = row![
                name,
                ui.small(sanitize(&v.version_type)).color(ui.c.text_quiet),
                ui.small(date(&v.date_published)).color(ui.c.text_quiet),
                tone,
                if self.here().is_some_and(|have| have.version == v.id) {
                    badge(
                        ui,
                        Some(ui.c.success),
                        Some(Icon::Check),
                        words::installed(),
                    )
                } else {
                    text_button(ui, words::install())
                        .small()
                        .on_press_maybe(idle.then(|| Message::Install(Some(v.id.clone()))))
                        .into()
                },
            ]
            .spacing(12)
            .align_y(Center);
            let open = Some(Message::Version(v.id.clone()));
            surface(ui, content, None, 0.0, open)
                .padding([ui.size.row_y, 8.0])
                .into()
        });
        let more = (shown.len() > count).then(|| {
            text_button(ui, strings::catalog::next())
                .small()
                .on_press(Message::More)
        });
        column![bar, list(ui, rows), more].spacing(12).into()
    }

    fn dependencies<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let deps = match &self.deps {
            None => return ui.muted(words::loading()).into(),
            Some(Err(e)) => return ui.text(e.as_str()).color(ui.c.error.text).into(),
            Some(Ok(deps)) if deps.is_empty() => return ui.muted(words::no_dependencies()).into(),
            Some(Ok(deps)) => deps,
        };
        let rows = deps.iter().map(|d| {
            let tick: Element<'a, Message> = match &d.project {
                Some(id) if d.kind == "optional" && !d.installed => {
                    let id = id.clone();
                    check(ui, "", self.picked.contains(&id), move |on| {
                        Message::Pick(id.clone(), on)
                    })
                }
                _ => space().width(16).into(),
            };
            let own = d.icon.as_ref().and_then(|s| env.images.get(s));
            let mark = own.unwrap_or_else(|| block("unknown"));
            let words_of = column![
                clamp(ui, d.title.as_str(), 1).font(ui.fonts.medium),
                clamp(ui, d.about.as_str(), 1)
                    .size(ui.sm())
                    .color(ui.c.text_muted)
            ]
            .width(Fill);
            let tone = match d.kind.as_str() {
                "required" => Some(ui.c.info),
                "incompatible" => Some(ui.c.error),
                _ => None,
            };
            let installed = d.installed.then(|| {
                badge(
                    ui,
                    Some(ui.c.success),
                    Some(Icon::Check),
                    words::installed(),
                )
            });
            let content = row![
                tick,
                slot(ui, 36.0, picture(mark, 36.0)),
                words_of,
                installed,
                badge(ui, tone, None, d.kind.as_str())
            ]
            .spacing(12)
            .align_y(Center);
            let open = d.project.clone().map(|id| {
                Message::Go(Route::Project {
                    site: self.site,
                    id,
                    into: self.target.clone(),
                    install: false,
                    version: None,
                })
            });
            surface(ui, content, None, 0.0, open)
                .padding([ui.size.row_y, 8.0])
                .into()
        });
        let buttons = row![
            text_button(ui, words::all_optional())
                .small()
                .on_press(Message::PickAll),
            text_button(ui, words::install_together())
                .small()
                .primary()
                .on_press_maybe((!self.picked.is_empty()).then_some(Message::Install(None))),
        ]
        .spacing(8);
        column![list(ui, rows), buttons].spacing(12).into()
    }

    pub(super) fn over<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let close = |title: String, body: Element<'a, Message>, drawer| Dialog {
            title,
            body,
            buttons: vec![
                text_button(ui, strings::close())
                    .on_press(Message::Close)
                    .into(),
            ],
            close: Message::Close,
            drawer,
        };
        Some(match self.open.as_ref()? {
            Open::Targets(find) => target::dialog(
                env,
                self.site,
                self.targets.as_deref().unwrap_or_default(),
                find,
                Message::Find,
                Message::Chosen,
                Message::Close,
            ),
            Open::Picture(source) => {
                let body: Element<'a, Message> = match env.images.get(source) {
                    Some(found) => image(found.handle.clone()).width(Fill).into(),
                    None => ui.muted(words::loading()).into(),
                };
                close(words::picture().into(), body, false)
            }
            Open::Version(id) => {
                let v = self.data()?.versions.iter().find(|v| v.id == *id)?;
                let files = v.files.iter().map(|f| sanitize(&f.filename));
                let files: Vec<String> = files.collect();
                let rows = [
                    (words::versions(), sanitize(&v.version_number)),
                    (words::game_version(), made_for(v)),
                    (words::updated(), date(&v.date_published)),
                    (words::downloads_word(), v.downloads.to_string()),
                    ("ID", sanitize(&v.id)),
                    (words::files_row(), files.join(", ")),
                ];
                let rows = rows.map(|(name, value)| {
                    row![
                        container(ui.text(name).color(ui.c.text_quiet)).width(144),
                        ui.text(value).width(Fill)
                    ]
                    .spacing(8)
                    .into()
                });
                let changes = v.changelog.as_deref().unwrap_or_default();
                let changes = ui.text(clean_lines(changes).join("\n"));
                let body = column![
                    column(rows).spacing(7),
                    text_button(ui, words::copy_id())
                        .small()
                        .on_press(Message::Copy(v.id.clone())),
                    changes
                ]
                .spacing(12);
                let mut dialog = close(sanitize(&v.name), body.into(), true);
                let install = Message::Install(Some(v.id.clone()));
                dialog.buttons.push(
                    text_button(ui, words::install())
                        .primary()
                        .on_press(install)
                        .into(),
                );
                dialog
            }
            Open::Plan(planned) => self.plan_dialog(env, planned),
        })
    }

    fn plan_dialog<'a>(&'a self, env: &'a Env, planned: &'a Planned) -> Dialog<'a, Message> {
        let ui = &env.ui;
        let line = |mark: &'static str, tone, text: String| -> Element<'a, Message> {
            row![badge(ui, tone, None, mark), ui.text(text).width(Fill)]
                .spacing(8)
                .align_y(Center)
                .into()
        };
        let data = self.data();
        let pack = data.is_some_and(|d| d.kind() == "modpack");
        let kind = data.map_or("", |d| d.kind());
        let into = self.target().filter(|_| !pack).map(|t| {
            ui.muted(format!(
                "{}: {} ({})",
                words::into(),
                sanitize(&t.name),
                t.about()
            ))
        });
        let server = matches!(
            self.target().map(|t| &t.to),
            Some(crate::gui::route::Destination::Server(_))
        );
        let world: Option<Element<'a, Message>> = if kind == "datapack" && !server {
            let chosen = planned.world.clone();
            Some(
                column![
                    ui.text(words::world()),
                    select(ui, planned.worlds.clone(), chosen, Message::World)
                ]
                .spacing(4)
                .into(),
            )
        } else if kind == "world" {
            let field = input::field(
                ui,
                "catalog-folder",
                "",
                &planned.folder,
                false,
                Message::Folder,
            )
            .on_submit(Message::Replan);
            let field = path::with_browse(ui, field, Message::BrowseFolder);
            Some(input::labelled(
                ui,
                words::download_to(),
                field,
                Some(words::world_note()),
                None,
            ))
        } else {
            None
        };
        let mut lines: Vec<Element<'a, Message>> = Vec::new();
        match &planned.plan {
            None => lines.push(ui.muted(words::planning()).into()),
            Some(Err(e)) => lines.push(curseforge::failed(ui, e, super::in_browser)),
            Some(Ok(Plan::Pack { blocked, .. })) if !blocked.is_empty() => {
                lines.push(ui.muted(cf_words::pack_blocked()).into());
            }
            Some(Ok(Plan::Pack { name, .. })) => {
                lines.push(line("new", Some(ui.c.success), name.clone()));
                lines.push(ui.muted(words::new_instance_pack()).into());
            }
            Some(Ok(Plan::Mods { plan, server })) => {
                for m in &plan.upgrades {
                    let text = format!("{}: {} → {}", m.file, m.from_version, m.to_version);
                    let text = curseforge::with_site(plan, m.source, text);
                    lines.push(line("replace", Some(ui.c.info), clean(&text)));
                }
                for m in &plan.added {
                    let text = format!("{} ({})", m.file, m.version);
                    let text = curseforge::with_site(plan, m.source, text);
                    lines.push(line(
                        crate::gui::strings::shared::mark("add"),
                        Some(ui.c.success),
                        clean(&text),
                    ));
                }
                for problem in &plan.problems {
                    let text = clean(&problem.to_string());
                    lines.push(line(
                        crate::gui::strings::shared::mark("problem"),
                        Some(ui.c.error),
                        text,
                    ));
                }
                for m in &plan.skipped {
                    let text = format!("{}: {}", m.file, m.reason);
                    lines.push(line(
                        crate::gui::strings::shared::mark("kept"),
                        None,
                        clean(&text),
                    ));
                }
                for m in &plan.other_loaders {
                    lines.push(line(
                        crate::gui::strings::shared::mark("left out"),
                        None,
                        clean(&m.to_string()),
                    ));
                }
                if plan.is_empty() && !plan.blocked.is_empty() {
                    lines.push(ui.muted(cf_words::nothing_without()).into());
                } else if plan.is_empty() {
                    lines.push(ui.muted(words::nothing_to_do()).into());
                } else if server.is_none() {
                    lines.push(ui.muted(words::snapshot_note()).into());
                }
                if !plan.problems.is_empty() {
                    let on = planned.allow;
                    lines.push(check(ui, words::allow_problems(), on, Message::Allow));
                }
            }
            Some(Ok(Plan::Files {
                files,
                dir,
                skipped,
                old,
                ..
            })) => {
                lines.push(ui.muted(clean(&dir.display().to_string())).into());
                if let Some(old) = old {
                    let name = crate::shared::file_name(old);
                    let text = format!("{} {}", words::replaces(), sanitize(&name));
                    lines.push(ui.muted(text).into());
                }
                for file in files {
                    lines.push(if file.exists {
                        line(words::exists(), Some(ui.c.warning), file.name.clone())
                    } else {
                        line(
                            crate::gui::strings::shared::mark("add"),
                            Some(ui.c.success),
                            file.name.clone(),
                        )
                    });
                }
                for project in skipped {
                    let text = format!("{project}: no_compatible_version");
                    lines.push(line(
                        crate::gui::strings::shared::mark("left out"),
                        None,
                        text,
                    ));
                }
                if files.is_empty() {
                    lines.push(ui.muted(cf_words::nothing_without()).into());
                }
                if files.iter().any(|f| f.exists) {
                    let on = planned.replace;
                    lines.push(check(ui, words::replace(), on, Message::Replace));
                }
            }
        }
        if let Some(Ok(plan)) = &planned.plan {
            lines.extend(curseforge::blocked(
                ui,
                plan.blocked(),
                &env.downloads(),
                planned.looked,
                super::in_browser,
                Message::LookForFiles,
            ));
        }
        let install = self.ready().map(|_| Message::Apply);
        let title = data.map_or_else(String::new, |d| sanitize(&d.project.title));
        Dialog {
            title: format!("{} {title}", words::install()),
            body: column![into, world, column(lines).spacing(6)]
                .spacing(12)
                .into(),
            buttons: vec![
                text_button(ui, strings::cancel())
                    .on_press(Message::Close)
                    .into(),
                text_button(ui, words::install())
                    .primary()
                    .on_press_maybe(install)
                    .into(),
            ],
            close: Message::Close,
            drawer: false,
        }
    }
}
