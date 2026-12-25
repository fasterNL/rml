# The graphical interface

`rml gui`: iced 0.14, feature `gui`, builds without `tui`. The mockups are in `rml-gui-templates`: `<page>.html`, `css/rml.css`.

## Structure

| File | What it is |
| --- | --- |
| `app.rs` | The state of the window and all that happens in it; does what pages ask for |
| `shell.rs` | The window around a page: bar, navigation, header, tray, dialogs, toasts |
| `route.rs` | `Section` (navigation) and `Route` (what is shown) |
| `pages/` | One file per page. `mod.rs`: `Page`, `Header`, `Env` and the list `pages!` |
| `effect.rs` | `Do`: everything a page can ask the application for |
| `tasks.rs`, `games.rs` | The queue of changes; games that were started |
| `widgets/` | Components: functions of `Ui`. They know no page |
| `theme/` | `Ui` (colours `ui.c`, sizes `ui.size`, fonts, text helpers), theme files, derivation |
| `prefs.rs`, `images.rs`, `icons.rs`, `strings.rs` | `gui.json`; pictures; icons; all words |
| `../shared/` | What the terminal interface uses too: library, child `rml`, versions, pictures, cleaning |

## Add a page

1. Copy the order of `pages/library.rs`: state, `Message`, loading, `impl Page`, drawing.
2. Enter it in `pages/mod.rs`: `mod name;` and a line in `pages!` above `Soon`, with its routes. A new kind of route goes into `route.rs`, with its section, and gets a title in `soon.rs` only while it has no page.
3. Words go into `strings.rs`, under a heading of the page.
4. Add its states to `tests/shots.rs` (ready, loading, empty, error), run `make gui-shots` and look at the pictures next to the mockup, dark and light, 1280x800 and 960x640. Behaviour goes into `tests/flow.rs`.

## Rules

- `view`, `header` and `dialog` only draw. `update` only changes the state of the page and returns an `Effect`. Neither reads files or waits: use `Do::Run(Task::future(…))` with `spawn_blocking`.
- `open` is called each time the user comes to the page. Keep the old data until the new is there. Number the requests, as `Library::asked`, so a late answer does not win.
- Pages do not use each other. Go elsewhere with `Do::Go(route)`; the route carries all the other page needs.
- Whatever changes files is a `Job` in the queue (`Do::Start`). `Job::files` for short work, `Job::online` for downloads: it reports through `Progress`, runs inside `progress.bytes.track(…)` and may be dropped at any `await`. Call `progress.whole(true)` around what must not be. The text of `Ok` becomes a toast, an empty one does not.
- After a job, `Page::changed` is called on the page shown; add to `Changed` what it can change.
- Ask with `Do::Confirm`; set `word` for what cannot be undone.
- Messages carry the thing they are about (`Arc<Row>`), never an index: the list may be new by then.
- Text from files, logs and the network goes through `shared::text::sanitize` (names) or `clean` (errors) before it is shown. Output of programs goes through `Masker`.
- No colour, size of text or space of your own if `Ui` has one. No words outside of `strings.rs`, English, no emoji.
- Text that can be long is a `clamp`, a list of tiles is `tiles`, a menu is a `popup` with a `menu`.
- Tests use `Bench`, which has a directory of its own; nothing of the user is read, and no window is opened.
