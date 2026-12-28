# `rml login ms`

Official Microsoft / Minecraft account commands.

Backed by `rmlib::core::auth`. Tokens are stored in `ms.json` inside the auth directory, which is `auth_path` from `paths.json` by default (`~/rml/auth`). They are [encrypted](../profiles.md#encryption); if that is not possible, a warning is printed after the login.

Available with the default build and with `--no-default-features` — unlike [`rml login ely`](ely.md), it does not depend on the `ely` feature.

## `--auth-path` and `--save`

Both are global for `login ms`, placed after `ms`:

```sh
rml login ms --save data
```

| Flag | Meaning |
|---|---|
| `--auth-path <DIR>` | Use `DIR` as the auth directory instead of the configured `auth_path`. Applies to `ms.json` and to saved profiles. |
| `--save` | After a successful login / profile retrieval, store the account as a profile under `<auth-path>/profiles/ms/<username>.json`. Applies to `login` and `data`. |

The flags are `global`, so they can also be given after the subcommand.

A saved profile also keeps the Microsoft refresh token and the expiry time of the Minecraft token, which lives about a day. [`rml run -p`](../run.md#profiles) uses them to renew the token before the launch, without `ms.json`. The profile is looked up by username, so after the account is renamed, save it again.

## `rml login ms login`

```sh
rml login ms login
```

Starts the interactive Microsoft **device code** login:

1. Prints a verification URL and a user code (to **stderr**, so a piped stdout stays clean).
2. Waits until you confirm in the browser. A lost connection does not end the login: `rml` keeps asking until the code expires, usually in 15 minutes.
3. Saves the resulting tokens to `ms.json`.
4. Without `--json`, asks for a key press before printing the tokens — they are personal data. `--no-wait` prints them at once.

With `--save`, the account is also resolved and stored as a profile (`profiles/ms/<username>.json`).

If Xbox does not let the account in, the error says why and what to do: the account has no Xbox profile, it is a child account outside of a family, Xbox is not available in its country, and so on. An unknown reason is shown with its number, which can be searched for.

| Flag | Meaning |
|---|---|
| `-j`, `--json` | Print the saved tokens as JSON instead of the formatted output. Skips the key-press prompt. |

```sh
rml login ms login -j | wl-copy   # stdout is the tokens JSON only
rml login ms login --save         # log in and save a reusable profile
```

## `rml login ms refresh`

`rml login ms refresh --profile <NAME>` renews one saved profile if it is about to expire, and prints no tokens. In `rml tui` it is `r` on Accounts.

```sh
rml login ms refresh
```

Refreshes the saved session without user interaction: reads the `refresh_token` from `ms.json`, exchanges it for new tokens, and saves them back. Microsoft rotates refresh tokens, so the file is updated. The saved profiles of the same account are renewed too; one that cannot be decrypted is skipped with a warning.

Fails if there is no saved `ms.json`, or if it was encrypted by another user or computer — run `rml login ms login` first.

Without `--json`, asks for a key press before printing the refreshed tokens (personal data). `--no-wait` prints them at once. With `--json`, stdout is the tokens JSON only.

| Flag | Meaning |
|---|---|
| `-j`, `--json` | Print the refreshed tokens as JSON. Skips the key-press prompt. |

## `rml login ms data`

```sh
rml login ms data
```

Retrieves the Minecraft profile. This is the high-level command:

1. Reads `ms.json`.
2. Refreshes the tokens; if that fails, falls back to the device-code login.
3. If no tokens exist, starts the device-code login.
4. Runs Xbox Live → XSTS → Minecraft Services and prints the profile.

If the account has no Minecraft license, a warning is printed and the license-dependent fields contain the `"no_license"` placeholder — the command still prints all data it could obtain (for example `xuid`).

Without `--json`, asks for a key press before printing the profile — it contains a personal access token. `--no-wait` prints it at once. With `--json`, stdout is the profile JSON only.

With `--save`, the profile is stored under `<auth-path>/profiles/ms/<username>.json`.

| Flag | Meaning |
|---|---|
| `-j`, `--json` | Print the profile as JSON. Skips the key-press prompt. |

```sh
rml login ms data --json
rml login ms data --save         # fetch the profile and save it for `rml run -p`
```

## `rml login ms logout`

```sh
rml login ms logout
```

Deletes `ms.json` from the auth directory, even one that cannot be read — logs the account out on this machine.

| Flag | Meaning |
|---|---|
| `-j`, `--json` | Print `{"ok": true}` instead of the status line. |

## Typical flow

```sh
rml login ms login --save   # first time: log in and save a profile
rml login ms data           # get the profile (refreshes or logs in as needed)
rml login ms refresh        # refresh the session explicitly
rml login ms logout         # log out
```

For scripting, `rml login ms data --json` is usually enough — it handles refresh and login internally. With `--json`, all human-readable output (device-code banner, prompts, warnings) goes to stderr, so `… --json | jq` / `| wl-copy` receives clean JSON.

## See also

- [Init](../../getting-started/init.md) — `auth_path` in `paths.json`.
- [Run](../run.md) — `rml run -p` loads a saved profile.
- [Ely.by login](ely.md) — the alternative (non-official) auth flow.