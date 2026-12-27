//! The window around the pages: the bar at the top, the navigation, the header of
//! the page, what runs, and everything that lies over it.

use iced::widget::{
    Id, button, column, container, image, row, scrollable, space, stack, svg, tooltip,
};
use iced::{Center, Fill, FillPortion, Padding};

use rmlib::extra::profiles::{DefaultAccount, ProfileKind};

use super::app::{App, Message};
use super::icons::{self, Icon};
use super::pages::ServerWord;
use super::prefs::{Backdrop, NavPosition};
use super::route::{Route, Section, ServerTab};
use super::strings;
use super::tasks::{Entry, State};
use super::theme::{TIGHT, Ui, XXL};
use super::widgets::button::{icon_button, link, surface, text_button};
use super::widgets::clamp::clamp;
use super::widgets::dialog::{Dialog, scroll};
use super::widgets::effects::particles;
use super::widgets::menu::panel;
use super::widgets::popup::{Place, popup};
use super::widgets::{Element, feedback, icon, rounded, rule, tip};
use crate::shared::text::sanitize;

/// The part of a page that scrolls.
pub const PAGE: &str = "page";

pub fn view(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let main = page(app);
    let window: Element<'_, Message> = if app.route == Route::Welcome {
        main
    } else if ui.nav == NavPosition::Top {
        column![bar(app), nav(app), main].into()
    } else {
        column![bar(app), row![nav(app), main].height(Fill)].into()
    };
    let window = behind(app, window);
    let window = over(app, window);
    if app.toasts.is_empty() {
        return window;
    }
    let toasts = app.toasts.iter().map(|shown| {
        let close = Message::DismissToast(shown.id);
        shown.toast.view(ui, close)
    });
    let toasts = container(column(toasts).spacing(8))
        .align_right(Fill)
        .align_bottom(Fill)
        .padding(16);
    stack![window, toasts].into()
}

