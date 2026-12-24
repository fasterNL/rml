use std::time::Duration;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui_image::picker::ProtocolType;

use super::super::images::{
    Images, MAX_SIDE, Source, base64, blocks, decode, enlarge, player, protocol,
};
use super::super::probe::parse;

fn png(width: u32, height: u32) -> Vec<u8> {
    let picture = RgbaImage::from_pixel(width, height, Rgba([200, 30, 30, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    let picture = DynamicImage::from(picture);
    picture.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[test]
fn broken_and_huge_pictures_are_refused() {
    let good = png(16, 16);
    assert!(decode(&good).is_some());
    assert!(decode(&good[..good.len() / 2]).is_none());
    assert!(decode(b"").is_none());
    assert!(decode(b"<svg/>").is_none());
    assert!(decode(&png(MAX_SIDE + 1, 1)).is_none());
}

#[test]
fn skins_become_players() {
    let old = decode(&png(64, 32)).unwrap();
    let new = decode(&png(64, 64)).unwrap();
    for (skin, slim) in [(&old, false), (&new, false), (&new, true)] {
        for outer in [false, true] {
            let player = player(skin, slim, outer).unwrap();
            assert!(player.height() > player.width());
        }
    }
    assert!(player(&decode(&png(3, 5)).unwrap(), false, true).is_none());

    // A hat and a jacket over a plain body
    let mut skin = image::RgbaImage::new(64, 64);
    for (x, y, pixel) in skin.enumerate_pixels_mut() {
        let hat = (40..48).contains(&x) && (8..12).contains(&y);
        let jacket = (20..28).contains(&x) && (36..48).contains(&y);
        *pixel = image::Rgba(match (hat || jacket, y < 32) {
            (true, _) => [255, 0, 0, 255],
            (false, true) if x < 32 || y >= 16 => [0, 0, 255, 255],
            _ => [0; 4],
        });
    }
    let red = |outer| {
        let picture = player(&skin.clone().into(), false, outer).unwrap();
        let red = |p: &&image::Rgba<u8>| p.0 == [255, 0, 0, 255];
        picture.to_rgba8().pixels().filter(red).count()
    };
    assert_eq!((red(false), red(true)), (0, 8 * 4 + 8 * 12));
    assert_eq!(base64("aGk=").as_deref(), Some(&b"hi"[..]));
}

#[test]
fn the_terminal_is_told_by_its_environment() {
    let kind = |vars: &[(&str, &str)]| {
        protocol(None, |name| {
            let found = vars.iter().find(|v| v.0 == name);
            found.map(|v| v.1.to_string())
        })
    };
    assert_eq!(kind(&[("TERM", "xterm-kitty")]), ProtocolType::Kitty);
    assert_eq!(kind(&[("TERM", "foot")]), ProtocolType::Sixel);
    assert_eq!(kind(&[("TERM_PROGRAM", "WezTerm")]), ProtocolType::Iterm2);
    assert_eq!(
        kind(&[("TERM", "xterm-256color")]),
        ProtocolType::Halfblocks
    );
    let inside = [("TERM", "xterm-kitty"), ("TMUX", "x")];
    assert_eq!(kind(&inside), ProtocolType::Halfblocks);
    let forced = [("TERM", "xterm"), ("RML_TUI_GRAPHICS", "kitty")];
    assert_eq!(kind(&forced), ProtocolType::Kitty);
    let renamed = [("TERM", "xterm-256color"), ("KITTY_WINDOW_ID", "1")];
    assert_eq!(kind(&renamed), ProtocolType::Kitty);
}

#[test]
fn the_answers_of_the_terminal_come_first() {
    let kitty = b"\x1bP>|kitty(0.40.0)\x1b\\\x1b[6;45;22t\x1b[?62;52;c";
    assert_eq!(parse(&kitty[..kitty.len() - 1]), None);
    let answers = parse(kitty).unwrap();
    assert_eq!(answers.cell, Some((22, 45)));
    let kind = |bytes: &[u8]| {
        // Inherited from the terminal this one was started from
        protocol(parse(bytes).as_ref(), |name| {
            (name == "KITTY_WINDOW_ID").then(|| "1".to_string())
        })
    };
    assert_eq!(kind(kitty), ProtocolType::Kitty);
    assert_eq!(kind(b"\x1b[?6c"), ProtocolType::Halfblocks);
    assert_eq!(kind(b"\x1b[?62;4;22c"), ProtocolType::Sixel);
    let wezterm = b"\x1bP>|WezTerm 2024\x1b\\\x1b[?65;4;6;18;22c";
    assert_eq!(kind(wezterm), ProtocolType::Iterm2);
}

#[test]
fn only_textures_grow_in_squares() {
    let grown = |side| enlarge(decode(&png(side, side)).unwrap(), 100, 200).width();
    assert_eq!(grown(16), 112);
    assert_eq!(grown(96), 96);
}

#[tokio::test]
async fn pictures_appear_when_ready_and_failures_stay_away() {
    let dir = tempfile::tempdir().unwrap();
    let (good, bad) = (dir.path().join("a.png"), dir.path().join("b.png"));
    std::fs::write(&good, png(32, 32)).unwrap();
    std::fs::write(&bad, "not a picture").unwrap();
    let sources = [
        Source::File(good),
        Source::File(bad),
        Source::File(dir.path().join("missing.png")),
        // Offline: not even tried
        Source::Url("http://127.0.0.1:9/x.png".into()),
    ];
    let (sender, mut done) = tokio::sync::mpsc::unbounded_channel();
    let mut images = Images::new(Some(blocks()), true, sender);
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    let area = |i: usize| Rect::new(u16::try_from(i).unwrap() * 10, 0, 8, 4);
    let mut frame = |images: &Images| {
        images.begin();
        let mut drawn = [false; 4];
        let draw = |f: &mut ratatui::Frame| {
            for (i, source) in sources.iter().enumerate() {
                drawn[i] = images.draw(f, area(i), source);
            }
        };
        terminal.draw(draw).unwrap();
        drawn
    };
    assert_eq!(frame(&images), [false; 4]);
    images.request();
    while !images.settled() {
        let wait = tokio::time::timeout(Duration::from_secs(10), done.recv());
        images.accept(wait.await.unwrap().unwrap());
    }
    assert_eq!(frame(&images), [true, false, false, false]);
    assert!(images.failed(&sources[1], area(1)));
    // What failed is not tried on every frame
    images.request();
    assert!(images.settled());

    // No support, no work
    let mut none = Images::none();
    assert_eq!(frame(&none), [false; 4]);
    none.request();
    assert!(none.settled());
}
