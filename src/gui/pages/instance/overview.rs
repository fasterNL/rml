//! The tabs Overview and Logs: what is only read.

use iced::widget::{column, container, row};
use iced::{Center, Fill, Task};

use super::load::Data;
use super::worlds::view_shot;
use super::{InstancePage, Message as Page, actions, pack, unreadable};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::Env;
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::strings::size;
use crate::gui::strings::{self, curseforge, instance as words};
use crate::gui::theme::XL;
use crate::gui::widgets::button::{link, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::console::{console, to_end};
use crate::gui::widgets::data::{list, section};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::path;
use crate::gui::widgets::{Element, border, icon, picture, slot};
use crate::shared::date;
use crate::shared::images::Source;
use crate::shared::library::short;
use crate::shared::text::sanitize;

const CONSOLE: &str = "instance-log";
/// Under this width the card goes below the rest.
const NARROW: f32 = 760.0;

pub(super) fn log_to_end() -> Task<Page> {
    to_end(CONSOLE)
}

pub(super) fn pictures(data: &Data) -> Vec<Source> {
    let mut found = Vec::new();
    if let Ok(shots) = &data.screenshots {
        found.extend(shots.first().map(|s| Source::Screenshot(s.path.clone())));
    }
    if let Ok(servers) = &data.servers {
        found.extend(servers.first().and_then(|s| s.icon.clone()));
    }
    found
}

impl InstancePage {
    pub(super) fn overview<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let crash = data.crash.as_ref().map(|summary| {
            let see = text_button(ui, words::see_logs())
                .small()
                .on_press(Page::Tab(InstanceTab::Logs));
            feedback::banner(ui, Kind::Error, words::crashed(), summary, Some(see.into()))
        });
        let unfinished = (data.waits > 0).then(|| {
            let finish = text_button(ui, curseforge::finish())
                .small()
                .on_press(Page::Pack(pack::Message::Finish));
            let title = curseforge::lacks(data.waits);
            let text = curseforge::lacks_text();
            feedback::banner(ui, Kind::Warning, title, text, Some(finish.into()))
        });
        let played = &data.playtime;
        let number = |name: &'static str, value: String| {
            column![ui.small(name), ui.heading(value, XL)]
                .spacing(2)
                .width(Fill)
        };
        let last = played
            .last_played
            .map_or_else(|| strings::never().into(), |at| strings::ago(data.now, at));
        let numbers = row![
            number(words::time_played(), strings::hours(played.total_seconds)),
            number(words::launches(), played.launches.to_string()),
            number(
                words::last_session(),
                strings::hours(played.last_session_seconds)
            ),
            number(words::last_played(), last),
        ]
        .spacing(12);
        let main = column![
            unfinished,
            crash,
            numbers,
            self.jump_back(env, data),
            latest(env, data),
            (played.launches == 0).then(|| {
                feedback::empty(
                    ui,
                    self.picture(env),
                    words::not_played(),
                    words::not_played_text(),
                    Vec::new(),
                )
            }),
        ]
        .spacing(24)
        .width(Fill);
        let side = card(env, data);
        if ui.page_width() < NARROW {
            column![main, side].spacing(24).into()
        } else {
            row![main, container(side).width(320)].spacing(24).into()
        }
    }

    fn jump_back<'a>(&'a self, env: &'a Env, data: &'a Data) -> Option<Element<'a, Page>> {
        let ui = &env.ui;
        let line = |mark: Element<'a, Page>, name: String, about: String, button| {
            let words_of = column![
                clamp(ui, name, 1).font(ui.fonts.medium),
                clamp(ui, about, 1).size(ui.sm()).color(ui.c.text_muted)
            ]
            .width(Fill);
            row![slot(ui, 36.0, mark), words_of, button]
                .spacing(12)
                .align_y(Center)
                .padding([ui.size.row_y, 0.0])
                .into()
        };
        let go = |word, message| {
            let button = text_button(ui, word).small().icon(Icon::Play);
            Element::from(button.on_press_maybe((!self.running(env)).then_some(message)))
        };
        let mut rows: Vec<Element<'a, Page>> = Vec::new();
        let worlds = data.worlds.iter().flatten();
        if let Some(world) = worlds.into_iter().find(|w| w.path.is_some()) {
            rows.push(line(
                icon(Icon::World, 18.0, ui.c.text_muted).into(),
                sanitize(&world.name),
                words::world_line(&size(world.size)),
                go(words::play_world(), Page::PlayWorld(world.name.clone())),
            ));
        }
        let server = data.servers.iter().flatten().next();
        if let Some((row, server)) = server.and_then(|r| Some((r, r.server.as_ref()?))) {
            let own = row.icon.as_ref().and_then(|source| env.images.get(source));
            rows.push(line(
                picture(own.unwrap_or_else(|| block("unknown")), 36.0),
                row.name.clone(),
                words::server_line(&row.about),
                go(words::join(), Page::Join(server.address.clone())),
            ));
        }
        (!rows.is_empty()).then(|| section(ui, words::jump_back(), None, None, list(ui, rows)))
    }

    pub(super) fn logs_view<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        if self.log.is_empty() {
            if data.instance.dir.join("logs").is_dir() && data.playtime.launches > 0 {
                return unreadable(env, words::no_log_text(), data.instance.dir.join("logs"));
            }
            let play = text_button(ui, words::play_go())
                .icon(Icon::Play)
                .primary()
                .on_press(Page::Play(false));
            return feedback::empty(
                ui,
                block("unknown"),
                words::no_log(),
                words::no_log_text(),
                vec![play.into()],
            );
        }
        let all = text_button(ui, words::all_logs())
            .icon(Icon::Log)
            .on_press(Page::Go(Route::Section(Section::Logs)));
        let top = row![
            ui.muted(words::log_file()).font(ui.fonts.mono),
            iced::widget::space().width(Fill),
            path::folder(ui, &data.instance.dir.join("logs"), Page::Path),
            all
        ]
        .spacing(8)
        .align_y(Center);
        let crash = data
            .crash
            .as_ref()
            .map(|summary| feedback::banner(ui, Kind::Error, words::crashed(), summary, None));
        let log = console(
            ui,
            CONSOLE,
            &self.log,
            |_| true,
            self.position,
            ui.page_width(),
            Page::Scrolled,
        );
        column![crash, top, log].spacing(12).height(Fill).into()
    }
}

