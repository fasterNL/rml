//! The card of a state. What is hidden is left out here, so nothing later can show it.

use std::time::SystemTime;

use rmlib::core::run::ServerAddress;
use rmlib::extra::discord as api;
use rmlib::extra::instances::Loader;

use super::settings::{Button, Look, Opens, Picture, Settings, State};
use super::{links, names, template};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    Loading,
    Menu,
    Playing,
    TabbedOut,
    Away,
}

impl Action {
    fn text(self) -> &'static str {
        match self {
            Self::Loading => "Loading",
            Self::Menu => "In the menu",
            Self::Playing => "Playing",
            Self::TabbedOut => "Tabbed out",
            Self::Away => "Away",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub slug: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Empty for a version without an instance.
    pub instance: String,
    pub version: String,
    pub snapshot: bool,
    pub loader: Option<Loader>,
    pub account: String,
    pub mods: Option<usize>,
    pub stage: String,
    pub percent: Option<u8>,
    pub world: Option<String>,
    pub server: Option<ServerAddress>,
    pub server_name: Option<String>,
    /// Online, and at most.
    pub players: Option<(u32, u32)>,
    pub action: Action,
    pub pack: Option<Pack>,
    /// The number on Ely.by.
    pub profile: Option<u64>,
    pub since: Option<SystemTime>,
}

impl Facts {
    pub fn example() -> Self {
        Self {
            instance: "Fabulously Optimized".into(),
            version: "26.2".into(),
            snapshot: false,
            loader: Some(Loader::Fabric),
            account: "Steve".into(),
            mods: Some(87),
            stage: "Assets".into(),
            percent: Some(64),
            world: Some("Valley".into()),
            server: "play.example.org".parse().ok(),
            server_name: Some("Example".into()),
            players: Some((3, 20)),
            action: Action::Playing,
            pack: Some(Pack {
                slug: "fabulously-optimized".into(),
                icon: Some("https://cdn.modrinth.com/icon.png".into()),
            }),
            profile: Some(1),
            since: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    image: String,
    text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub lines: [Option<String>; 2],
    pub large: Option<Shown>,
    pub small: Option<Shown>,
    pub time: bool,
    since: Option<SystemTime>,
    pub buttons: Vec<(String, String)>,
}

impl Card {
    pub fn activity(self) -> api::Activity {
        let [line1, line2] = self.lines.map(Option::unwrap_or_default);
        let mut activity = api::Activity::new(line1, line2);
        activity.since = self.since;
        let picture = |shown: Shown| api::Picture::new(shown.image, shown.text);
        activity.large = self.large.map(picture);
        activity.small = self.small.map(picture);
        let buttons = self.buttons.into_iter();
        activity.buttons = buttons
            .map(|(text, url)| api::Button::new(text, url))
            .collect();
        activity
    }
}

const HIDDEN_WORLD: &str = "Hidden world";

/// The card of this state, or of the one that takes its place. That one knows only the
/// name of a server, as the name of the world.
pub fn card(settings: &Settings, state: State, facts: &Facts) -> Option<Card> {
    let shown = settings.shown_as(state).filter(|_| settings.enabled)?;
    if shown == state {
        return Some(card_of(settings, state, facts));
    }
    let world = server_name(settings, facts);
    let facts = Facts {
        server: None,
        server_name: None,
        players: None,
        world,
        ..facts.clone()
    };
    let facts = match shown {
        State::Launcher => Facts {
            account: facts.account,
            profile: facts.profile,
            action: facts.action,
            since: facts.since,
            ..Facts::default()
        },
        _ => facts,
    };
    Some(card_of(settings, shown, &facts))
}

/// Never the address, if that is hidden.
fn server_name(settings: &Settings, facts: &Facts) -> Option<String> {
    let name = facts.server_name.as_deref().unwrap_or(names::USUAL);
    let server = facts.server.as_ref()?;
    Some(if settings.hide_address {
        names::without_address(name, server).into()
    } else {
        name.into()
    })
}

/// Also of a state that is off.
pub fn card_of(settings: &Settings, state: State, facts: &Facts) -> Card {
    let look = settings.look(state);
    let values = Values {
        settings,
        state,
        facts,
    };
    let large = |picture: &Picture| {
        let instead = match picture {
            Picture::Cover => Picture::Minecraft,
            _ => Picture::Launcher,
        };
        values.picture(picture).or_else(|| values.picture(&instead))
    };
    let mut card = Card {
        lines: lines(look, &values),
        large: look.large.as_ref().and_then(large),
        small: look.small.as_ref().and_then(|small| values.picture(small)),
        time: look.time,
        since: facts.since.filter(|_| look.time),
        buttons: Vec::new(),
    };
    let buttons = look.buttons.iter().flatten();
    card.buttons = buttons.filter_map(|button| values.button(button)).collect();
    card
}

fn lines(look: &Look, values: &Values) -> [Option<String>; 2] {
    let action = values.facts.action;
    let playing = matches!(values.state, State::Singleplayer | State::Multiplayer);
    let fill = |line: &String| template::fill(line, |name| values.text(name));
    let instead = match action {
        Action::Away if values.state != State::Install => true,
        Action::Loading | Action::Menu => playing,
        _ => false,
    };
    let line1 = look.lines[0].as_ref().and_then(fill);
    let line2 = look.lines[1].as_ref().and_then(|line| {
        if instead {
            return Some(action.text().to_string());
        }
        fill(line).or_else(|| playing.then(|| action.text().to_string()))
    });
    [line1, line2]
}

struct Values<'a> {
    settings: &'a Settings,
    state: State,
    facts: &'a Facts,
}

impl Values<'_> {
    fn text(&self, name: &str) -> Option<String> {
        let Self {
            settings, facts, ..
        } = self;
        let server = facts.server.as_ref();
        Some(match name {
            "instance" if facts.instance.is_empty() => "Minecraft".into(),
            "instance" => facts.instance.clone(),
            "version" => facts.version.clone(),
            "loader" => facts.loader?.to_string(),
            "account" if settings.hide_nick => "player".into(),
            "account" => facts.account.clone(),
            "mods" => facts.mods?.to_string(),
            "stage" => facts.stage.clone(),
            "percent" => format!("{}%", facts.percent?),
            "world" => match facts.world.clone()? {
                _ if settings.hide_world => HIDDEN_WORLD.into(),
                world => world,
            },
            "server" if settings.hide_address => "hidden server".into(),
            "server" => links::shown(server?),
            "server_name" => return server_name(settings, facts),
            "players" => facts.players?.0.to_string(),
            "max" => facts.players?.1.to_string(),
            "action" => facts.action.text().into(),
            _ => return None,
        })
    }

