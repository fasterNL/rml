//! Every command of rml as a form, made from the clap definitions as in the
//! terminal interface. The command runs as a child `rml`.

use std::path::PathBuf;

use iced::futures::channel::mpsc;
use iced::futures::{FutureExt, StreamExt};
use iced::keyboard::Key;
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use tokio::sync::watch;

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::route::Route;
use crate::gui::strings::{self, commands as words};
use crate::gui::terminal;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, surface, text_button};
use crate::gui::widgets::console::{Log, Position, console, to_end};
use crate::gui::widgets::dialog::{self, Confirm};
use crate::gui::widgets::feedback::{self, Kind as Tone};
use crate::gui::widgets::input::{self, search, select, switch, tabs};
use crate::shared::Outcome;
use crate::shared::command::{Invocation, run};
use crate::shared::form::{Form, Kind, Spec, Value, secret_from, specs};
use crate::shared::suggest::{Ask, Candidate};
use crate::shared::suggest_find::find;
use crate::shared::text::{Masker, clean, sanitize};

const FIND: &str = "command-find";
const OUTPUT: &str = "command-output";
/// Suggestions shown under a field.
const SUGGESTED: usize = 12;

/// What was typed; it may be a password, so it is never printed.
#[derive(Clone, Default)]
pub struct Typed(String);

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("…")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Form,
    Output,
}

#[derive(Default)]
pub struct Commands {
    specs: Vec<Spec>,
    find: String,
    form: Option<Form>,
    tab: Tab,
    log: Log,
    position: Position,
    /// The command that runs or ran, with secrets hidden.
    ran: String,
    /// How it ended; `None` while it runs or before anything did.
    outcome: Option<Outcome<()>>,
    stop: Option<watch::Sender<bool>>,
    /// Numbers the runs, so that an old one does not write into a new one.
    run: u64,
    /// Waits for the yes.
    pending: Option<Invocation>,
    /// Numbers what was asked for suggestions.
    asked: u64,
}

#[derive(Clone, Debug)]
pub enum Message {
    Find(String),
    Choose(String),
    Tab(Tab),
    Text(usize, Typed),
    Flag(usize, bool),
    Option(usize, Option<usize>),
    Suggest(usize),
    Suggested(u64, Vec<Candidate>),
    Take(usize),
    Clear,
    Run,
    Confirmed,
    Stop,
    Printed(u64, Vec<String>),
    Ended(u64, Outcome<()>),
    Scrolled(Position),
    Copy(String),
}

/// Reads what can be suggested; the directory of the game comes from the form.
fn suggest(number: u64, mut ask: Ask, instance: Option<String>, env: &Env) -> Task<Message> {
    let instances = env.instances();
    Task::future(async move {
        if ask.game_dir.is_none()
            && let Some(name) = instance
        {
            let dir = tokio::task::spawn_blocking(move || {
                let found = instances().ok()?.get(&name).ok()?;
                Some(found.dir)
            });
            ask.game_dir = dir.await.ok().flatten();
        }
        Message::Suggested(number, find(ask).await)
    })
}

impl Commands {
    fn ask(&mut self, env: &Env) -> Effect<Message> {
        let Some(form) = &mut self.form else {
            return Effect::none();
        };
        let dir = form
            .value("game_path")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let instance = form
            .value("instance_name")
            .or_else(|| form.value("instance"))
            .or_else(|| {
                form.spec
                    .title()
                    .starts_with("instance")
                    .then(|| form.value("name"))
                    .flatten()
            });
        // Tests read nothing of the user
        let Some(ask) = form.ask(dir, env.offline || env.fixed.is_some()) else {
            return Effect::none();
        };
        if env.fixed.is_some() {
            return Effect::none();
        }
        self.asked += 1;
        Do::Run(suggest(self.asked, ask, instance, env)).into()
    }

    /// Makes the field the one that suggestions are for.
    fn enter(&mut self, at: usize) {
        if let Some(form) = &mut self.form
            && form.at != at
        {
            form.at = at;
            form.entered();
        }
    }

