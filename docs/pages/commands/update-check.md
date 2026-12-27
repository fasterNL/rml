# `rml update-check`

```sh
rml update-check [-j]
```

Asks GitHub for the latest release of `rml` and says whether it is newer than this build, with the link to its page. Nothing is downloaded and nothing about you is sent beyond the request itself. It is only asked when you run the command; in `rml tui` it is refused in offline mode.

`-j, --json` prints `current`, `latest`, `newer` and `url`.