    fn picture(&self, picture: &Picture) -> Option<Shown> {
        let Self {
            settings, facts, ..
        } = self;
        let version = || match facts.version.as_str() {
            "" => "Minecraft".to_string(),
            version => format!("Minecraft {version}"),
        };
        // The names are those of the pictures uploaded to the application
        let (image, text) = match picture {
            Picture::Minecraft if facts.snapshot => ("minecraft-snapshot".into(), version()),
            Picture::Minecraft => ("minecraft".into(), version()),
            Picture::Launcher => ("launcher".into(), "rml".into()),
            Picture::Server if settings.hide_address => return None,
            Picture::Server => {
                let server = facts.server.as_ref()?;
                (links::server_icon(server)?, links::shown(server))
            }
            Picture::Player if settings.hide_nick || facts.account.is_empty() => return None,
            Picture::Player => (links::head(&facts.account), facts.account.clone()),
            Picture::Cover => (facts.pack.as_ref()?.icon.clone()?, facts.instance.clone()),
            Picture::Loader => match facts.loader {
                Some(loader) => (loader.id().into(), loader.to_string()),
                None if self.state == State::Launcher => return self.picture(&Picture::Launcher),
                None => return self.picture(&Picture::Minecraft),
            },
            Picture::Link(link) => (link.clone(), String::new()),
        };
        api::Picture::new(&image, "").is_valid().then(|| Shown {
            name: match picture {
                Picture::Link(_) => "link".into(),
                picture => picture.name().into(),
            },
            image,
            text,
        })
    }

    fn button(&self, button: &Button) -> Option<(String, String)> {
        let Self {
            settings, facts, ..
        } = self;
        let modpack = facts.pack.as_ref().map(|pack| links::modpack(&pack.slug));
        let (text, link) = match &button.opens {
            Opens::ModpackOrRml if modpack.is_none() => (Opens::Rml.text(), links::RML.into()),
            Opens::ModpackOrRml | Opens::Modpack => (button.opens.text(), modpack?),
            Opens::Join if settings.hide_address => return None,
            Opens::Join => {
                let server = facts.server.as_ref()?;
                (button.opens.text(), links::join(server, &facts.version)?)
            }
            Opens::Rml => (button.opens.text(), links::RML.into()),
            Opens::Profile if settings.hide_nick => return None,
            Opens::Profile => (button.opens.text(), links::profile(facts.profile?)),
            Opens::Link(link) => {
                let value = |name: &str| self.text(name).map(|value| links::encode(&value));
                // A link with a hole leads nowhere
                if !template::names(link).all(|name| value(name).is_some_and(|v| !v.is_empty())) {
                    return None;
                }
                (button.opens.text(), template::fill(link, value)?)
            }
        };
        let own = button.text.as_ref();
        let own = own.and_then(|text| template::fill(text, |name| self.text(name)));
        let text = own.unwrap_or_else(|| text.into());
        let valid = api::Button::new(&text, &link).is_valid();
        valid.then_some((text, link))
    }
}
