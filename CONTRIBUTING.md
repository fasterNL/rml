# Contributing to rml / Вклад в rml

---

## EN

Thanks for your interest in the project!

### Structure

`rml` is a CLI application built on top of `rmlib` (launcher logic) and `musutils` (shared helpers). Both are used as local path dependencies during development.

- `src/main.rs` — entry point: parses CLI, dispatches to command handlers, or prints help when no subcommand is given.
- `src/cli/mod.rs` — `clap` `Cli` struct (top-level arguments: subcommand, `--version`).
- `src/cli/handler.rs` — top-level dispatch. `handle_cli()` matches `Commands` and calls the appropriate `commands::<area>::<action>::handle/handler`. No business logic here.
- `src/cli/commands/` — one directory per command group, one file per action:
  - `init.rs`
  - `run/` — `mod.rs`, `version.rs`, `instance.rs` (`rml run <VERSION|INSTANCE>`; `instance.rs` gated behind `instances`)
  - `launch_args.rs`, `instance/` — gated behind `#[cfg(feature = "instances")]` (`launch_args.rs` is shared with `run`)
  - `config.rs` — `rml config path|show|set|unset`
  - `resman/mods/` — `rml resman mods …`, gated behind `resman-mods`
  - `resman/upgrade.rs` — `upgrade` of mods, resource packs and shaders; needs `instances` and `modrinth`
  - `resman/worlds/` — `rml resman worlds …`, gated behind `resman-worlds`
  - `crash.rs`, `clean.rs` — gated behind `#[cfg(feature = "instances")]`
  - `discord/` — `rml discord …`, gated behind `discord`; what it shares with the interfaces is in `src/shared/discord/`
  - `login/` — `ely.rs`, `mod.rs` — gated behind `#[cfg(feature = "ely")]`
  - `versions/` — `fetch_list.rs`, `install.rs`, `mod.rs`
  - `modloaders/` — gated behind `#[cfg(any(feature = "fabric", feature = "quilt", feature = "neoforge", feature = "forge"))]`
    - `fabric/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "fabric")]`
    - `quilt/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "quilt")]`
    - `neoforge/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "neoforge")]`
    - `forge/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "forge")]`
    - `mod.rs`
  - `mod.rs` — the `Commands` enum (clap `Subcommand`) and re-exports of nested `Commands` enums.
- `src/tui/` — `rml tui`, gated behind the `tui` feature:
  - `app/` — state and how keys and results change it, by screen; no input or output
  - `ui/` — drawing; `keys.rs` holds the key hints and the help
  - `tasks/` — calls into `rmlib` on background tasks, and commands run as child processes
  - `form.rs` — forms for all commands, generated from their clap definitions
  - `args.rs` — arguments of `rml tui`
  - `images.rs`, `probe.rs` — pictures, and asking the terminal how it can show them
  - `terminal.rs` — terminal setup and restore, signals, the event loop
  - `pty.rs`, `app/terminal.rs` — the terminal inside the interface for the game, logins and questions (on Windows they get the whole screen)
  - `process.rs` — noticing a closed terminal and ending a running game; tested on a real pseudo-terminal in `tests/tui_pty.rs`
  - `text.rs` — removing escape sequences and secrets from shown text
  - `tests/` — tests of the state, the drawing, the forms and the tasks
- `src/gui/` — `rml gui`, gated behind the `gui` feature; its structure and rules are in `src/gui/AGENTS.md`. Its texts are in `assets/langs/`.
- `src/shared/` — what `rml tui` and `rml gui` both need and draws nothing.
- `docs/` — MkDocs documentation (see `mkdocs.yml`).
- `Makefile` — convenience targets for checks, builds and dist packaging.
- `.github/workflows/ci.yml` — CI: Rust checks (Linux + Windows target) and docs build.
- `.github/workflows/docs.yml` — deploy documentation to GitHub Pages on `push` to `main`.

The CLI is a thin layer on top of `rmlib`. `rml` must not re-implement launcher logic (version resolution, downloads, classpath assembly, JVM spawning). If something is missing, add it to `rmlib` first, then wire it here.

### Rules

