//! The command palette: pages, instances, servers, actions and themes by name.

use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, column, container, mouse_area, opaque, row, stack};
use iced::{Center, Fill, Padding, Task};

use super::app::Message;
use super::icons::Icon;
use super::pages::Env;
use super::prefs::{Backdrop, Change, Mode};
use super::route::{InstanceTab, Route, Section, ServerTab};
use super::strings::palette as words;
use super::widgets::button::surface;
use super::widgets::dialog::scroll;
use super::widgets::input::{field, key};
use super::widgets::{Element, border, icon, rule, shadow};
use crate::shared::curseforge::Site;
use crate::shared::text::sanitize;

const FIELD: &str = "palette";
const LIST: &str = "palette-list";
/// The height of an entry and of the name of a group.
const ROW: f32 = 36.0;
const HEAD: f32 = 30.0;

/// What is offered together, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Page,
    Instance,
    Server,
    Action,
    Theme,
}

impl Group {
    const ALL: [Self; 5] = [
        Self::Page,
        Self::Instance,
        Self::Server,
        Self::Action,
        Self::Theme,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Page => words::pages(),
            Self::Instance => words::instances(),
            Self::Server => words::servers(),
            Self::Action => words::actions(),
            Self::Theme => words::themes(),
        }
    }
}

struct Entry {
    group: Group,
    icon: Icon,
    name: String,
    /// Another name it is found by.
    also: &'static str,
    pick: Pick,
    /// How well it fits what was typed.
    score: usize,
}

#[derive(Clone, Debug)]
pub enum Pick {
    Go(Route),
    Set(Change),
}

#[derive(Default)]
pub struct Palette {
    query: String,
    selected: usize,
    /// Instances and servers, read when it opens.
    found: Vec<(String, Group, Route)>,
}

/// Reads the instances and servers; to be called when it opens.
pub fn open(env: &Env) -> Task<Message> {
    let focus = iced::widget::operation::focus(Id::new(FIELD));
    let instances = env.instances();
    let tested = env.fixed.is_some();
    let read = Task::future(async move {
        let found = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            let names = instances().and_then(|i| i.names().map_err(crate::shared::error));
            for name in names.unwrap_or_default() {
                let route = Route::Instance {
                    name: name.clone(),
                    tab: InstanceTab::Overview,
                };
                found.push((name, Group::Instance, route));
            }
            if !tested && let Ok(servers) = rmlib::extra::server::Servers::load() {
                for name in servers.names().unwrap_or_default() {
                    let route = Route::Server {
                        name: name.clone(),
                        tab: ServerTab::Console,
                    };
                    found.push((name, Group::Server, route));
                }
            }
            found
        });
        Message::PaletteFound(found.await.unwrap_or_default())
    });
    Task::batch([focus, read])
}

impl Palette {
    pub fn typed(&mut self, query: String) -> Task<Message> {
        self.query = query;
        self.selected = 0;
        self.to(0.0)
    }

    pub fn found(&mut self, found: Vec<(String, Group, Route)>) {
        self.found = found;
    }

    fn to(&self, y: f32) -> Task<Message> {
        iced::widget::operation::scroll_to(Id::new(LIST), AbsoluteOffset { x: 0.0, y })
    }

    /// Chooses the next or the one before, and brings it into view.
    pub fn step(&mut self, down: bool, env: &Env, site: Site) -> Task<Message> {
        let entries = self.entries(env, site);
        if entries.is_empty() {
            return Task::none();
        }
        let count = entries.len();
        self.selected = (self.selected + if down { 1 } else { count - 1 }) % count;
        let mut top = 0.0;
        for (at, entry) in entries.iter().enumerate() {
            if at == 0 || entries[at - 1].group != entry.group {
                top += HEAD;
            }
            if at == self.selected {
                break;
            }
            top += ROW;
        }
        // In the middle, where there is room
        self.to((top - height(env) / 2.0 + ROW).max(0.0))
    }

    /// What Enter does.
    pub fn chosen(&self, env: &Env, site: Site) -> Option<Pick> {
        let mut entries = self.entries(env, site);
        (self.selected < entries.len()).then(|| entries.swap_remove(self.selected).pick)
    }

    /// Those that fit, as they are shown.
    fn entries(&self, env: &Env, site: Site) -> Vec<Entry> {
        let entry = |group, icon, name: &str, pick| Entry {
            group,
            icon,
            name: name.to_string(),
            also: "",
            pick,
            score: 0,
        };
        let page = |s: &Section| {
            let go = Pick::Go(Route::Section(*s));
            Entry {
                also: s.title(),
                ..entry(Group::Page, s.icon(), s.name(site), go)
            }
        };
        let mut all: Vec<Entry> = Section::ALL.iter().map(page).collect();
        for (name, group, route) in &self.found {
            let shape = match group {
                Group::Server => Icon::Server,
                _ => Icon::Library,
            };
            all.push(entry(
                *group,
                shape,
                &sanitize(name),
                Pick::Go(route.clone()),
            ));
        }
        let act = |icon, name, pick| entry(Group::Action, icon, name, pick);
        all.extend([
            act(
                Icon::Plus,
                words::new_instance(),
                Pick::Go(Route::InstanceNew),
            ),
            act(
                Icon::Import,
                words::import(),
                Pick::Go(Route::InstanceImport),
            ),
            act(
                Icon::Server,
                words::new_server(),
                Pick::Go(Route::ServerNew),
            ),
        ]);
        let (mode, to) = if env.ui.dark {
            (words::light(), Mode::Light)
        } else {
            (words::dark(), Mode::Dark)
        };
        all.push(act(Icon::Palette, mode, Pick::Set(Change::Mode(to))));
        let (effect, to) = if env.prefs.effect == Backdrop::Off {
            (words::effects_on(), Backdrop::Stars)
        } else {
            (words::effects_off(), Backdrop::Off)
        };
        all.push(act(Icon::Snapshot, effect, Pick::Set(Change::Effect(to))));
        let query = self.query.to_lowercase();
        let typed: Vec<&str> = query.split_whitespace().collect();
        // Many, and seldom looked for
        if !typed.is_empty() {
            for theme in env.themes.names() {
                let pick = Pick::Set(Change::Theme(theme.clone()));
                let name = words::theme(&sanitize(&theme));
                all.push(entry(Group::Theme, Icon::Palette, &name, pick));
            }
        }
        all.retain_mut(|entry| match score(entry, &typed) {
            Some(score) => {
                entry.score = score;
                true
            }
            None => false,
        });
        let best = |group| {
            let scores = all.iter().filter(|e| e.group == group).map(|e| e.score);
            scores.max().unwrap_or(0)
        };
        let mut groups: Vec<(Group, usize)> = Group::ALL.map(|g| (g, best(g))).to_vec();
        groups.sort_by_key(|g| std::cmp::Reverse(g.1));
        let place = |group| groups.iter().position(|g| g.0 == group);
        all.sort_by_key(|e| (place(e.group), std::cmp::Reverse(e.score)));
        all
    }