/// The picture and the effect behind the window, if there are any.
fn behind<'a>(app: &'a App, window: Element<'a, Message>) -> Element<'a, Message> {
    let prefs = &app.env.prefs;
    let ui = &app.env.ui;
    let effect = prefs.effect != Backdrop::Off;
    if !effect && app.picture.is_none() {
        // Always the same depth, or the state of the widgets would be lost
        return stack![window].into();
    }
    let mut layers = stack![space().width(Fill).height(Fill)];
    if let Some(picture) = &app.picture {
        let dim = ui.c.bg.scale_alpha(prefs.dim);
        let cover =
            container(space().width(Fill).height(Fill)).style(move |_| container::background(dim));
        layers = layers.push(
            image(picture.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(Fill)
                .height(Fill),
        );
        layers = layers.push(cover);
    }
    if effect {
        let clock = if prefs.reduced_motion { 4.0 } else { app.clock };
        layers = layers.push(particles(prefs.effect, clock, ui.c.effects));
    }
    layers.push(window).into()
}

/// The dialogs over the window: that of the page, a question, or the end.
fn over<'a>(app: &'a App, window: Element<'a, Message>) -> Element<'a, Message> {
    let ui = &app.env.ui;
    if app.quitting {
        let words = column![
            ui.muted(strings::quitting_text()),
            feedback::progress(ui, None, 8.0)
        ];
        let dialog = Dialog {
            title: strings::quitting().into(),
            body: words.spacing(16).into(),
            buttons: Vec::new(),
            close: Message::Nothing,
            drawer: false,
        };
        return dialog.over(ui, window);
    }
    // Always the same depth, or the state of the widgets below would be lost
    let window = match &app.palette {
        Some(palette) => palette.over(&app.env, app.pages.site(&app.route), window),
        None => stack![window].into(),
    };
    let window = match app.pages.dialog(&app.route, &app.env) {
        Some(dialog) => dialog.map(Message::Page).over(ui, window),
        None => stack![window].into(),
    };
    match &app.confirm {
        Some(confirm) => confirm
            .dialog(ui, &app.typed, Message::Typed, Message::Yes, Message::No)
            .over(ui, window),
        None => stack![window].into(),
    }
}

fn bar(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let brand = ui.c.brand;
    let word = svg(icons::wordmark())
        .width(34)
        .height(14)
        .style(move |_, _| svg::Style { color: Some(brand) });
    let logo = row![svg(icons::logo()).width(26).height(26), word]
        .spacing(8)
        .align_y(Center);
    let back = if app.history.is_empty() {
        let off = icon(Icon::ArrowLeft, 18.0, ui.c.line_strong);
        container(off).center(ui.size.control_small + 2.0).into()
    } else {
        icon_button(ui, Icon::ArrowLeft, strings::back(), true, Message::Back)
    };
    let left = row![logo, back].spacing(12).align_y(Center).width(Fill);
    let right = row![space().width(Fill), hosted(app), account(app), running(app)]
        .spacing(12)
        .align_y(Center)
        .width(Fill);
    // In a small window the account needs the room
    let share = if ui.window.width < 1100.0 { 1 } else { 2 };
    let quick = container(quick(ui))
        .max_width(416)
        .width(FillPortion(share));
    container(row![left, quick, right].spacing(12).align_y(Center))
        .center_y(ui.size.top_bar)
        .width(Fill)
        .padding(Padding::ZERO.left(14).right(12))
        .into()
}

/// Looks like a field, and opens the palette.
fn quick(ui: &Ui) -> Element<'_, Message> {
    let content = row![
        icon(Icon::Search, 16.0, ui.c.text_quiet),
        container(ui.text(strings::palette::open()).color(ui.c.text_quiet)).width(Fill),
        super::widgets::input::key(ui, "Ctrl K")
    ]
    .spacing(10)
    .align_y(Center);
    let (ground, line, strong) = (ui.c.surface, ui.c.line, ui.c.line_strong);
    let radius = ui.size.radius;
    button(container(content).center_y(Fill))
        .width(Fill)
        .height(34)
        .padding(Padding::ZERO.left(12).right(6))
        .on_press(Message::Palette)
        .style(move |_, status| {
            let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(ground.into()),
                border: super::widgets::border(if over { strong } else { line }, radius),
                ..button::Style::default()
            }
        })
        .into()
}

fn kind_icon(kind: ProfileKind) -> Icon {
    match kind {
        ProfileKind::Ms => Icon::Microsoft,
        ProfileKind::Ely => Icon::Spruce,
    }
}

fn kind_word(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Ms => strings::microsoft(),
        ProfileKind::Ely => strings::ely(),
    }
}

/// The account shown in the title bar, and the menu of them.
fn account(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let current = app.default_account.as_ref();
    let name: String = current.map_or_else(
        || strings::account::none().into(),
        |account| sanitize(account.username()),
    );
    // What does not fit would push the running things out of the window
    let short: String = if name.chars().count() > 20 {
        name.chars().take(19).chain(['…']).collect()
    } else {
        name
    };
    let button = text_button(ui, short)
        .icon(match current {
            Some(DefaultAccount::Profile { kind, .. }) => kind_icon(*kind),
            _ => Icon::User,
        })
        .small()
        .ghost()
        .on_press(Message::AccountMenu(!app.account_menu));
    let menu = app.account_menu.then(|| {
        let item = |label: String, shape, press| {
            let content = row![icon(shape, 16.0, ui.c.text_muted), ui.text(label)]
                .spacing(8)
                .align_y(Center);
            let content = container(content).padding([6, 12]);
            let radius = ui.size.radius_small();
            Element::from(surface(ui, content, None, radius, Some(press)))
        };
        let mut items: Vec<Element<'_, Message>> = app
            .accounts
            .iter()
            .map(|(name, kind)| {
                let chosen = matches!(
                    current,
                    Some(DefaultAccount::Profile { kind: k, username }) if k == kind && username == name
                );
                let words = column![
                    clamp(ui, sanitize(name), 1),
                    ui.small(kind_word(*kind)).color(ui.c.text_quiet)
                ]
                .width(Fill);
                let mark = chosen.then(|| icon(Icon::Check, 16.0, ui.c.accent_text));
                let content = row![icon(kind_icon(*kind), 18.0, ui.c.text_muted), words, mark]
                    .spacing(10)
                    .align_y(Center);
                let content = container(content).padding([6, 12]);
                let press = Message::Account(name.clone(), *kind);
                surface(ui, content, None, ui.size.radius_small(), Some(press)).into()
            })
            .collect();
        if !items.is_empty() {
            items.push(rule(ui));
        }
        let go = |section| Message::Go(Route::Section(section));
        items.push(item(
            strings::account::accounts().into(),
            Icon::User,
            go(Section::Accounts),
        ));
        items.push(item(
            strings::account::skins().into(),
            Icon::Shirt,
            go(Section::Skins),
        ));
        let accounts = app.accounts.len() as f32 * 54.0;
        let height = (accounts + 3.0 * 34.0 + 12.0).min(420.0);
        let list = scroll(ui, column(items).padding(6));
        panel(ui, 240.0, height, list.into())
    });
    popup(button, menu, Place::End, Message::AccountMenu(false))
        .stays()
        .into()
}