1. **All changes must be submitted to the `dev` branch.** Open a Pull Request against `dev`, not `main`.

2. **Keep `handler.rs` thin.** `handler.rs` only parses the top-level command and delegates. All per-command logic lives in `src/cli/commands/<area>/<action>.rs`.

3. **One file per command action.** Do not pile multiple unrelated commands into a single `mod.rs`. If `versions` gets a new action, add `src/cli/commands/versions/<action>.rs`, register it in `versions/mod.rs` (the `VersionsCommands` enum) and in `commands/mod.rs` (`Commands`), and handle it in `handler.rs`. Then bring it into `rml tui`, which can do everything the CLI can: see `.agents/skills/tui-feature/SKILL.md`.

4. **Arguments live next to the handler.** Each action defines its own `#[derive(Args)]` struct in the same file as its `handle`/`handler` function. The parent `mod.rs` only declares `pub mod <action>;` and references `<action>::Args` from the parent enum.

5. **Use `rmlib` for launcher logic.** Installation, downloads, classpath, JVM arguments, auth — call into `rmlib` (`rmlib::core::...`, `rmlib::extra::ely::...`, `rmlib::extra::fabric::...`, `rmlib::extra::quilt::...`, `rmlib::extra::neoforge::...`, `rmlib::extra::forge::...`). Do not duplicate its code in `rml`. If a helper is missing, add it to `rmlib` first.

6. **Use `musutils` for utilities.** Colored status output (`musutils::types::Status`), line drawing (`musutils::types::line`), pagination (`musutils::vec::get_page`), JSON tables (`musutils::vec::print_json_as_table`). Do not re-implement these.

7. **Optional features mirror `rmlib`.** `rml` has its own `[features]` table. Each optional area is a feature that forwards to the matching `rmlib` feature, and the affected CLI code is gated with `#[cfg(feature = "...")]`:

   ```toml
   [features]
   default = ["ely", "fabric", "quilt", "neoforge", "forge"]
   ely = ["rmlib/ely"]
   fabric = ["rmlib/fabric"]
   quilt = ["rmlib/quilt"]
   neoforge = ["rmlib/neoforge"]
   forge = ["rmlib/forge"]
   ```

   What each feature enables:

   | Feature | CLI effect |
   |---|---|
   | `ely` | `rml login ely …` subcommand; `rml ely …` command; `-e, --ely` flag on `rml run` |
   | `fabric` | `rml modloaders fabric …` subcommands; `--fabric` flag on `rml run` |
   | `quilt` | `rml modloaders quilt …` subcommands; `--quilt` flag on `rml run` |
   | `neoforge` | `rml modloaders neoforge …` subcommands; `--neoforge` flag on `rml run` |
   | `forge` | `rml modloaders forge …` subcommands; `--forge` flag on `rml run` |
   | `instances` | `rml instance …`, `rml run <INSTANCE>`, `rml crash`, `rml clean` (on by default; implies `profiles`) |
   | `resman` | `rml resman …` command group |
   | `curseforge` | `rml curseforge …`; modpacks and upgrades from CurseForge (on by default; implies `modrinth`) |
   | `resman-mods` | `rml resman mods …`; `rml resman mods upgrade` also needs `instances` and `modrinth` |
   | `resman-worlds` | `rml resman worlds …` (on by default; implies `resman`) |
   | `discord` | `rml discord …` and the activity of games in the Discord profile (on by default; implies `instances`) |
   | `tui` | `rml tui` (off by default; implies `instances`, `modrinth`, `curseforge` and `resman-mods`) |
   | `gui` | `rml gui` (off by default; implies what its pages need) |

   Without a feature, the corresponding command / flag is **absent** from `rml --help`, and the underlying `rmlib` module is not compiled into the binary. `rml --no-default-features` is a minimal launcher: vanilla only, no `login`, no `modloaders`.

   When adding a new optional area, mirror the pattern: new `extra` module in `rmlib` → new feature in `rmlib` → matching feature in `rml` → `#[cfg(feature = "...")]`-gated commands and args → its place in `rml tui` and `rml gui`.

