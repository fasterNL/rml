//! The icons of the interface, on a grid of 24 by 24 with square ends.

use std::sync::OnceLock;

use iced::widget::svg::Handle;

macro_rules! icons {
    ($($name:ident: $path:literal,)+) => {
        // Pages to come use the rest
        #[allow(dead_code)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($name),+ }

        const PATHS: &[&str] = &[$($path),+];
    };
}

icons! {
    Home: "M4 11 12 4l8 7v9h-5v-6H9v6H4z",
    Library: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    Compass: "M12 3l9 9-9 9-9-9zM12 8l2.500 4-2.500 4-2.500-4z",
    Layers: "M12 3l9 5-9 5-9-5zM4 12.500 12 17l8-4.500M4 16.500 12 21l8-4.500",
    Server: "M4 4h16v7H4zM4 13h16v7H4zM7 7.500h1M7 16.500h1M12 7.500h5M12 16.500h5",
    // The accounts of Microsoft and of Ely.by, whose name is that of a spruce
    Microsoft: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    Spruce: "M12 3l5 6h-2.500l4.500 7H5l4.500-7H7zM12 16v5",
    User: "M8 4h8v7H8zM4 20v-3l2.500-2.500h11L20 17v3z",
    Shirt: "M8 4h8l5 4-2 4-2-1v9H7v-9l-2 1-2-4zM9.500 4.500 12 7l2.500-2.500",
    Log: "M5 3h10l4 4v14H5zM14 3.500V8h4.500M8.500 12h7M8.500 16h5",
    Terminal: "M3 5h18v14H3zM7 9l3 3-3 3M12.500 15H17",
    Broom: "M20 4l-7 7M10 9l5 5-3 2-4-4zM8 12l-5 6 3 3 6-5M6.500 17.500l-1 1",
    Palette: "M4 4h6v16H4zM10 9l5-4.500 4.500 4.500L10 18.500M14 15h6v5h-9.500M7 16.500h.1",
    Sliders: "M4 6h9M17 6h3M4 12h2M10 12h10M4 18h11M19 18h1M13 4h4v4h-4zM6 10h4v4H6zM15 16h4v4h-4z",
    Play: "M7 4v16l13-8z",
    Stop: "M6 6h12v12H6z",
    Pause: "M8 5v14M16 5v14",
    Refresh: "M20 5v5h-5M19.500 10A8 8 0 1 0 20 14",
    Undo: "M8 5 4 9l4 4M4.500 9H15v0a5 5 0 0 1 0 10H8",
    Plus: "M12 5v14M5 12h14",
    Minus: "M5 12h14",
    Close: "M6 6l12 12M18 6 6 18",
    Check: "M5 12.500 10 17.500 19.500 7",
    Edit: "M4 20v-4L16 4l4 4L8 20zM13.500 6.500l4 4",
    Trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
    Copy: "M9 9h11v11H9zM15 9V4H4v11h5",
    Save: "M4 4h13l3 3v13H4zM8 4v5h7V4M8 20v-6h8v6",
    Download: "M12 4v11M7 10.500l5 5 5-5M4 20h16",
    Upload: "M12 16V5M7 9.500l5-5 5 5M4 20h16",
    Import: "M14 4h6v16h-6M4 12h11M11 8l4 4-4 4",
    Export: "M10 4H4v16h6M9 12h11M16 8l4 4-4 4",
    Send: "M4 4l17 8-17 8 3-8zM7 12h6",
    Link: "M10 8H4v8h6M14 8h6v8h-6M8.500 12h7",
    External: "M13 4h7v7M19.500 4.500 11 13M18 14v6H4V6h6",
    Search: "M7.500 4h5l3.500 3.500v5L12.500 16h-5L4 12.500v-5zM15 15l5.500 5.500",
    Filter: "M4 5h16l-6 7v7l-4-2v-5z",
    Sort: "M8 5v14M4.500 15.500 8 19l3.500-3.500M16 19V5M12.500 8.500 16 5l3.500 3.500",
    Grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
    List: "M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10",
    More: "M5 11.500h1v1H5zM11.500 11.500h1v1h-1zM18 11.500h1v1h-1z",
    Menu: "M4 6h16M4 12h16M4 18h16",
    Drag: "M9 5h.1M15 5h.1M9 12h.1M15 12h.1M9 19h.1M15 19h.1",
    ChevronRight: "M9 5l7 7-7 7",
    ChevronLeft: "M15 5l-7 7 7 7",
    ChevronDown: "M5 9l7 7 7-7",
    ChevronUp: "M5 15l7-7 7 7",
    ArrowLeft: "M20 12H5M11 6l-6 6 6 6",
    ArrowRight: "M4 12h15M13 6l6 6-6 6",
    ArrowUp: "M12 20V5M6 11l6-6 6 6",
    ArrowDown: "M12 4v15M6 13l6 6 6-6",
    Mod: "M4 8h5V5h4v3h4v4h3v4h-3v4H4z",
    Pack: "M4 8l8-4 8 4v8l-8 4-8-4zM4.500 8.500 12 12l7.500-3.500M12 12v7.500",
    Texture: "M4 4h16v16H4zM4 12h16M12 4v16M15 7.500h2M7 15.500h2",
    Shader: "M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12 2.500v1M12 20.500v1M2.500 12h1M20.500 12h1M5.300 5.300l.7.700M18 18l.7.700M18.700 5.300l-.7.700M6 18l-.7.700",
    World: "M12 3l8 4.500v9L12 21l-8-4.500v-9zM4.500 12.500 9 15v5M19.500 10 14 13v7",
    Image: "M4 5h16v14H4zM5 17l5-5 3.500 3.500L16 13l4 4M15 9h.1",
    Camera: "M3 7h5l2-3h4l2 3h5v13H3zM12 10a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z",
    Snapshot: "M4 5v5h5M4.500 10A8 8 0 1 1 4 14M12 8v5l3.500 2",
    Folder: "M3 5h7l2 3h9v11H3z",
    FolderOpen: "M3 19V5h7l2 3h7v3M3 19l4-8h15l-4 8z",
    File: "M5 3h9l5 5v13H5zM13.500 3.500V8.500H18.500",
    Archive: "M3 4h18v5H3zM5 9v11h14V9M10 13h4",
    Datapack: "M5 4h14v16H5zM9 4v16M12.500 8.500h3M12.500 12.500h3",
    Plugin: "M9 3v5M15 3v5M6 8h12v5l-3 3H9l-3-3zM12 16v5",
    Java: "M5 9h12v7l-2 3H7l-2-3zM17 10h3v5h-3M9 3v3M13 3v3",
    Loader: "M4 7h16v10H4zM8 7v10M12 7v10M16 7v10",
    Tag: "M4 4h8l8 8-8 8-8-8zM8.500 8.500h.1",
    Deps: "M4 4h5v5H4zM15 15h5v5h-5zM15 4h5v5h-5zM6.500 9.500v8H15M9.500 6.500H15",
    Info: "M4 4h16v16H4zM12 11v5M12 8h.1",
    Warning: "M12 3.500 21.500 20h-19zM12 10v4.500M12 17h.1",
    Error: "M8 3h8l5 5v8l-5 5H8l-5-5V8zM9 9l6 6M15 9l-6 6",
    Success: "M4 4h16v16H4zM8 12l3 3 5.500-6",
    Help: "M4 4h16v16H4zM9.500 10V8h5v3.500H12V13.500M12 16.500h.1",
    Clock: "M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 7.500V12l3.500 2",
    Calendar: "M4 6h16v14H4zM4 10.500h16M8 3.500V8M16 3.500V8",
    Bell: "M6 17V9l3-4h6l3 4v8zM4 17h16M10 20.500h4",
    Star: "M12 3l2.700 6 6.300.700-4.700 4.300 1.300 6.500L12 17l-5.600 3.500 1.300-6.500L3 9.700 9.300 9z",
    Heart: "M4 6h5l3 3 3-3h5v6l-8 8-8-8z",
    Pin: "M8 3h8M9 3v7l-3 4h12l-3-4V3M12 14v7",
    Lock: "M5 11h14v9H5zM8 11V4h8v7M12 15v1.500",
    Unlock: "M5 11h14v9H5zM8 11V4h8v3M12 15v1.500",
    Key: "M4 11h7v7H4zM11 13l8-8M15.500 8.500l3 3M7.500 14.500h.1",
    Shield: "M12 3l8 3v6l-3 5.500-5 3.500-5-3.500L4 12V6z",
    Eye: "M2.500 12 7 6.500h10l4.500 5.500-4.500 5.500H7zM10 10h4v4h-4z",
    EyeOff: "M2.500 12 7 6.500h10l4.500 5.500-4.500 5.500H7zM4 20 20 4",
    Crash: "M8 9h8v7l-2 3h-4l-2-3zM9.500 9V6h5v3M8 11H4M8 15H4.500M16 11h4M16 15h3.500M9 6 7 3.500M15 6l2-2.500",
    Wrench: "M14 4h3l-1.500 3.500 1.500 1.500L20.500 7.500V11L17 13.500l-3-.5-7 7-3-3 7-7-.5-3z",
    Offline: "M4 20 20 4M3 10l3-2M21 10l-5-3M7 14l2.500-1.500M17 14l-1.500-1M12 18.500h.1",
    Wifi: "M3 9.500 12 4l9 5.500M6.500 14 12 10.500l5.500 3.500M12 18h.1",
    Users: "M6 5h6v6H6zM2.500 19v-2.500l2-2h9l2 2V19zM15.500 5H18v6h-2.500M18 14.500h1.500l2 2V19H19",
    Crown: "M4 7l4 4 4-6 4 6 4-4v11H4z",
    Ban: "M8 3h8l5 5v8l-5 5H8l-5-5V8zM6 6l12 12",
    Login: "M11 4h9v16h-9M3 12h11M10 8l4 4-4 4",
    Logout: "M13 4H4v16h9M9 12h11M16 8l4 4-4 4",
    Cpu: "M7 7h10v10H7zM10 3.500V7M14 3.500V7M10 17v3.500M14 17v3.500M3.500 10H7M3.500 14H7M17 10h3.500M17 14h3.500",
    Memory: "M3 7h18v9H3zM7 7v9M12 7v9M17 7v9M5 19.500h.1M9.500 19.500h.1M14 19.500h.1M18.500 19.500h.1",
    Disk: "M4 4h16v16H4zM8 15.500h8M12 7.500h.1",
    Globe: "M8 3h8l5 5v8l-5 5H8l-5-5V8zM3 12h18M12 3l-3.500 5v8l3.500 5 3.500-5V8z",
    Gamepad: "M6 7h12l3 11h-4l-2-3H9l-2 3H3zM8 9.500v3M6.500 11h3M15 11h.1M17 11h.1",
    Chat: "M4 4h16v12h-8l-4 4v-4H4z",
    Book: "M4 4h7l1 1.500L13 4h7v15h-7l-1 1.500-1-1.500H4zM12 6v13",
    Sun: "M8 8h8v8H8zM12 2.500V4M12 20v1.500M2.500 12H4M20 12h1.500M5 5l.8.800M18.200 18.200l.8.800M19 5l-.8.800M5.800 18.200 5 19",
    Moon: "M10 4H7L4 8v8l4 4h8l4-3v-3h-6l-4-4z",
    Monitor: "M3 4h18v13H3zM8 20.500h8M12 17v3",
    Keyboard: "M3 6h18v12H3zM6.500 10h.1M10 10h.1M13.500 10h.1M17 10h.1M8 14h8",
    LayoutLeft: "M3 4h18v16H3zM9 4v16",
    LayoutTop: "M3 4h18v16H3zM3 9h18",
    LayoutIcons: "M3 4h18v16H3zM7.500 4v16M5 8h.5M5 12h.5",
    Type: "M5 7V4h14v3M12 4v16M9 20h6",
    Magic: "M4 20 14 10M17 3v4M15 5h4M20 11v3M18.500 12.500h3M8 4v3M6.500 5.500h3",
    Flask: "M9 3h6M10 3v6L4.500 20h15L14 9V3M7.500 14.500h9",
    Tasks: "M4 5h3v3H4zM4 16h3v3H4zM11 6.500h9M11 17.500h9M4 12h16",
    WindowMin: "M6 12h12",
    WindowMax: "M6 6h12v12H6z",
    WindowClose: "M6.500 6.500l11 11M17.500 6.500l-11 11",
}

