//! `discord.json`: what to show in which state. Only what was changed is stored.

use clap::ValueEnum;
use rmlib::extra::discord as api;
use serde_json::{Value, json};

use super::super::{Outcome, config};
use super::template;

pub(super) const FILE: &str = "discord.json";
pub const NONE: &str = "none";
const LINE_LENGTH: usize = 128;
const LABEL_LENGTH: usize = 32;
const LONGEST_IDLE: u32 = 24 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum State {
    /// The interface of rml is open and no game runs
    Launcher,
    /// Something is downloaded for a game
    Install,
    /// The game runs: its menu or a world of your own
    Singleplayer,
    /// You play on a server
    Multiplayer,
}

impl State {
    pub const ALL: [Self; 4] = [
        Self::Launcher,
        Self::Install,
        Self::Singleplayer,
        Self::Multiplayer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Launcher => "launcher",
            Self::Install => "install",
            Self::Singleplayer => "singleplayer",
            Self::Multiplayer => "multiplayer",
        }
    }

    /// What is shown instead when this one is off.
    fn next(self) -> Option<Self> {
        match self {
            Self::Multiplayer => Some(Self::Singleplayer),
            Self::Singleplayer | Self::Install => Some(Self::Launcher),
            Self::Launcher => None,
        }
    }
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Line1,
    Line2,
    Large,
    Small,
    Time,
    Button1,
    Button2,
}

impl Field {
    pub const ALL: [Self; 7] = [
        Self::Line1,
        Self::Line2,
        Self::Large,
        Self::Small,
        Self::Time,
        Self::Button1,
        Self::Button2,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Line1 => "line1",
            Self::Line2 => "line2",
            Self::Large => "large",
            Self::Small => "small",
            Self::Time => "time",
            Self::Button1 => "button1",
            Self::Button2 => "button2",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Key {
    /// Show `hidden server` for the address (true or false, default: false)
    HideAddress,
    /// Show `Hidden world` for the name of the world (true or false, default: false)
    HideWorld,
    /// Show `player` for your nickname (true or false, default: false)
    HideNick,
    /// Minutes without mouse and keyboard until `Away`, 0 for never (default: 10)
    Idle,
}

impl Key {
    pub const ALL: [Self; 4] = [
        Self::HideAddress,
        Self::HideWorld,
        Self::HideNick,
        Self::Idle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::HideAddress => "hide-address",
            Self::HideWorld => "hide-world",
            Self::HideNick => "hide-nick",
            Self::Idle => "idle",
        }
    }

    fn stored(self) -> &'static str {
        match self {
            Self::HideAddress => "hide_address",
            Self::HideWorld => "hide_world",
            Self::HideNick => "hide_nick",
            Self::Idle => "idle",
        }
    }

