# Agent instructions

- `rml` is the CLI layer over `../rmlib`; command definitions and handlers live under `src/cli/`, the full-screen interface under `src/tui/`, the window (feature `gui`, not in `default`) under `src/gui/` with its own `AGENTS.md`. What both interfaces need and draws nothing is in `src/shared/`.
- Feature flags mostly forward to `rmlib`; inspect `Cargo.toml` before changing command availability or behavior.
- For a task, start with the relevant command module and nearby tests. Use `rg` for symbol searches; skip `target/`, `dist/`, and generated docs.
- Keep command names, arguments, defaults, and output stable unless the task requires a change. Consider both local path dependencies (`../rmlib`, `../musutils`).
- **`rml tui` can do everything the CLI can.** A new or changed command, argument or feature is not finished until it works there too: follow `.agents/skills/tui-feature/SKILL.md`. If it needs nothing beyond the generated form, say so in your report.
- After an edit run only `make quick T=<part>` for what changed. Do not rerun checks that passed if the code has not changed since; on failure, fix and rerun only what failed. Run `make check` once, at the end of the whole update or before a release; the full feature matrix is CI's job.
- Release workflow details are in `.github/workflows/release.yml`; use `.agents/skills/release/SKILL.md` for release tasks.