fn latest<'a>(env: &'a Env, data: &'a Data) -> Option<Element<'a, Page>> {
    let ui = &env.ui;
    let shot = data.screenshots.iter().flatten().next()?;
    let all = link(
        ui,
        words::all_shots(),
        ui.md(),
        ui.c.accent_text,
        Page::Tab(InstanceTab::Screenshots),
    );
    let width = 448.0_f32.min(ui.page_width());
    let view = view_shot(env, shot, width);
    Some(section(ui, words::latest_shot(), None, Some(all), view))
}

/// The settings that matter, beside the rest.
fn card<'a>(env: &'a Env, data: &'a Data) -> Element<'a, Page> {
    let ui = &env.ui;
    let config = &data.instance.config;
    let java = config.java.as_ref().map_or_else(
        || words::java_usual().to_string(),
        |java| sanitize(&java.display().to_string()),
    );
    let account = config.username.as_deref().map(|user| {
        let user = sanitize(user);
        if config.profile == Some(true) {
            user
        } else {
            format!("{user} ({})", words::offline_account())
        }
    });
    let snapshot = data
        .snapshots
        .as_ref()
        .ok()
        .and_then(|(list, _)| list.first());
    let snapshot = snapshot.map_or_else(
        || words::none_yet().to_string(),
        |s| date(s.created).chars().take(10).collect(),
    );
    let pack = data.instance.pack.as_ref();
    let pack = pack.map(|p| sanitize(&format!("{} {}", p.name, p.version)));
    let rows = [
        (words::memory(), config.ram.as_deref().map(sanitize)),
        (words::java(), Some(java)),
        (words::account(), account),
        (words::modpack(), pack),
        (words::snapshot(), Some(snapshot)),
        (words::folder(), Some(sanitize(&short(&data.instance.dir)))),
    ];
    let rows = rows.into_iter().filter_map(|(name, value)| {
        let value = value?;
        let name = container(ui.text(name).color(ui.c.text_quiet)).width(128);
        Some(Element::from(
            row![name, ui.text(value).width(Fill)].spacing(8),
        ))
    });
    let edit = text_button(ui, words::edit())
        .small()
        .icon(Icon::Edit)
        .on_press(Page::Tab(InstanceTab::Settings));
    let show = text_button(ui, words::show_all())
        .small()
        .ghost()
        .icon(Icon::File)
        .on_press(Page::Actions(actions::Message::Show));
    let content = column![
        ui.text(words::this()).font(ui.fonts.bold),
        column(rows).spacing(6),
        row![edit, show].spacing(8)
    ]
    .spacing(12);
    let (background, line, radius) = (ui.c.raised, ui.c.line, ui.size.radius_large());
    container(content)
        .width(Fill)
        .padding(16)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: border(line, radius),
            ..container::Style::default()
        })
        .into()
}