8. **`rml --version` reflects the actual build.** The version output prints:
   ```
   rml <ver>
   rmlib <ver> (<modules>)
   musutils <ver> (<modules>)
   v<rml>-<rmlib>-<musutils>
   ```
   The module lists come from `rmlib::available_modules()` and `musutils::available_modules()`. Do not hardcode them. Do not change the output format — only the actual module lists change with the build. Building with `--no-default-features` should show only `core` in the `rmlib` list.

9. **Do not add new direct dependencies on `musutils` internals or `rmlib` internals.** Use the public API of each library. If something is missing, propose adding it to the library first.

10. **No unnecessary dependencies.** Prefer `std`. `clap`, `tokio`, `serde_json`, `rpassword`, `ratatui` (with `crossterm`, only for `tui`) are already in use. Add new crates only when genuinely useful.

11. **Keep user-facing behavior stable.** Command names, arguments, defaults and output format must not change without a documented reason. If a breaking CLI change is unavoidable, note it in the PR description and (if present) release notes.

12. **Run checks for what you changed.**

    After an edit, run only:

    ```bash
    make quick T=completion
    ```

    It runs `cargo fmt --check`, Clippy, and the tests matching `T`, with all features (other cargo flags go in `F="..."`). Do not rerun checks that passed if the code has not changed since; on failure, fix and rerun only what failed.

    Run the full local check (Linux) once, at the end of the whole update or before a release:

    ```bash
    make check
    ```

    `make check` runs:

    - `cargo fmt --check`
    - `cargo clippy --all-targets -- -D warnings`
    - `cargo clippy --all-targets --no-default-features -- -D warnings`
    - `cargo clippy --all-targets --all-features -- -D warnings`
    - `cargo test --all-features`
    - `cargo build` (restores the normal binary in `target/debug`)

    All must be green. The full feature matrix is CI's job: `make check-ci` adds the `cargo check` of every feature combination and the tests without default features. The individual targets are also available (`make fmt-check`, `make clippy`, `make clippy-no-default`, `make check-default`, `make check-no-default`, `make check-ely`, `make check-fabric`, `make check-quilt`, `make check-neoforge`, `make check-forge`, `make check-all`).

    Additionally, if you touched anything that may affect the Windows build (conditionals, `cfg` attributes, platform-specific code, new dependencies), run:

    ```bash
    make check-windows
    ```

    This requires `rustup target add x86_64-pc-windows-gnu` and an `x86_64-w64-mingw32-gcc` linker in `PATH` (see rule 13). It is a superset check — it runs `cargo check --all-targets --target x86_64-pc-windows-gnu` and catches `cfg(windows)` breakage that Linux-only `make check` cannot.

    If you touched documentation (`docs/` or `mkdocs.yml`), also verify the docs still build in strict mode:

    ```bash
    mkdocs build --strict
    ```

    (Requires `pip install -r req.txt` first — see rule 13.)

13. **Building release artifacts and dependencies.**

    ```bash
    make build           # Linux: target/release/rml
    make build-windows   # Windows: target/x86_64-pc-windows-gnu/release/rml.exe
    make dist            # rml-cli, rml-tui, rml-gui and rml-all for both, in dist/
    ```

    The Windows target requires:

    - `rustup target add x86_64-pc-windows-gnu`
    - an `x86_64-w64-mingw32-gcc` linker in `PATH` — e.g. the `mingw-w64-gcc` package on Arch, `gcc-mingw-w64-x86-64` on Debian/Ubuntu.

    `make dist` produces four files for each system: `rml-cli`, `rml-tui`, `rml-gui` and `rml-all`, for Windows with `.exe`. Do not commit anything from `target/`, `dist/`, `site/`, or `.venv/` — all are in `.gitignore`.

    The documentation build requires Python packages from `req.txt`. Set up once:

    ```bash
    python3 -m venv .venv
    .venv/bin/pip install -r req.txt
    ```

    `mkdocs build` / `mkdocs build --strict` / `mkdocs serve` should then be run from the `.venv`-activated shell.