/// The server that runs, or how many do: a click goes there.
fn hosted(app: &App) -> Option<Element<'_, Message>> {
    let ui = &app.env.ui;
    let (label, go) = match &app.hosted[..] {
        [] => return None,
        [server] => (sanitize(&server.name), to_server(&server.name)),
        servers => (
            strings::servers_running(servers.len()),
            Message::Go(Route::Section(Section::Servers)),
        ),
    };
    // In a small window the account needs the room
    let words = (ui.window.width >= 1100.0).then(|| {
        let words = clamp(ui, label.clone(), 1).tight();
        container(words).max_width(160)
    });
    let content = row![icon(Icon::Server, 18.0, ui.c.success.text), words]
        .spacing(8)
        .align_y(Center);
    let (hover, radius) = (ui.c.hover, ui.size.radius_small());
    let button = button(container(content).center_y(30).padding([0, 7]))
        .padding(0)
        .on_press(go)
        .style(move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| hover.into()),
            border: rounded(radius),
            ..button::Style::default()
        });
    let hint = strings::server_runs(&label);
    Some(tip(ui, button, hint, tooltip::Position::Left))
}

fn to_server(name: &str) -> Message {
    Message::Go(Route::Server {
        name: name.to_string(),
        tab: ServerTab::Console,
    })
}

/// How much runs, and the list of it.
fn running(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let games = app.env.games.active().filter(|game| {
        // Those that are being prepared are in the queue already
        !matches!(game.state, super::games::State::Preparing(_))
    });
    let games: Vec<_> = games.collect();
    let count = app.env.tasks.active() + games.len() + app.hosted.len();
    let failed = app
        .env
        .tasks
        .entries()
        .any(|e| matches!(e.state, State::Failed(_)));
    let ink = if failed {
        ui.c.error.text
    } else {
        ui.c.text_muted
    };
    // In a small window next to the server there is only room for the number
    let words = (count > 0).then(|| {
        let words = if ui.window.width < 1100.0 {
            count.to_string()
        } else {
            strings::running(count)
        };
        ui.small(words)
            .line_height(TIGHT)
            .wrapping(iced::widget::text::Wrapping::None)
    });
    let content = row![icon(Icon::Tasks, 18.0, ink), words]
        .spacing(8)
        .align_y(Center);
    let current = app.env.tasks.entries().find(|e| e.state == State::Running);
    let progress = current.map(|entry| {
        let bar = feedback::progress(ui, entry.share(), 3.0);
        container(bar).align_bottom(Fill).padding([2, 7])
    });
    let (hover, radius, open) = (ui.c.hover, ui.size.radius_small(), app.tray);
    let content = container(content).center_y(30).padding([0, 7]);
    let button = button(stack![content, progress])
        .padding(0)
        .on_press(Message::Tray(!app.tray))
        .style(move |_, status| button::Style {
            background: (open
                || matches!(status, button::Status::Hovered | button::Status::Pressed))
            .then(|| hover.into()),
            border: rounded(radius),
            ..button::Style::default()
        });
    let button = tip(ui, button, strings::tasks(), tooltip::Position::Left);
    let tray = app.tray.then(|| tray(app, &games));
    popup(button, tray, Place::End, Message::Tray(false))
        .stays()
        .into()
}