impl Icon {
    /// The picture. It is drawn in black: the widget gives it its colour.
    pub fn handle(self) -> Handle {
        static HANDLES: OnceLock<Vec<OnceLock<Handle>>> = OnceLock::new();
        let handles = HANDLES.get_or_init(|| vec![OnceLock::new(); PATHS.len()]);
        let index = self as usize;
        let draw = || {
            let fill = match self {
                Self::Play | Self::Stop | Self::More => "#000",
                _ => "none",
            };
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{}" fill="{fill}" stroke="#000" stroke-width="1.75" stroke-linecap="square" stroke-linejoin="miter"/></svg>"##,
                PATHS[index]
            );
            Handle::from_memory(svg.into_bytes())
        };
        handles[index].get_or_init(draw).clone()
    }
}

/// The mark of the launcher, in its own colours.
pub fn logo() -> Handle {
    static LOGO: OnceLock<Handle> = OnceLock::new();
    LOGO.get_or_init(|| Handle::from_memory(include_bytes!("../../assets/gui/logo.svg").as_slice()))
        .clone()
}

/// The letters RML in the pixel face, 17 by 7 pixels.
pub fn wordmark() -> Handle {
    static MARK: OnceLock<Handle> = OnceLock::new();
    MARK.get_or_init(|| {
        Handle::from_memory(include_bytes!("../../assets/gui/wordmark.svg").as_slice())
    })
    .clone()
}
