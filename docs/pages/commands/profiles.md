# profiles

Saved game accounts. They are made by [`rml login ms`](login/ms.md) and [`rml login ely`](login/ely.md) with `--save`.

```sh
rml profiles list
rml profiles list --provider ely
rml profiles show Musek
rml profiles delete Musek
```

| Command | Description |
| --- | --- |
| `rml profiles list` | The saved names of `--provider`, with `not encrypted` after those whose [file is open](#encryption); with `--offline` the stored offline names |
| `rml profiles show <NAME>` | What is known about the account, without its tokens |
| `rml profiles delete <NAME>` | Delete the profile. If it was the default account, there is none afterwards |
| `rml profiles default` | Show the [default account](run.md#default-account-and-offline-names) |
| `rml profiles set-default <NAME>` | Use this saved profile for launches that name no account |
| `rml profiles set-default --offline <NAME>` | The same with an offline name, which is stored too |
| `rml profiles clear-default` | Have no default account |
| `rml profiles add-offline <NAME>` | Store an offline name |
| `rml profiles remove-offline <NAME>` | Forget it |

| Option | Description |
| --- | --- |
| `--provider <PROVIDER>` | `ms` (default) or `ely` |
| `--auth-path <DIR>` | Directory with the saved profiles. Defaults to `auth_path` from config |
| `-j, --json` | Print results as JSON |

With `--json`, `rml profiles list` prints `[{"username": "Musek", "encrypted": true}]`, and with `--offline` an array of names.

## Encryption

Saved logins are encrypted, so a copy of their files is of no use to others: in a backup, in a shared folder, in an archive with your `rml` directory. This covers the profiles, `ms.json` of [`rml login ms`](login/ms.md) and the session of [`rml ely`](ely.md#session). It does not protect from a program that runs as you.

- **Windows** opens them only for the same user on the same computer.
- **Linux** keeps their key in the password store of the desktop, such as GNOME Keyring or KWallet. Without one the files stay open, readable only by you. `rml` then warns when you sign in and when a game starts, and marks such accounts `not encrypted` here and in [`rml tui`](tui.md).

Logins saved by an older `rml` are encrypted the first time they are read. The older `rml` cannot read them any more and needs a new login.

After a move to another computer, or if an administrator has reset your Windows password, sign in again: `rml login ms login --save` or `rml login ely --ask --save`. The new login replaces the old one. `rml profiles delete` and the logout commands work with such files too.

More about it is in the [documentation of rmlib](https://github.com/musdev13/rmlib/blob/dev/docs/pages/core/secret.md).