fn tray<'a>(app: &'a App, games: &[&'a super::games::Game]) -> Element<'a, Message> {
    let ui = &app.env.ui;
    let ended = app.env.tasks.entries().any(|e| !e.active());
    let clear = ended.then(|| {
        text_button(ui, strings::tasks_clear())
            .ghost()
            .small()
            .on_press(Message::ClearTasks)
    });
    let head = row![
        ui.text(strings::tasks()).font(ui.fonts.bold),
        space().width(Fill),
        clear
    ]
    .align_y(Center);
    let head = container(head)
        .center_y(44)
        .padding(Padding::ZERO.left(16).right(8));
    let games = games.iter().map(|game| {
        let since = game.since.unwrap_or(app.env.now);
        let time = app.env.now.saturating_duration_since(since).as_secs();
        let detail = format!("{} · {}", strings::game_running(), strings::clock(time));
        let show = Message::Go(Route::Game(game.spec.key.clone()));
        let title = game.spec.title.as_str();
        let end = link(ui, strings::show_log(), ui.sm(), ui.c.accent_text, show);
        line(
            ui,
            Icon::Gamepad,
            title,
            detail,
            ui.c.text_muted,
            None,
            Some(end),
        )
    });
    let tasks = app.env.tasks.entries().map(|entry| task(ui, entry));
    let servers = app.hosted.iter().map(|server| {
        let word = match server.state {
            ServerWord::Starting => strings::state_starting(),
            ServerWord::Stopping => strings::state_stopping(),
            _ => strings::state_running(),
        };
        let detail = format!("{word} · {}", server.about);
        let show = to_server(&server.name);
        let end = link(ui, strings::open_server(), ui.sm(), ui.c.accent_text, show);
        let (title, ink) = (server.name.as_str(), ui.c.text_muted);
        line(ui, Icon::Server, title, detail, ink, None, Some(end))
    });
    let mut lines: Vec<Element<'a, Message>> = games.chain(servers).chain(tasks).collect();
    if lines.is_empty() {
        lines.push(
            container(
                column![
                    ui.strong(strings::tasks_empty()),
                    ui.small(strings::tasks_empty_text())
                ]
                .spacing(4),
            )
            .padding(Padding::new(16.0).top(4))
            .into(),
        );
    }
    let list = scroll(ui, column(lines));
    let content = column![head, list].into();
    panel(ui, 384.0, 512.0_f32.min(ui.window.height - 64.0), content)
}

fn task<'a>(ui: &'a Ui, entry: &'a Entry) -> Element<'a, Message> {
    let (shape, ink) = match &entry.state {
        State::Waiting => (Icon::Clock, ui.c.text_muted),
        State::Running => (Icon::Download, ui.c.text_muted),
        State::Done(_) => (Icon::Success, ui.c.success.text),
        State::Failed(_) => (Icon::Error, ui.c.error.text),
        State::Stopped => (Icon::Stop, ui.c.text_muted),
    };
    let button = if entry.can_stop() {
        let stop = Message::StopTask(entry.id);
        Some(icon_button(ui, Icon::Close, strings::stop(), true, stop))
    } else if entry.active() {
        None
    } else {
        let dismiss = Message::DismissTask(entry.id);
        Some(icon_button(
            ui,
            Icon::Close,
            strings::dismiss(),
            true,
            dismiss,
        ))
    };
    let share = (entry.state == State::Running).then(|| entry.share());
    let detail = match &entry.state {
        State::Failed(e) => format!("{}. {e}", strings::task_failed_word()),
        _ => entry.detail(),
    };
    line(ui, shape, &entry.title, detail, ink, share, button)
}

fn line<'a>(
    ui: &Ui,
    shape: Icon,
    title: &'a str,
    detail: String,
    ink: iced::Color,
    share: Option<Option<f32>>,
    end: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let detail = ui
        .small(detail)
        .color(ink)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
    let words = column![
        clamp(ui, title, 1).font(ui.fonts.medium),
        detail,
        share.map(|share| feedback::progress(ui, share, 4.0))
    ]
    .spacing(3)
    .width(Fill);
    let content = row![icon(shape, 18.0, ink), words, end]
        .spacing(12)
        .align_y(Center);
    column![
        rule(ui),
        container(content).padding(Padding {
            top: 8.0,
            right: 8.0,
            bottom: 12.0,
            left: 16.0,
        })
    ]
    .into()
}