    fn start(&mut self, invocation: Invocation) -> Effect<Message> {
        if invocation.terminal {
            return match terminal::open(&invocation) {
                Ok(()) => Effect::toast(Tone::Info, words::in_terminal()),
                Err(e) => Effect::toast(Tone::Error, e),
            };
        }
        self.run += 1;
        let number = self.run;
        self.log = Log::default();
        self.position = Position::default();
        self.ran = invocation.shown.clone();
        self.outcome = None;
        self.tab = Tab::Output;
        let (stop, stopped) = watch::channel(false);
        self.stop = Some(stop);
        let events = async move {
            let (sender, events) = mpsc::unbounded();
            tokio::spawn(async move {
                let mut masker = Masker::default();
                let show = |lines: Vec<String>| {
                    let lines = masker.clean(&lines);
                    let _ = sender.unbounded_send(Message::Printed(number, lines));
                };
                let outcome = run(&invocation, stopped, show).await;
                let outcome = outcome.map(|_| ()).map_err(|e| clean(&e));
                let _ = sender.unbounded_send(Message::Ended(number, outcome));
            });
            events
        };
        Do::Run(Task::stream(events.into_stream().flatten())).into()
    }

    fn running(&self) -> bool {
        self.stop.is_some()
    }

    /// Runs the command of the form if it is complete, after a yes where it
    /// loses something.
    fn submit(&mut self, env: &Env) -> Effect<Message> {
        if self.running() {
            return Effect::toast(Tone::Warning, words::busy());
        }
        let Some(form) = &mut self.form else {
            return Effect::none();
        };
        let mut wanted = form.clone();
        if env.offline && wanted.position("offline").is_some() {
            wanted.set("offline", "true");
        }
        let question = wanted.confirm();
        let mut invocation = match wanted.build() {
            Ok(invocation) => invocation,
            Err(e) => {
                form.error = Some(e);
                return Effect::none();
            }
        };
        form.error = None;
        // The game is started without questions
        invocation.terminal &= wanted.spec.path.first().is_none_or(|p| p != "run");
        let refused = if wanted.exposes() {
            Some(words::exposes())
        } else if invocation.terminal && !terminal::takes(&invocation) {
            Some(words::needs_terminal())
        } else if env.offline && wanted.spec.title() == "server status" && wanted.flag("public_ip")
        {
            Some(words::offline_ip())
        } else {
            None
        };
        if let Some(refused) = refused {
            form.error = Some(refused.into());
            return Effect::none();
        }
        let Some(lines) = question else {
            form.forget_secrets();
            return self.start(invocation);
        };
        // Typed again rather than kept behind a question
        form.forget_secrets();
        self.pending = Some(invocation);
        Do::Confirm(Confirm {
            title: words::confirm_title(&wanted.spec.title()),
            text: lines.join("\n"),
            button: words::run_it(),
            danger: true,
            word: None,
            yes: Message::Confirmed,
        })
        .into()
    }