14. **Tests.** Launcher logic and its tests live in `rmlib`. `rml` tests its own layer: integration tests of the built binary in `tests/` (command line, signals, the TUI on a pseudo-terminal) and unit tests in `src/`, mostly `src/tui/tests/`. New or changed behavior in `rml` (which should not include launcher logic — see rule 5) must come with tests. Keep TUI state changes in `app/` so that they can be tested.

15. **CI runs the full checks.** On every Pull Request against `dev` or `main`, `.github/workflows/ci.yml` runs three jobs:

    | Job | What it runs |
    |---|---|
    | `check` (Linux) | `make check-ci` |
    | `check-windows` | `rustup target add x86_64-pc-windows-gnu` + `apt-get install mingw-w64` + `make check-windows` + `cargo test --all-features` |
    | `docs` | `pip install -r req.txt` + `mkdocs build --strict` |

    Each job checks out three repositories side by side: `rml` (this repo), `rmlib@dev`, `musutils@dev`. The `make` targets rely on the sibling layout, so the CI mirrors what you have locally (`../rmlib`, `../musutils` next to `rml`).

    Documentation deployment is separate: `.github/workflows/docs.yml` builds and deploys the site to GitHub Pages on `push` to `main` and on `workflow_dispatch`. It does not depend on `rmlib`/`musutils`.

    A PR is not mergeable until all three CI jobs are green.

16. By submitting a Pull Request, you agree that your code will be distributed under the **MIT** license.

---

Questions and suggestions — in Issues.

---

## RU

Спасибо за интерес к проекту!

### Структура

`rml` — CLI-приложение поверх `rmlib` (логика лаунчера) и `musutils` (общие хелперы). Обе библиотеки подключаются локальными путями во время разработки.

- `src/main.rs` — точка входа: разбор CLI, диспетчеризация в обработчики команд; без подкоманды печатается справка.
- `src/cli/mod.rs` — структура `Cli` (`clap`) с верхнеуровневыми аргументами (подкоманда, `--version`).
- `src/cli/handler.rs` — верхнеуровневая диспетчеризация. `handle_cli()` матчит `Commands` и вызывает нужный `commands::<area>::<action>::handle/handler`. Бизнес-логики здесь нет.
- `src/cli/commands/` — каталог на группу команд, файл на действие:
  - `init.rs`
  - `run/` — `mod.rs`, `version.rs`, `instance.rs` (`rml run <VERSION|INSTANCE>`; `instance.rs` под `instances`)
  - `launch_args.rs`, `instance/` — под `#[cfg(feature = "instances")]` (`launch_args.rs` общий с `run`)
  - `config.rs` — `rml config path|show|set|unset`
  - `resman/mods/` — `rml resman mods …`, под `resman-mods`
  - `resman/upgrade.rs` — `upgrade` модов, ресурспаков и шейдеров; требует `instances` и `modrinth`
  - `resman/worlds/` — `rml resman worlds …`, под `resman-worlds`
  - `crash.rs`, `clean.rs` — под `#[cfg(feature = "instances")]`
  - `discord/` — `rml discord …`, под `discord`; общее с интерфейсами лежит в `src/shared/discord/`
  - `login/` — `ely.rs`, `mod.rs` — под `#[cfg(feature = "ely")]`
  - `versions/` — `fetch_list.rs`, `install.rs`, `mod.rs`
  - `modloaders/` — под `#[cfg(any(feature = "fabric", feature = "quilt", feature = "neoforge", feature = "forge"))]`
    - `fabric/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "fabric")]`
    - `quilt/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "quilt")]`
    - `neoforge/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "neoforge")]`
    - `forge/` (`fetch_list.rs`, `install.rs`, `mod.rs`) — `#[cfg(feature = "forge")]`
    - `mod.rs`
  - `mod.rs` — enum `Commands` (clap `Subcommand`) и реэкспорт вложенных enum-ов.