    /// Puts it over `below`, near the top of the window.
    pub fn over<'a>(
        &'a self,
        env: &'a Env,
        site: Site,
        below: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let ui = &env.ui;
        let plain = |_: &iced::Theme, _| iced::widget::text_input::Style {
            background: iced::Color::TRANSPARENT.into(),
            border: iced::Border::default(),
            icon: ui.c.text_quiet,
            placeholder: ui.c.text_quiet,
            value: ui.c.text,
            selection: ui.c.select_soft,
        };
        let input = field(
            ui,
            FIELD,
            words::placeholder(),
            &self.query,
            false,
            Message::PaletteTyped,
        )
        .on_submit(Message::PaletteChosen)
        .size(super::theme::LG)
        .style(plain);
        let input = row![icon(Icon::Search, 18.0, ui.c.text_quiet), input]
            .spacing(4)
            .align_y(Center)
            .height(52)
            .padding([0, 16]);
        let entries = self.entries(env, site);
        let empty = entries.is_empty().then(|| {
            let text = column![
                ui.strong(words::nothing(&sanitize(&self.query))),
                ui.muted(words::nothing_text())
            ];
            container(text.spacing(6).align_x(Center))
                .width(Fill)
                .padding(48)
                .align_x(Center)
        });
        let mut rows = column![empty];
        let mut group = None;
        for (at, entry) in entries.into_iter().enumerate() {
            if group.replace(entry.group) != Some(entry.group) {
                let title = ui.small(entry.group.title()).font(ui.fonts.medium);
                let title = container(title.color(ui.c.text_quiet));
                rows = rows.push(
                    title
                        .height(HEAD)
                        .padding([0, 12])
                        .align_y(iced::Bottom)
                        .padding(Padding::from([4, 12])),
                );
            }
            let content = row![icon(entry.icon, 16.0, ui.c.text_muted), ui.text(entry.name)]
                .spacing(12)
                .align_y(Center)
                .height(ROW)
                .padding([0, 12]);
            let ground = (at == self.selected).then_some(ui.c.hover);
            let press = Some(Message::PalettePicked(entry.pick));
            rows = rows.push(surface(ui, content, ground, ui.size.radius_small(), press));
        }
        let list = scroll(ui, container(rows).padding(8))
            .id(Id::new(LIST))
            .height(height(env));
        let hint = |name, word| {
            row![key(ui, name), ui.small(word).color(ui.c.text_quiet)]
                .spacing(6)
                .align_y(Center)
        };
        let foot = row![
            hint("↑↓", words::move_word()),
            hint("Enter", words::open_it()),
            hint("Esc", words::close())
        ]
        .spacing(16)
        .padding([8, 16]);
        let (background, line) = (ui.c.overlay, ui.c.line);
        let (radius, shadow) = (ui.size.radius_large(), shadow(ui, 24.0));
        let panel = container(column![input, rule(ui), list, rule(ui), foot])
            .width(608.0_f32.min(ui.window.width - 32.0))
            .style(move |_| container::Style {
                background: Some(background.into()),
                border: border(line, radius),
                shadow,
                ..container::Style::default()
            });
        let scrim = if ui.dark {
            iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6)
        } else {
            iced::Color::from_rgba8(20, 24, 34, 0.38)
        };
        let place = container(opaque(panel))
            .width(Fill)
            .height(Fill)
            .align_x(Center)
            .padding(Padding::ZERO.top(ui.window.height * 0.12))
            .style(move |_| container::background(scrim));
        let cover = mouse_area(place).on_press(Message::PaletteClosed);
        stack![below, opaque(cover)].into()
    }
}

fn height(env: &Env) -> f32 {
    384.0_f32.min(env.ui.window.height * 0.55)
}

/// `None` if a word is missing; more for words at the start.
fn score(entry: &Entry, typed: &[&str]) -> Option<usize> {
    let name = entry.name.to_lowercase();
    let all = format!("{name} {} {}", entry.group.title(), entry.also).to_lowercase();
    typed.iter().try_fold(0, |sum, word| {
        let points = match name.find(word) {
            Some(0) => 3,
            Some(_) if name.split_whitespace().any(|w| w.starts_with(word)) => 2,
            Some(_) => 1,
            None if all.contains(word) => 0,
            None => return None,
        };
        Some(sum + points)
    })
}