    fn list<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let find = self.find.to_lowercase();
        let chosen = self.form.as_ref().map(|f| f.spec.title());
        let mut group = "";
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        for spec in &self.specs {
            let title = spec.title();
            let words_of = format!("{title} {}", spec.about).to_lowercase();
            if !find.split_whitespace().all(|w| words_of.contains(w)) {
                continue;
            }
            let first = spec.path.first().map_or("", String::as_str);
            let nested = spec.path.len() > 1;
            if nested && first != group {
                rows.push(
                    container(ui.small(first).font(ui.fonts.bold))
                        .padding(iced::Padding::ZERO.top(8).left(8))
                        .into(),
                );
            }
            group = first;
            let name = if nested {
                spec.path[1..].join(" ")
            } else {
                title.clone()
            };
            let on = chosen.as_ref() == Some(&title);
            let content = container(ui.sized(name, ui.sm()))
                .padding(iced::Padding::from([4, 8]).left(if nested { 20 } else { 8 }));
            let ground = on.then_some(ui.c.select_soft);
            rows.push(
                surface(
                    ui,
                    content,
                    ground,
                    ui.size.radius_small(),
                    Some(Message::Choose(title)),
                )
                .into(),
            );
        }
        if rows.is_empty() {
            rows.push(ui.small(words::none_matches()).into());
        }
        let field = search(ui, FIND, words::find(), &self.find, 232.0, Message::Find);
        column![
            field,
            dialog::scroll(ui, column(rows).padding(iced::Padding::ZERO.right(8))).height(Fill)
        ]
        .spacing(8)
        .width(232)
        .into()
    }

    /// The suggestions of the field, to be pressed.
    fn suggestions<'a>(&'a self, env: &'a Env, form: &'a Form) -> Option<Element<'a, Message>> {
        let ui = &env.ui;
        let (found, chosen) = form.suggestions();
        if found.is_empty() {
            return form
                .suggest
                .waiting
                .then(|| ui.small(strings::loading()).into());
        }
        let more = found.len().saturating_sub(SUGGESTED);
        let chips = found.into_iter().take(SUGGESTED).enumerate();
        let chips = chips.map(|(n, one)| {
            let button = text_button(ui, sanitize(&one.value))
                .small()
                .on_press(Message::Take(n));
            let button = if chosen == Some(n) {
                button.primary()
            } else {
                button.ghost()
            };
            button.into()
        });
        let more = (more > 0).then(|| ui.small(words::more(more)).color(ui.c.text_quiet));
        Some(
            column![row(chips).spacing(4).wrap(), more]
                .spacing(2)
                .into(),
        )
    }

    fn field<'a>(&'a self, env: &'a Env, form: &'a Form, at: usize) -> Element<'a, Message> {
        let ui = &env.ui;
        let field = &form.spec.fields[at];
        let required = field
            .required
            .then(|| ui.small(words::required()).color(ui.c.warning.text));
        let head = row![
            ui.text(field.label.as_str()).font(ui.fonts.medium),
            required
        ]
        .spacing(8)
        .align_y(Center);
        let text = |input: &str| {
            let hint = if field.default.is_empty() {
                String::new()
            } else {
                strings::commands::default_is(&field.default)
            };
            // A password, on its own or among the settings of a server
            let secret = field.secret || secret_from(input).is_some();
            input::field(ui, "", &hint, input, false, move |t| {
                Message::Text(at, Typed(t))
            })
            .secure(secret)
            .on_submit(Message::Run)
        };
        let lists = !field.secret
            && !matches!(field.kind, Kind::Choice(_))
            && (field.path
                || field.completer.is_some()
                || !field.values.is_empty()
                || matches!(
                    field.id.as_str(),
                    "version_id"
                        | "version"
                        | "game_version"
                        | "core_version"
                        | "fabric"
                        | "quilt"
                        | "neoforge"
                        | "forge"
                        | "world"
                        | "backup"
                        | "server"
                ));
        let open = lists.then(|| {
            icon_button(
                ui,
                Icon::ChevronDown,
                words::suggest(),
                false,
                Message::Suggest(at),
            )
        });
        let control: Element<'a, Message> = match (&form.values[at], &field.kind) {
            (Value::Flag(on), _) => {
                let word = if *on { strings::on() } else { strings::off() };
                switch(ui, word, *on, move |on| Message::Flag(at, on))
            }
            (Value::Choice(chosen), Kind::Choice(values)) => {
                let mut options = vec![words::not_set().to_string()];
                options.extend(values.iter().map(|v| v.0.clone()));
                let now = options[chosen.map_or(0, |i| i + 1)].clone();
                let all = options.clone();
                select(ui, options, Some(now), move |name| {
                    let found = all.iter().position(|o| *o == name);
                    Message::Option(at, found.and_then(|i| i.checked_sub(1)))
                })
            }
            (Value::Optional(on, value), _) => row![
                input::check(ui, "", *on, move |on| Message::Flag(at, on)),
                text(value.text()),
                open
            ]
            .spacing(8)
            .align_y(Center)
            .into(),
            (Value::Text(value), _) => row![text(value.text()), open]
                .spacing(8)
                .align_y(Center)
                .into(),
            (Value::Choice(_), _) => space().into(),
        };
        let help = (!field.help.is_empty())
            .then(|| ui.small(sanitize(&field.help)).color(ui.c.text_quiet));
        let suggestions = (form.at == at)
            .then(|| self.suggestions(env, form))
            .flatten();
        column![head, control, suggestions, help].spacing(4).into()
    }

    fn form_view<'a>(&'a self, env: &'a Env, form: &'a Form) -> Element<'a, Message> {
        let ui = &env.ui;
        let title = format!("rml {}", form.spec.title());
        let head = column![
            ui.heading(title, crate::gui::theme::XL),
            ui.muted(sanitize(&form.spec.about))
        ]
        .spacing(4);
        let fields = (0..form.values.len()).map(|at| self.field(env, form, at));
        let none = form
            .values
            .is_empty()
            .then(|| ui.muted(words::no_arguments()));
        let body = column![head, none, column(fields).spacing(16)]
            .spacing(16)
            .padding(iced::Padding::ZERO.right(16).bottom(8));

        let line = form.preview();
        let wrong = form
            .error
            .as_ref()
            .map(|e| feedback::banner(ui, Tone::Error, words::cannot_run(), e, None));
        let exposed = form
            .exposes()
            .then(|| ui.small(words::exposes()).color(ui.c.warning.text));
        let preview = row![
            container(
                ui.sized(line.clone(), ui.sm())
                    .font(ui.fonts.mono)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            )
            .width(Fill),
            icon_button(
                ui,
                Icon::Copy,
                strings::copy_command(),
                true,
                Message::Copy(line)
            )
        ]
        .spacing(8)
        .align_y(Center);
        let buttons = row![
            text_button(ui, words::clear())
                .ghost()
                .on_press(Message::Clear),
            space().width(Fill),
            text_button(ui, words::run())
                .icon(Icon::Play)
                .primary()
                .on_press_maybe((!self.running()).then_some(Message::Run)),
        ]
        .align_y(Center);
        column![
            dialog::scroll(ui, body).height(Fill),
            wrong,
            exposed,
            crate::gui::widgets::rule(ui),
            preview,
            buttons
        ]
        .spacing(8)
        .into()
    }

    fn output<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let (status, color) = match &self.outcome {
            _ if self.ran.is_empty() => (words::nothing_ran().into(), ui.c.text_quiet),
            _ if self.running() => (words::running(&self.ran), ui.c.text),
            Some(Ok(())) => (words::done(&self.ran), ui.c.success.text),
            Some(Err(e)) => (words::failed(&self.ran, e), ui.c.error.text),
            None => (self.ran.clone(), ui.c.text_quiet),
        };
        let stop = self.running().then(|| {
            text_button(ui, strings::stop())
                .icon(Icon::Stop)
                .on_press(Message::Stop)
        });
        let width = ui.page_width() - 248.0;
        column![
            row![container(ui.text(status).color(color)).width(Fill), stop]
                .spacing(8)
                .align_y(Center),
            console(
                ui,
                OUTPUT,
                &self.log,
                |_| true,
                self.position,
                width,
                Message::Scrolled
            )
        ]
        .spacing(8)
        .into()
    }
}