- `src/tui/` — `rml tui`, под фичей `tui`:
  - `app/` — состояние и то, как его меняют клавиши и результаты, по экранам; без ввода-вывода
  - `ui/` — отрисовка; в `keys.rs` подсказки клавиш и справка
  - `tasks/` — вызовы `rmlib` в фоновых задачах и команды, запускаемые дочерними процессами
  - `form.rs` — формы всех команд, построенные по их описаниям в clap
  - `args.rs` — аргументы `rml tui`
  - `images.rs`, `probe.rs` — картинки и вопрос терминалу, как он умеет их показывать
  - `terminal.rs` — настройка и восстановление терминала, сигналы, цикл событий
  - `pty.rs`, `app/terminal.rs` — терминал внутри интерфейса для игры, входа в аккаунты и вопросов (в Windows они получают весь экран)
  - `process.rs` — обнаружение закрытого терминала и завершение запущенной игры; проверяется на настоящем псевдотерминале в `tests/tui_pty.rs`
  - `text.rs` — удаление escape-последовательностей и секретов из показываемого текста
  - `tests/` — тесты состояния, отрисовки, форм и задач
- `src/gui/` — `rml gui`, под фичей `gui`; устройство и правила описаны в `src/gui/AGENTS.md`. Тексты лежат в `assets/langs/`.
- `src/shared/` — то, что нужно и `rml tui`, и `rml gui` и ничего не рисует.
- `docs/` — документация MkDocs (см. `mkdocs.yml`).
- `Makefile` — цели для проверок, сборки и упаковки.
- `.github/workflows/ci.yml` — CI: проверки Rust (Linux + Windows-таргет) и сборка документации.
- `.github/workflows/docs.yml` — деплой документации на GitHub Pages по `push` в `main`.

CLI — тонкий слой над `rmlib`. `rml` не должен заново реализовывать логику лаунчера (разрешение версий, загрузки, сборка classpath, спавн JVM). Если чего-то не хватает — сначала добавьте это в `rmlib`, затем используйте здесь.

### Правила

1. **Все изменения отправляются в ветку `dev`.** Pull Request открывается против `dev`, а не `main`.

2. **`handler.rs` остаётся тонким.** `handler.rs` только парсит верхнеуровневую команду и делегирует. Вся логика конкретных команд — в `src/cli/commands/<area>/<action>.rs`.

3. **Один файл — одно действие команды.** Не складывайте несколько несвязанных команд в один `mod.rs`. Если у `versions` появляется новое действие — добавьте `src/cli/commands/versions/<action>.rs`, зарегистрируйте его в `versions/mod.rs` (enum `VersionsCommands`) и в `commands/mod.rs` (enum `Commands`), обработайте в `handler.rs`. Затем добавьте его в `rml tui`, который умеет всё то же, что и CLI: см. `.agents/skills/tui-feature/SKILL.md`.

4. **Аргументы — рядом с обработчиком.** Каждое действие определяет собственный `#[derive(Args)]`-struct в том же файле, что и функция `handle`/`handler`. Родительский `mod.rs` только объявляет `pub mod <action>;` и ссылается на `<action>::Args` из родительского enum-а.

5. **Логика лаунчера — через `rmlib`.** Установка, загрузки, classpath, JVM-аргументы, авторизация — вызывайте `rmlib` (`rmlib::core::...`, `rmlib::extra::ely::...`, `rmlib::extra::fabric::...`, `rmlib::extra::quilt::...`, `rmlib::extra::neoforge::...`, `rmlib::extra::forge::...`). Не дублируйте его код в `rml`. Если хелпера нет — добавьте сначала в `rmlib`.

6. **Утилиты — через `musutils`.** Цветной вывод статусов (`musutils::types::Status`), рисование линий (`musutils::types::line`), пагинация (`musutils::vec::get_page`), таблицы JSON (`musutils::vec::print_json_as_table`). Не реализуйте их повторно.