    pub fn parse(self, text: &str) -> Outcome<Value> {
        if self != Self::Idle {
            return Ok(json!(truth(text)?));
        }
        let minutes: Option<u32> = text.trim().parse().ok();
        let minutes = minutes.filter(|minutes| *minutes <= LONGEST_IDLE);
        minutes.map(|minutes| json!(minutes)).ok_or_else(|| {
            format!("invalid idle {text:?} (expected minutes from 0 to {LONGEST_IDLE})")
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picture {
    Minecraft,
    Launcher,
    Server,
    Player,
    Cover,
    Loader,
    Link(String),
}

pub const PICTURES: [(&str, &str); 7] = [
    ("minecraft", "a grass block, or dirt in a snapshot"),
    ("launcher", "the sign of rml"),
    ("server", "the icon of the server"),
    ("player", "your head"),
    ("cover", "the icon of the modpack on Modrinth"),
    ("loader", "the mod loader"),
    (NONE, "no picture"),
];

impl Picture {
    pub fn name(&self) -> &str {
        match self {
            Self::Minecraft => "minecraft",
            Self::Launcher => "launcher",
            Self::Server => "server",
            Self::Player => "player",
            Self::Cover => "cover",
            Self::Loader => "loader",
            Self::Link(link) => link,
        }
    }

    fn parse(text: &str) -> Outcome<Option<Self>> {
        Ok(Some(match text {
            NONE => return Ok(None),
            "minecraft" => Self::Minecraft,
            "launcher" => Self::Launcher,
            "server" => Self::Server,
            "player" => Self::Player,
            "cover" => Self::Cover,
            "loader" => Self::Loader,
            // Discord takes the name of an uploaded picture too, but those are ours
            link if link.contains(':') && api::Picture::new(link, "").is_valid() => {
                Self::Link(link.to_string())
            }
            _ => {
                return Err(format!(
                    "invalid picture {text:?} (expected {}, or a link of up to 256 characters that starts with https://)",
                    listed(&PICTURES)
                ));
            }
        }))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opens {
    /// The page of the modpack, or that of rml: only as the default.
    ModpackOrRml,
    Modpack,
    Join,
    Rml,
    Profile,
    /// May have places for values.
    Link(String),
}

pub const BUTTONS: [(&str, &str); 5] = [
    ("modpack", "the page of the modpack on Modrinth"),
    ("join", "a page with the address of the server"),
    ("rml", "the page of rml"),
    ("profile", "your profile on Ely.by"),
    (NONE, "no button"),
];

impl Opens {
    pub fn name(&self) -> &str {
        match self {
            Self::ModpackOrRml => "modpack or rml",
            Self::Modpack => "modpack",
            Self::Join => "join",
            Self::Rml => "rml",
            Self::Profile => "profile",
            Self::Link(link) => link,
        }
    }

    pub fn text(&self) -> &'static str {
        match self {
            Self::ModpackOrRml | Self::Modpack => "Get modpack",
            Self::Join => "Join Server",
            Self::Rml => "Get RML",
            Self::Profile => "Ely.by profile",
            Self::Link(_) => "Open link",
        }
    }

    fn parse(text: &str, state: State) -> Outcome<Option<Self>> {
        Ok(Some(match text {
            NONE => return Ok(None),
            "modpack or rml" => Self::ModpackOrRml,
            "modpack" => Self::Modpack,
            "join" => Self::Join,
            "rml" => Self::Rml,
            "profile" => Self::Profile,
            link => {
                template::check(link, state)?;
                let filled = template::fill(link, |_| Some("x".into()));
                let filled = filled.unwrap_or_default();
                if link.chars().count() > 512 || !api::Button::new("Open", filled).is_valid() {
                    return Err(format!(
                        "invalid button {text:?} (expected {}, or a link of up to 512 characters that starts with https://)",
                        listed(&BUTTONS)
                    ));
                }
                Self::Link(link.to_string())
            }
        }))
    }
}

fn listed(names: &[(&str, &str)]) -> String {
    let names: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
    names.join(", ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    /// `None` for the usual text.
    pub text: Option<String>,
    pub opens: Opens,
}

impl Button {
    pub fn text(&self) -> &str {
        self.text.as_deref().unwrap_or(self.opens.text())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub lines: [Option<String>; 2],
    pub large: Option<Picture>,
    pub small: Option<Picture>,
    pub time: bool,
    pub buttons: [Option<Button>; 2],
    /// What was changed.
    pub own: Vec<Field>,
}

impl Look {
    pub fn of(state: State) -> Self {
        let (line1, line2) = match state {
            State::Launcher => ("In the launcher", "Not playing yet :3"),
            State::Install => ("Installing {instance}", "{stage}: {percent}"),
            State::Singleplayer => ("{instance}, {version}", "World \"{world}\""),
            State::Multiplayer => ("{instance}, {version}", "{server} ({players} of {max})"),
        };
        let (large, small) = match state {
            State::Launcher => (Picture::Launcher, None),
            State::Install => (Picture::Cover, Some(Picture::Launcher)),
            State::Singleplayer => (Picture::Cover, Some(Picture::Player)),
            State::Multiplayer => (Picture::Server, Some(Picture::Player)),
        };
        let button = |opens| Some(Button { text: None, opens });
        let (first, second) = match state {
            State::Launcher => (Opens::Rml, None),
            State::Install | State::Singleplayer => (Opens::Rml, Some(Opens::Modpack)),
            State::Multiplayer => (Opens::ModpackOrRml, Some(Opens::Join)),
        };
        Self {
            lines: [Some(line1.into()), Some(line2.into())],
            large: Some(large),
            small,
            time: true,
            buttons: [button(first), second.and_then(button)],
            own: Vec::new(),
        }
    }

    fn set(&mut self, state: State, field: Field, value: &Value) -> Outcome<()> {
        let unreadable = || format!("cannot read {value}");
        let text = || value.as_str().ok_or_else(unreadable);
        match field {
            Field::Line1 | Field::Line2 => {
                let line = line(text()?, state)?;
                self.lines[usize::from(field == Field::Line2)] = line;
            }
            Field::Large => self.large = Picture::parse(text()?)?,
            Field::Small => self.small = Picture::parse(text()?)?,
            Field::Time => self.time = value.as_bool().ok_or_else(unreadable)?,
            Field::Button1 | Field::Button2 => {
                let button = if value.is_object() {
                    let opens = value["opens"].as_str().ok_or_else(unreadable)?;
                    let text = match &value["text"] {
                        Value::Null => None,
                        text => Some(label(text.as_str().ok_or_else(unreadable)?, state)?),
                    };
                    Opens::parse(opens, state)?.map(|opens| Button { text, opens })
                } else {
                    Opens::parse(text()?, state)?.map(|opens| Button { text: None, opens })
                };
                self.buttons[usize::from(field == Field::Button2)] = button;
            }
        }
        self.own.push(field);
        Ok(())
    }

    pub fn line(&self, field: Field) -> &str {
        let line = match field {
            Field::Line2 => &self.lines[1],
            _ => &self.lines[0],
        };
        line.as_deref().unwrap_or(NONE)
    }

    pub fn picture(&self, field: Field) -> &str {
        let picture = match field {
            Field::Small => &self.small,
            _ => &self.large,
        };
        picture.as_ref().map_or(NONE, Picture::name)
    }

    pub fn button(&self, field: Field) -> Option<&Button> {
        self.buttons[usize::from(field == Field::Button2)].as_ref()
    }

    pub fn asks_for(&self, name: &str) -> bool {
        let buttons = self.buttons.iter().flatten().flat_map(|button| {
            let link = match &button.opens {
                Opens::Link(link) => Some(link),
                _ => None,
            };
            button.text.iter().chain(link)
        });
        let mut texts = self.lines.iter().flatten().chain(buttons);
        texts.any(|text| template::names(text).any(|found| found == name))
    }

    pub fn has_picture(&self, picture: &Picture) -> bool {
        [&self.large, &self.small].contains(&&Some(picture.clone()))
    }

    pub fn opens(&self, one: &Opens) -> bool {
        self.buttons.iter().flatten().any(|b| b.opens == *one)
    }
}

/// In the units Discord counts in.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn line(text: &str, state: State) -> Outcome<Option<String>> {
    if text == NONE {
        return Ok(None);
    }
    check_text(text, LINE_LENGTH, "a line")?;
    template::check(text, state)?;
    Ok(Some(text.to_string()))
}

fn label(text: &str, state: State) -> Outcome<String> {
    template::check(text, state)?;
    // With values it is cut to fit
    let values = template::names(text).next().is_some();
    let most = if values { LINE_LENGTH } else { LABEL_LENGTH };
    check_text(text, most, "the text of a button")?;
    Ok(text.to_string())
}

fn check_text(text: &str, most: usize, what: &str) -> Outcome<()> {
    if text.trim().is_empty() {
        return Err(format!("{what} cannot be empty, `{NONE}` takes it away"));
    }
    if text.chars().any(char::is_control) {
        return Err(format!(
            "{what} cannot have line breaks or control characters"
        ));
    }
    if length(text) > most {
        return Err(format!(
            "{what} has at most {most} characters, not {}",
            length(text)
        ));
    }
    Ok(())
}

fn truth(text: &str) -> Outcome<bool> {
    match text.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("invalid value {text:?} (expected true or false)")),
    }
}

/// Already checked.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Without a state, all of them.
    Switch(Option<State>, bool),
    /// `None` puts the default back.
    Field(State, Field, Option<Value>),
    Key(Key, Option<Value>),
}

impl Change {
    pub(super) fn is_undone_by(&self, later: &Self) -> bool {
        match (self, later) {
            (Self::Field(state, field, _), Self::Field(other, same, _)) => {
                state == other && field == same
            }
            (Self::Key(key, _), Self::Key(same, _)) => key == same,
            // What a switch does depends on those before it
            _ => false,
        }
    }

    /// `words` is the value as typed; a button may have its text before what it opens.
    pub fn field(state: State, field: Field, words: &[&str]) -> Outcome<Self> {
        let value = match (field, words) {
            (Field::Time, [one]) => {
                json!(truth(one).map_err(|e| format!("{state} time: {e}"))?)
            }
            (_, [one]) => json!(one),
            (Field::Button1 | Field::Button2, [_, NONE]) => json!(NONE),
            (Field::Button1 | Field::Button2, [text, opens]) => {
                json!({"text": text, "opens": opens})
            }
            _ => return Err(format!("invalid value for {}", field.name())),
        };
        let checked = Look::of(state).set(state, field, &value);
        checked.map_err(|e| format!("{state} {}: {e}", field.name()))?;
        Ok(Self::Field(state, field, Some(value)))
    }

    pub fn key(key: Key, text: &str) -> Outcome<Self> {
        Ok(Self::Key(key, Some(key.parse(text)?)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    /// Switched off one by one. Kept while everything is off.
    off: Vec<State>,
    pub hide_address: bool,
    pub hide_world: bool,
    pub hide_nick: bool,
    /// Minutes, 0 for never.
    pub idle: u32,
    looks: [Look; 4],
    /// What the file has that cannot be used.
    pub problems: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::of(&json!({}))
    }
}

impl Settings {
    pub fn read() -> Self {
        Self::of(&stored())
    }

    /// What cannot be used, as after an edit by hand, is as by default; only a `hide-`
    /// key then hides.
    pub fn of(stored: &Value) -> Self {
        let mut problems = Vec::new();
        let mut key = |key: Key, default: Value, broken: Value| {
            let value = &stored[key.stored()];
            let text = match value {
                Value::Null => return default,
                value => value.to_string(),
            };
            key.parse(&text).unwrap_or_else(|e| {
                problems.push(format!("{}: {e}; {broken} is used", key.name()));
                broken
            })
        };
        let mut hides = |one| key(one, json!(false), json!(true)) == json!(true);
        let hide_address = hides(Key::HideAddress);
        let hide_world = hides(Key::HideWorld);
        let hide_nick = hides(Key::HideNick);
        let idle = key(Key::Idle, json!(10), json!(10));
        let idle = idle.as_u64().unwrap_or_default() as u32;
        let looks = State::ALL.map(|state| {
            let mut look = Look::of(state);
            for field in Field::ALL {
                let value = &stored["states"][state.name()][field.name()];
                if !value.is_null()
                    && let Err(e) = look.set(state, field, value)
                {
                    problems.push(format!(
                        "{state} {}: {e}; the default is used",
                        field.name()
                    ));
                }
            }
            look
        });
        Self {
            enabled: stored["enabled"].as_bool().unwrap_or(false),
            off: switched_off(stored),
            hide_address,
            hide_world,
            hide_nick,
            idle,
            looks,
            problems,
        }
    }

    pub fn look(&self, state: State) -> &Look {
        &self.looks[state as usize]
    }

    pub fn is_on(&self, state: State) -> bool {
        self.enabled && !self.is_off(state)
    }

    /// By itself, whether or not the activity is on.
    pub fn is_off(&self, state: State) -> bool {
        self.off.contains(&state)
    }

    /// What is shown for this state: itself, or the next one that is on.
    pub fn shown_as(&self, state: State) -> Option<State> {
        let mut next = Some(state);
        while let Some(state) = next.filter(|state| self.is_off(*state)) {
            next = state.next();
        }
        next
    }

    pub fn key(&self, key: Key) -> Value {
        match key {
            Key::HideAddress => json!(self.hide_address),
            Key::HideWorld => json!(self.hide_world),
            Key::HideNick => json!(self.hide_nick),
            Key::Idle => json!(self.idle),
        }
    }

    /// Of the states that are on.
    pub fn any(&self, wanted: impl Fn(&Look) -> bool) -> bool {
        let mut shown = State::ALL.into_iter().filter(|state| self.is_on(*state));
        shown.any(|state| wanted(self.look(state)))
    }
}

pub(super) fn stored() -> Value {
    config::read(FILE)
}

fn switched_off(stored: &Value) -> Vec<State> {
    let off = stored["off"].as_array().map_or(&[][..], Vec::as_slice);
    let is_off = |state: &State| off.iter().any(|one| one == state.name());
    State::ALL.into_iter().filter(is_off).collect()
}

pub fn change(changes: &[Change]) -> Outcome<()> {
    config::update(FILE, |stored| {
        for change in changes {
            make(stored, change);
        }
    })?;
    super::launcher::settings_changed();
    Ok(())
}

fn object<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    if !value[key].is_object() {
        value[key] = json!({});
    }
    &mut value[key]
}

pub(super) fn make(stored: &mut Value, change: &Change) {
    match change {
        Change::Switch(state, on) => switch(stored, *state, *on),
        Change::Key(key, value) => put(stored, key.stored(), value),
        Change::Field(state, field, value) => {
            let look = object(object(stored, "states"), state.name());
            put(look, field.name(), value);
        }
    }
}

fn put(object: &mut Value, key: &str, value: &Option<Value>) {
    match value {
        Some(value) => object[key] = value.clone(),
        None => {
            if let Some(object) = object.as_object_mut() {
                object.remove(key);
            }
        }
    }
}

/// Everything comes back as it was; switched on once more, every state is on. One state
/// brings the activity with it, and the last one takes it along.
fn switch(stored: &mut Value, state: Option<State>, on: bool) {
    let was_on = stored["enabled"].as_bool().unwrap_or(false);
    let mut off = switched_off(stored);
    let mut enabled = on;
    match state {
        None if on && (was_on || off.len() == State::ALL.len()) => off.clear(),
        None => {}
        Some(state) if on => {
            if !was_on {
                off = State::ALL.to_vec();
            }
            off.retain(|other| *other != state);
        }
        Some(state) => {
            if !off.contains(&state) {
                off.push(state);
            }
            enabled = was_on;
        }
    }
    if off.len() == State::ALL.len() {
        enabled = false;
        off.retain(|other| Some(*other) != state);
    }
    stored["enabled"] = json!(enabled);
    let names: Vec<&str> = off.iter().map(|state| state.name()).collect();
    stored["off"] = json!(names);
}
