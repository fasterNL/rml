---
name: release
description: Use when preparing or changing the rml or rmlib release process and artifacts.
---

# Release workflow

1. Read `.github/workflows/release.yml` and `.github/workflows/ci.yml`. The release workflow builds Linux and Windows artifacts; CI runs broader checks. Reproduce both before a release.
2. Confirm `Cargo.toml` version and tag agree. The required tag format is `v<RML_VERSION>-<RMLIB_VERSION>-<MUSUTILS_VERSION>`. Verify matching dependency tags exist: `rmlib` uses `v<RMLIB_VERSION>-<MUSUTILS_VERSION>` and `musutils` uses `v<MUSUTILS_VERSION>`; the release workflow checks out those exact refs.
3. Run the release builds locally from the `rml` root:
   - `make build` for Linux; confirm `target/release/rml` exists.
   - `make build-windows` for Windows; install the `x86_64-pc-windows-gnu` Rust target and MinGW first, then confirm `target/x86_64-pc-windows-gnu/release/rml.exe` exists.
   These are release workflow steps, separate from CI checks.
4. Reproduce CI checks with `make check-ci`, `make check-windows`, and `mkdocs build --strict`. The Windows check also requires the Windows Rust target and MinGW. Install docs dependencies from `req.txt` if needed.
5. The release attaches Linux `rml` and Windows `rml.exe`. For workflow changes, verify tag parsing, dependency refs, both build commands, and artifact paths. Check release templates where applicable.
6. Do not push tags or publish unless explicitly requested. In the release summary, list commands run and separate CI checks from release artifact builds.