7. **Опциональные фичи повторяют `rmlib`.** У `rml` своя таблица `[features]`. Каждая опциональная область — фича, которая прокидывает фичу `rmlib`, а затронутый CLI-код оборачивается `#[cfg(feature = "...")]`:

   ```toml
   [features]
   default = ["ely", "fabric", "quilt", "neoforge", "forge"]
   ely = ["rmlib/ely"]
   fabric = ["rmlib/fabric"]
   quilt = ["rmlib/quilt"]
   neoforge = ["rmlib/neoforge"]
   forge = ["rmlib/forge"]
   ```

   Что включает каждая фича:

   | Фича | Эффект в CLI |
   |---|---|
   | `ely` | подкоманда `rml login ely …`; команда `rml ely …`; флаг `-e, --ely` у `rml run` |
   | `fabric` | подкоманды `rml modloaders fabric …`; флаг `--fabric` у `rml run` |
   | `quilt` | подкоманды `rml modloaders quilt …`; флаг `--quilt` у `rml run` |
   | `neoforge` | подкоманды `rml modloaders neoforge …`; флаг `--neoforge` у `rml run` |
   | `forge` | подкоманды `rml modloaders forge …`; флаг `--forge` у `rml run` |
   | `resman` | группа команд `rml resman …` |
   | `curseforge` | `rml curseforge …`; сборки и обновления с CurseForge (по умолчанию; подразумевает `modrinth`) |
   | `resman-mods` | `rml resman mods …`; `rml resman mods upgrade` также требует `instances` и `modrinth` |
   | `resman-worlds` | `rml resman worlds …` (по умолчанию; подразумевает `resman`) |
   | `discord` | `rml discord …` и показ игр в профиле Discord (по умолчанию; подразумевает `instances`) |
   | `tui` | `rml tui` (по умолчанию выключена; подразумевает `instances`, `modrinth`, `curseforge` и `resman-mods`) |
   | `gui` | `rml gui` (по умолчанию выключена; подразумевает всё нужное её страницам) |

   Без фичи соответствующая команда/флаг **отсутствует** в `rml --help`, а соответствующий модуль `rmlib` не компилируется в бинарь. `rml --no-default-features` — минимальный лаунчер: только vanilla, без `login` и `modloaders`.

   При добавлении новой области паттерн повторяется: новый модуль в `rmlib/src/extra/` → новая фича в `rmlib` → соответствующая фича в `rml` → `#[cfg(feature = "...")]`-гейтинг команд/аргументов → место в `rml tui` и `rml gui`.

8. **`rml --version` отражает реальную сборку.** Формат вывода:
   ```
   rml <ver>
   rmlib <ver> (<modules>)
   musutils <ver> (<modules>)
   v<rml>-<rmlib>-<musutils>
   ```
   Списки модулей берутся из `rmlib::available_modules()` и `musutils::available_modules()`. Не хардкодьте их. Формат вывода не меняется — меняются только фактические списки модулей в зависимости от сборки. При сборке с `--no-default-features` в списке `rmlib` должен остаться только `core`.

9. **Не добавляйте прямых зависимостей от внутренностей `musutils`/`rmlib`.** Используйте публичный API каждой библиотеки. Если чего-то не хватает — предложите сначала добавить это в библиотеку.

10. **Никаких лишних зависимостей.** Предпочитайте `std`. `clap`, `tokio`, `serde_json`, `rpassword`, `ratatui` (с `crossterm`, только для `tui`) уже используются. Новые крейты добавляйте только при реальной пользе.

11. **Пользовательское поведение стабильно.** Имена команд, аргументы, дефолты и формат вывода не должны меняться без документированной причины. Если ломающее изменение CLI неизбежно — отразите это в описании PR и (если есть) в release notes.

