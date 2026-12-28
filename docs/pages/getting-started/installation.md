# Java
**You need to install JRE/JDK any version (depends on minecraft version)**

---

# Installation
## Releases
You can download pre-built binaries for **Windows** and **Linux**. *MacOS users can build from source code*

- **GitHub -** [**Link**](https://github.com/musdev13/rml/releases)

| File | What is in it |
| --- | --- |
| `rml-cli` | commands only |
| `rml-tui` | commands and [`rml tui`](../commands/tui.md), the full-screen interface in a terminal |
| `rml-gui` | commands and [`rml gui`](../commands/gui.md), the window |
| `rml-all` | everything |

Those for Windows end in `.exe`. Rename the file to `rml` if you like: the commands on these pages are written that way.

Open `rml-gui` or `rml-all` with a double click to get the window.

On Linux make the file executable first, in its properties or with

```sh
chmod +x rml-gui
```

If your file manager does not run programs, start the window from a terminal: `./rml-gui gui`.

Up to 0.17.0 a release had one file for each system, with the commands and `rml tui`. That is `rml-tui` now.

---

## Build
### Depends
- **rust/cargo**
### Preparing
First you need to create a new directory and `cd` to it.

After that you need to clone 2 libraries beside `rml`. All three have to be of the same release, so update them together:

#### musutils
includes some base utils for my projects
```sh
git clone --depth 1 https://github.com/musdev13/musutils.git
```

#### rmlib
main library that includes launcher logic
```sh
git clone --depth 1 https://github.com/musdev13/rmlib.git
```

### rml build
clone stable **main** branch from **GitHub** repo:
```sh
git clone --depth 1 https://github.com/musdev13/rml.git
```
change directory
```sh
cd rml
```
and build
```sh
cargo build --release
```

This builds the commands alone. For the interfaces add the features `tui`, `gui` or both:
```sh
cargo build --release --features tui,gui
```

### The key of CurseForge
CurseForge gives [an API key](https://console.curseforge.com) to each launcher. To build yours into the program, set `RML_CURSEFORGE_KEY` for the build:
```sh
RML_CURSEFORGE_KEY='$2a$10$…' cargo build --release
```
Anyone can read the key out of the finished program, so use one that you can replace. Without the variable the program has no key, and [its users set their own](../commands/curseforge.md#the-api-key).