fn nav(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let site = app.pages.site(&app.route);
    let item = |section: Section| {
        let on = app.route.section() == section;
        entry(ui, section, section.name(site), on)
    };
    let sections: Vec<Section> = app.env.prefs.sections().collect();
    let hidden = scrollable::Scrollbar::hidden();
    if ui.nav == NavPosition::Top {
        let items = row(sections.into_iter().map(item)).spacing(2);
        return container(scrollable(items).direction(scrollable::Direction::Horizontal(hidden)))
            .padding(Padding::from([0.0, 12.0]).bottom(8))
            .into();
    }
    // Settings stay at the bottom
    let (end, rest): (Vec<_>, Vec<_>) = sections.into_iter().partition(|s| *s == Section::Settings);
    let items = column(rest.into_iter().map(item)).spacing(2);
    let items = scrollable(items)
        .direction(scrollable::Direction::Vertical(hidden))
        .height(Fill);
    container(column![items, column(end.into_iter().map(item))].spacing(2))
        .width(ui.nav_width())
        .height(Fill)
        .padding(Padding {
            top: 4.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        })
        .into()
}

fn entry<'a>(ui: &'a Ui, section: Section, title: &'static str, on: bool) -> Element<'a, Message> {
    let c = ui.c;
    let shape = icon(section.icon(), 18.0, if on { c.tab } else { c.text_muted });
    let name = || {
        iced::widget::text(title)
            .size(ui.md())
            .font(ui.fonts.medium)
            .line_height(TIGHT)
    };
    let mark = |width: f32, height: f32| {
        container(space().width(width).height(height)).style(move |_| container::background(c.tab))
    };
    let (content, mark, height): (Element<'_, Message>, _, _) = match ui.nav {
        NavPosition::Left => (
            container(row![shape, name()].spacing(12).align_y(Center))
                .center_y(Fill)
                .width(Fill)
                .padding([0, 12])
                .into(),
            container(mark(3.0, 16.0)).center_y(Fill),
            ui.size.nav_item,
        ),
        NavPosition::Icons => (
            container(shape).center(Fill).into(),
            container(mark(3.0, 16.0)).center_y(Fill),
            ui.size.nav_item,
        ),
        NavPosition::Top => (
            container(row![shape, name()].spacing(8).align_y(Center))
                .center_y(Fill)
                .padding([0, 11])
                .into(),
            container(
                container(space().width(Fill).height(2))
                    .style(move |_| container::background(c.tab)),
            )
            .align_bottom(Fill)
            .padding([0, 11]),
            32.0,
        ),
    };
    let radius = ui.size.radius;
    let item = button(stack![content, on.then_some(mark)])
        .height(height)
        .padding(0)
        .on_press(Message::Go(Route::Section(section)))
        .style(move |_, status| {
            let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if on {
                    Some(c.select_soft.into())
                } else {
                    over.then(|| c.hover.into())
                },
                text_color: if on || over { c.text } else { c.text_muted },
                border: rounded(radius),
                ..button::Style::default()
            }
        });
    match ui.nav {
        NavPosition::Icons => tip(ui, item.width(Fill), title, tooltip::Position::Right),
        NavPosition::Left => item.width(Fill).into(),
        NavPosition::Top => item.into(),
    }
}

