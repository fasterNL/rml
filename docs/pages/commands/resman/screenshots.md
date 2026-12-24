# `rml resman screenshots`

List, open and delete screenshots.

*Available when `rml` is built with the `resman-screenshots` feature (enabled by default).*

```sh
rml resman screenshots <list|open|remove> [--instance-name NAME | --game-path DIR] [OPTIONS]
```

Screenshots are the PNG and JPEG files in `screenshots`. The game directory is `--game-path DIR`, or the [instance](../instance.md) `--instance-name NAME`; without either, the current directory if it has an instance `rml.json`, else `~/.minecraft`. Links and directories there are ignored.

## list

```sh
rml resman screenshots list --instance-name fun [-j]
```

Name, date (UTC) and size, newest first. `-j, --json` adds the path; `modified` is in seconds since 1970.

## open

```sh
rml resman screenshots open --instance-name fun [NAME]
```

Opens `NAME`, or the newest screenshot, in the system's viewer (`xdg-open`, `open` on macOS). If that fails, the path is printed and the exit status is 1.

## remove

```sh
rml resman screenshots remove --instance-name fun <NAME>... [-y]
```

Deletes the files for good. It asks first; without a terminal pass `-y, --yes`. `NAME` is a file name, not a path, and nothing is deleted if one of the names is wrong.

## In `rml tui`

On the Content screen the Screenshots tab lists them with a preview of the selected one. `Enter` opens it in the viewer, `d` deletes it after a `y`. Previews need a terminal wide enough for the side panel; files over 64 MiB or 8192 pixels on a side have none.