impl Page for Commands {
    type Message = Message;

    fn open(&mut self, _: &Route, _: &Env) -> Effect<Message> {
        if self.specs.is_empty() {
            self.specs = specs();
        }
        if self.position.follows {
            return Do::Run(to_end(OUTPUT)).into();
        }
        Effect::none()
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Find(text) => self.find = text,
            Message::Choose(title) => {
                let found = self.specs.iter().find(|s| s.title() == title);
                self.form = found.map(|spec| Form::new(spec.clone()));
                self.tab = Tab::Form;
                return self.ask(env);
            }
            Message::Tab(tab) => {
                self.tab = tab;
                if tab == Tab::Output && self.position.follows {
                    return Do::Run(to_end(OUTPUT)).into();
                }
            }
            Message::Text(at, Typed(text)) => {
                self.enter(at);
                let Some(form) = &mut self.form else {
                    return Effect::none();
                };
                match form.values.get_mut(at) {
                    Some(Value::Text(input)) => *input = text.into(),
                    Some(Value::Optional(on, input)) => {
                        *on = !text.is_empty();
                        *input = text.into();
                    }
                    _ => return Effect::none(),
                }
                form.edited();
                form.revalidate();
                return self.ask(env);
            }
            Message::Flag(at, value) => {
                if let Some(form) = &mut self.form {
                    if let Some(Value::Flag(on) | Value::Optional(on, _)) = form.values.get_mut(at)
                    {
                        *on = value;
                    }
                    form.revalidate();
                }
            }
            Message::Option(at, chosen) => {
                if let Some(form) = &mut self.form {
                    if let Some(Value::Choice(value)) = form.values.get_mut(at) {
                        *value = chosen;
                    }
                    form.revalidate();
                    if form.position("core") == Some(at) {
                        form.follow_core();
                    }
                }
            }
            Message::Suggest(at) => {
                if let Some(form) = &mut self.form {
                    form.at = at;
                    form.entered();
                }
                return self.ask(env);
            }
            Message::Suggested(number, found) if number == self.asked => {
                if let Some(form) = &mut self.form {
                    form.suggested(found);
                }
            }
            Message::Suggested(..) => {}
            Message::Take(n) => {
                if let Some(form) = &mut self.form {
                    form.choose(n);
                }
            }
            Message::Clear => {
                self.form = self.form.take().map(|form| Form::new(form.spec));
            }
            Message::Run => return self.submit(env),
            Message::Confirmed => {
                if let Some(invocation) = self.pending.take()
                    && !self.running()
                {
                    return self.start(invocation);
                }
            }
            Message::Stop => {
                if let Some(stop) = &self.stop {
                    let _ = stop.send(true);
                }
            }
            Message::Printed(number, lines) if number == self.run => {
                self.log.extend(lines);
                if self.position.follows {
                    return Do::Run(to_end(OUTPUT)).into();
                }
            }
            Message::Ended(number, outcome) if number == self.run => {
                self.stop = None;
                self.outcome = Some(outcome);
            }
            Message::Printed(..) | Message::Ended(..) => {}
            Message::Scrolled(position) => self.position.moved(position),
            Message::Copy(text) => {
                return Effect::toast(Tone::Success, strings::copied())
                    .and(Do::Run(iced::clipboard::write(text)));
            }
        }
        Effect::none()
    }

    fn key(&mut self, key: &Key, _: &Env) -> Effect<Message> {
        match key.as_ref() {
            Key::Character("/") => Do::Run(iced::widget::operation::focus(Id::new(FIND))).into(),
            _ => Effect::none(),
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let output = if self.running() {
            words::output_running()
        } else {
            words::output()
        };
        Header {
            subtitle: words::subtitle().into(),
            tabs: Some(tabs(
                ui,
                [
                    (Tab::Form, words::arguments(), None),
                    (Tab::Output, output, None),
                ],
                self.tab,
                Message::Tab,
            )),
            fill: true,
            ..Header::new(strings::nav_commands())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let main: Element<'a, Message> = match (self.tab, &self.form) {
            (Tab::Output, _) => self.output(env),
            (Tab::Form, Some(form)) => self.form_view(env, form),
            (Tab::Form, None) => feedback::notice(
                ui,
                crate::gui::widgets::icon(Icon::Terminal, 40.0, ui.c.text_quiet).into(),
                words::choose().into(),
                words::choose_text().into(),
                Vec::new(),
            ),
        };
        row![self.list(env), container(main).width(Fill).height(Fill)]
            .spacing(16)
            .height(Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_not_shown_or_put_into_arguments() {
        let mut checked = 0;
        for spec in specs() {
            let Some(at) = spec.fields.iter().position(|f| f.secret) else {
                continue;
            };
            let mut form = Form::new(spec);
            if let Value::Text(input) | Value::Optional(_, input) = &mut form.values[at] {
                *input = "hunter2".to_string().into();
            }
            if let Value::Optional(on, _) = &mut form.values[at] {
                *on = true;
            }
            assert!(!form.preview().contains("hunter2"), "{}", form.spec.title());
            // What would put it there is refused by the page
            if let Ok(invocation) = form.build()
                && !form.exposes()
            {
                let args = format!("{:?}", invocation.args);
                assert!(!args.contains("hunter2"), "{}", form.spec.title());
            }
            checked += 1;
        }
        assert!(checked > 0);
        let message = Message::Text(0, Typed("hunter2".into()));
        assert!(!format!("{message:?}").contains("hunter2"));
    }
}