fn page(app: &App) -> Element<'_, Message> {
    let ui = &app.env.ui;
    let header = app.pages.header(&app.route, &app.env);
    let crumbs = (!header.crumbs.is_empty()).then(|| {
        let mut parts: Vec<Element<'_, Message>> = Vec::new();
        for (name, route) in header.crumbs {
            let go = Message::Go(route);
            parts.push(link(ui, name, ui.sm(), ui.c.text_muted, go));
            parts.push(icon(Icon::ChevronRight, 12.0, ui.c.text_quiet).into());
        }
        let here = clamp(ui, header.title.clone(), 1)
            .size(ui.sm())
            .color(ui.c.text_quiet);
        parts.push(here.into());
        container(row(parts).spacing(4).align_y(Center)).padding(Padding::ZERO.bottom(4))
    });
    let title = clamp(ui, header.title, 2)
        .size(XXL)
        .font(ui.fonts.bold)
        .tight();
    let subtitle = (!header.subtitle.is_empty()).then(|| ui.muted(header.subtitle));
    let actions = row(header.actions.into_iter().map(|a| a.map(Message::Page)))
        .spacing(8)
        .align_y(Center);
    let title = container(
        row![
            header.lead.map(|lead| lead.map(Message::Page)),
            column![title, subtitle].spacing(3).width(Fill),
            actions
        ]
        .spacing(16)
        .align_y(Center),
    );
    let head = column![
        crumbs,
        // At least as high as a button
        row![space().width(0).height(ui.size.control), title].align_y(Center),
        header
            .tabs
            .map(|tabs| container(tabs.map(Message::Page)).padding(Padding::ZERO.top(12))),
        header.toolbar.map(|toolbar| {
            container(toolbar.map(Message::Page)).padding(Padding::ZERO.top(28).bottom(12))
        }),
    ];
    let side = ui.size.page_x;
    let head = container(head).padding(Padding {
        top: 16.0,
        right: side,
        bottom: 0.0,
        left: side,
    });
    let view = app.pages.view(&app.route, &app.env).map(Message::Page);
    let body: Element<'_, Message> = if header.fill {
        container(view)
            .height(Fill)
            .width(Fill)
            .padding(Padding {
                top: 16.0,
                right: side,
                bottom: 16.0,
                left: side,
            })
            .into()
    } else {
        let view = container(view).width(Fill).padding(Padding {
            top: 16.0,
            right: side,
            bottom: 48.0,
            left: side,
        });
        scroll(ui, view)
            .id(Id::new(PAGE))
            .width(Fill)
            .height(Fill)
            .into()
    };
    let see_through = app.picture.is_some() || app.env.prefs.effect != Backdrop::Off;
    let (mut surface, line) = (ui.c.surface, ui.c.line);
    if see_through {
        surface = surface.scale_alpha(0.82);
    }
    // A line at the top and the left, round where they meet
    let (corner, left) = if ui.nav == NavPosition::Top {
        (0.0, 0.0)
    } else {
        (ui.size.radius_large(), 1.0)
    };
    let shape = move |color: iced::Color, radius: f32| container::Style {
        background: Some(color.into()),
        border: iced::Border {
            radius: iced::border::top_left(radius),
            ..iced::Border::default()
        },
        ..container::Style::default()
    };
    let inner = container(column![head, body])
        .width(Fill)
        .height(Fill)
        .style(move |_| shape(surface, (corner - 1.0).max(0.0)));
    container(inner)
        .width(Fill)
        .height(Fill)
        .padding(Padding::ZERO.top(1).left(left))
        .style(move |_| {
            let mut style = shape(line, corner);
            // A ground under the page would hide what is behind
            if see_through {
                style.background = None;
            }
            style
        })
        .into()
}
