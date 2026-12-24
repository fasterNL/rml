---
name: tui-feature
description: Use when adding, changing or removing a command, argument or feature of rml, to bring it into `rml tui`.
---

# Bringing a feature into the TUI

Forms on the Commands screen are generated from the clap definitions, so a new command appears there by itself. That is the minimum, not the goal: check each step.

1. **Form** (`src/tui/form.rs`). Give every argument a clear `help`: the form shows it. Then check whether the command needs an entry in:
   - Suggestions: give the clap argument an `ArgValueCompleter` (`src/cli/completion.rs`), with a help text for each value. The shell and the form both use it. Only what depends on another field or the network goes into `tasks/suggest.rs`.
   - `prefill`: arguments to fill from what is selected (instance, version, directory, world, skin...).
   - `UNSET` and `edit_settings` (`tasks/library.rs`): a new argument of `instance edit`, so that its form shows the stored value and can remove it.
   - `needs_terminal`: commands that ask questions, open a login or start the game. They run in the terminal inside the interface (`app/terminal.rs`, `pty.rs`). Others run in the background without input.
   - `confirm`: commands that delete or overwrite. They must ask before running.
   - `SECRETS` and `delivery`: tokens, passwords and keys. They must not be shown, and should not be passed as arguments if the command can read them another way.
2. **Screen.** Something used often, or belonging to what a screen lists, gets a key there or an entry in its `m` menu. Rare actions may open the prefilled form (`open_form`, `Act::Form`). A new kind of thing gets its own tab or list.
   - `app/`: state and keys, no input or output. Work is returned as an `Effect`, its result comes back as a `Reply`.
   - `tasks/`: does the work off the event loop. Call `rmlib`, never the handlers of `src/cli/`: they print and end the process. What only a handler does runs as a child `rml`.
   - `ui/`: draws, never changes state. Keep empty, loading and error states.
   - `ui/keys.rs`: the bottom line and the `?` help. A key that is not there does not exist for the user.
3. **Settings and flags.** A new path in `paths.json` belongs on the Settings screen, in `TuiArgs` (`src/tui/args.rs`) and in the `RML_*_PATH` variables given to child processes.
4. **Features.** Hide what a build lacks with the same `#[cfg(feature = "...")]` as the command.
5. **Text from outside** (Modrinth, files, logs) goes through `text.rs` before it is shown.
6. **Tests** in `src/tui/tests/`: keys, drawing (add new states to `states()` in `draw.rs`) and forms. `every_command_and_argument_can_be_expressed` must pass without an exception for the new command. Signals, child processes and the terminal itself are tested in `tests/tui_pty.rs`.
7. **Docs:** the command's page and `docs/pages/commands/tui.md`.

Check with `make quick T=<part>` for the changed part. Use `T=tui_pty` only for signals, child processes and the terminal itself. If you added a `cfg`, also run `cargo check --no-default-features --features tui` once.