12. **Проверяйте то, что изменили.**

    После правки запускайте только:

    ```bash
    make quick T=completion
    ```

    Эта цель прогоняет `cargo fmt --check`, Clippy и тесты, подходящие под `T`, со всеми фичами (другие флаги cargo — в `F="..."`). Не повторяйте прошедшие проверки, если код с тех пор не менялся; при ошибке исправьте и перезапустите только упавшее.

    Полную локальную проверку (Linux) запускайте один раз, в конце всей доработки или перед релизом:

    ```bash
    make check
    ```

    `make check` прогоняет:

    - `cargo fmt --check`
    - `cargo clippy --all-targets -- -D warnings`
    - `cargo clippy --all-targets --no-default-features -- -D warnings`
    - `cargo clippy --all-targets --all-features -- -D warnings`
    - `cargo test --all-features`
    - `cargo build` (возвращает обычный бинарь в `target/debug`)

    Всё должно быть зелёным. Полная матрица фич — дело CI: `make check-ci` добавляет `cargo check` всех сочетаний фич и тесты без фич по умолчанию. Отдельные цели тоже доступны (`make fmt-check`, `make clippy`, `make clippy-no-default`, `make check-default`, `make check-no-default`, `make check-ely`, `make check-fabric`, `make check-quilt`, `make check-neoforge`, `make check-forge`, `make check-all`).

    Дополнительно, если вы трогали что-то, что может повлиять на Windows-сборку (`cfg`-атрибуты, платформо-специфичный код, новые зависимости), запустите:

    ```bash
    make check-windows
    ```

    Для этого нужны `rustup target add x86_64-pc-windows-gnu` и линкер `x86_64-w64-mingw32-gcc` в `PATH` (см. правило 13). Это надмножество проверки — `cargo check --all-targets --target x86_64-pc-windows-gnu` — и ловит поломки `cfg(windows)`, которые Linux-only `make check` не видит.

    Если вы трогали документацию (`docs/` или `mkdocs.yml`), дополнительно проверьте, что она собирается в строгом режиме:

    ```bash
    mkdocs build --strict
    ```

    (Сначала нужен `pip install -r req.txt` — см. правило 13.)

13. **Сборка релизных артефактов и зависимости.**

    ```bash
    make build           # Linux: target/release/rml
    make build-windows   # Windows: target/x86_64-pc-windows-gnu/release/rml.exe
    make dist            # rml-cli, rml-tui, rml-gui и rml-all для обеих систем, в dist/
    ```

    Для Windows-таргета нужны:

    - `rustup target add x86_64-pc-windows-gnu`
    - линкер `x86_64-w64-mingw32-gcc` в `PATH` — например, пакет `mingw-w64-gcc` в Arch, `gcc-mingw-w64-x86-64` в Debian/Ubuntu.

    `make dist` кладёт в `dist/` по четыре файла для каждой системы: `rml-cli`, `rml-tui`, `rml-gui` и `rml-all`, для Windows с `.exe`. Не коммитьте ничего из `target/`, `dist/`, `site/` или `.venv/` — все они в `.gitignore`.

    Для сборки документации нужны Python-пакеты из `req.txt`. Установка один раз:

    ```bash
    python3 -m venv .venv
    .venv/bin/pip install -r req.txt
    ```

    После этого `mkdocs build` / `mkdocs build --strict` / `mkdocs serve` запускаются из активированного `.venv`.

14. **Тесты.** Логика лаунчера и её тесты живут в `rmlib`. `rml` тестирует свой слой: интеграционные тесты собранного бинаря в `tests/` (командная строка, сигналы, TUI на псевдотерминале) и юнит-тесты в `src/`, в основном `src/tui/tests/`. Новое или изменённое поведение `rml` (логики лаунчера в нём быть не должно — см. правило 5) должно идти с тестами. Изменения состояния TUI держите в `app/`, чтобы их можно было проверить.

15. **CI гоняет полные проверки.** На каждый Pull Request против `dev` или `main` файл `.github/workflows/ci.yml` запускает три джобы:

    | Джоба | Что запускает |
    |---|---|
    | `check` (Linux) | `make check-ci` |
    | `check-windows` | `rustup target add x86_64-pc-windows-gnu` + `apt-get install mingw-w64` + `make check-windows` + `cargo test --all-features` |
    | `docs` | `pip install -r req.txt` + `mkdocs build --strict` |

    Каждая джоба чекаутит три репозитория рядом: `rml` (этот репо), `rmlib@dev`, `musutils@dev`. Цели `make` полагаются на такое соседство, поэтому CI повторяет вашу локальную раскладку (`../rmlib`, `../musutils` рядом с `rml`).

    Деплой документации — отдельно: `.github/workflows/docs.yml` собирает и деплоит сайт на GitHub Pages по `push` в `main` и по `workflow_dispatch`. От `rmlib`/`musutils` он не зависит.

    PR не считается готовым к мержу, пока все три джобы CI не зелёные.

16. Отправляя Pull Request, вы соглашаетесь, что ваш код будет распространяться под лицензией **MIT**.

---

Вопросы и предложения — в Issues.