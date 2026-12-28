```sh
rml login ely [OPTIONS]
```

authenticate with an Ely.by account and optionally install the Ely.by Authlib patch.

*Available when `rml` is built with the `ely` feature (enabled by default).*

### Options

| Option                  | Description                                                                                       | Default |
| ----------------------- | ------------------------------------------------------------------------------------------------- | ------- |
| `-a, --ask`             | Prompts interactively for the Ely.by login and password. After authentication, waits for a key press before displaying authentication data. Conflicts with `--login` and `--passwd`. | — |
| `-l, --login <LOGIN>`   | Ely.by account login. Required unless `--ask` or `--patch` is specified.                          | —       |
| `-p, --passwd <PASSWD>` | Ely.by account password. Required unless `--ask` or `--patch` is specified.                       | —       |
| `--passwd-stdin`        | Reads the password as one line from stdin, so that it is not in the shell history.                | —       |
| `--no-wait`             | Prints the authentication data without waiting for a key press.                                   | —       |
| `--patch`               | Installs the Ely.by Authlib patch.                                                                | —       |
| `--browser`             | Sign in through Ely.by's browser device-code flow using rml's registered OAuth client. | — |
| `--no-site`             | With `--browser`, does not connect the Ely.by site after saving.                                  | —       |
| `--renew <NAME>`        | Renews one saved profile if it is about to expire, and prints no tokens. Supports `--json` and `--auth-path`. | — |
| `--libs <LIBS_PATH>`    | **Optional.** Path to the libraries directory. Requires `--patch`.                               | —       |
| `-j, --json`            | Outputs authentication information in JSON format. Conflicts with `--ask`.                       | —       |
| `--save`                | After successful authentication, store the account as a profile under `<auth-path>/profiles/ely/<username>.json`. | —       |
| `--auth-path <DIR>`     | **Optional.** Directory holding saved profiles. Defaults to `auth_path` from config.              | Config  |
| `-h, --help`            | Displays help information.                                                                        | —       |

### Authentication

You can provide your credentials directly using `--login` and `--passwd`:

```sh
rml login ely --login Musek --passwd mypassword
```

When using this mode, the authentication information, including the access token, is displayed immediately after successful authentication.

Alternatively, use `--ask` to enter the credentials interactively:

```sh
rml login ely --ask
```

The password is entered securely without being displayed in the terminal.

When `--ask` is used, `rml` waits for a key press after successful authentication before displaying the authentication information. This prevents sensitive information such as the access token and client token from being displayed immediately after entering the password.

### JSON Output

Use `--json` to output the authentication result as formatted JSON:

```sh
rml login ely --login Musek --passwd mypassword --json
```

The JSON output is displayed immediately after successful authentication.

### Saving a profile

Use `--save` to store the authenticated account as a reusable profile:

```sh
rml login ely --login Musek --passwd mypassword --save
```

The profile is written to `<auth-path>/profiles/ely/<username>.json` (the username comes from the profile returned by Ely.by). It can then be used by `rml run -p -e -u <username> …` to launch without passing the token on the command line.

Store the profile in a custom auth directory:

```sh
rml login ely --ask --save --auth-path ./my-auth
```

The profile contains the access token and client token, and is [encrypted](../profiles.md#encryption). If that is not possible, a warning is printed; treat such a file as sensitive.

### Authlib Patch

Use `--patch` to install the Ely.by Authlib patch:

```sh
rml login ely --patch
```

Specify a custom libraries directory:

```sh
rml login ely --patch --libs ./libraries
```

### Examples

Authenticate using login and password. Authentication data is displayed immediately:

```sh
rml login ely --login Musek --passwd mypassword
```

Authenticate interactively. Press any key after successful authentication to display the authentication data:

```sh
rml login ely --ask
```

Authenticate and output the result as JSON:

```sh
rml login ely --login Musek --passwd mypassword --json
```

Authenticate and save a reusable profile:

```sh
rml login ely --ask --save
```

Install the Ely.by Authlib patch:

```sh
rml login ely --patch
```

Install the patch using a custom libraries directory:

```sh
rml login ely --patch --libs ./libraries
```
### Two-factor authentication

If Ely.by reports that the account is protected by two-factor authentication, `rml` prompts for the current TOTP code without echoing it, then retries login. The code is used only for that authentication request and is not saved. With `--json`, successful output remains on stdout; prompts and errors use stderr.

To authenticate by choosing your account on the Ely.by website instead of entering credentials in `rml`, run:

```sh
rml login ely --browser --save
```

`rml` first prints the verification URL and one-time code. In an interactive terminal, press Enter when you are ready; then it opens the page in your default browser. You can copy the code before pressing Enter. In a non-interactive terminal, it attempts to open the page immediately. Complete the sign-in there; `rml` waits for approval and then saves the profile. If the browser cannot be opened automatically, open the printed URL manually.

With `--save`, `rml` then connects the same account on the Ely.by site, which manages the skins: it reads your browser session and, if there is none, opens the sign-in page once more (up to 60 seconds). This happens only in an interactive terminal. If it fails, a warning names `rml ely session import` and the exit code stays 0. `--no-site` turns it off.

### Renewing a profile

```sh
rml login ely --renew Musek
```

Saved profiles are also renewed before a launch when they are about to expire.
