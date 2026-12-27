# NFA Loader

A Windows account manager and Steam launcher from shefu223.shop. Save Steam accounts with their login tokens, check them against Steam, and sign any of them in with one click.

![NFA Loader showing a saved snapshot of two accounts](assets/screenshot.png)

The screenshot uses sample profiles. Their avatars, ratings and warranty times are examples, not live data. A fresh Windows installation starts with an empty list. Entries saved by the old read-only version stay visible and can be upgraded by adding them again with a token.

## Use

- **Add account** takes one line: `username----token`. The SteamID is read from the token, the account is checked against Steam, and it joins the list. Adding the same SteamID again refreshes its token.
- **Checks** run on their own. The dot on each row turns green for a working token and red for a dead one; a pulsing dot means a check is running. Checks read Premier rating and wins, Wingman rank, and competitive cooldowns straight from Steam. The refresh button in the list header re-checks everything and can be stopped mid-run.
- **Settings** holds an optional [Steam Web API key](https://steamcommunity.com/dev/apikey) for Steam level and VAC status, plus Log out of Steam and Clear Steam data. Everything else works without a key.
- **Log in** signs Steam in as the selected account: Steam closes, its login files are updated, and it restarts on that account. Accounts already known to Steam are preserved. Without a selected token account the button falls back to **Open Steam**.
- **Copy login** copies the full `username----token` line for the selected account. Keep it private — anyone who has it can sign in.
- Press **Ctrl K** to search. Arrow keys, **Home** and **End** move through the list. Hover a row and click the trash icon, or focus it and press **Delete**, to remove it. **Delete all** includes accounts hidden by search. Deleting only changes this list; the Steam account itself is untouched.

Tokens are stored under your Windows user (`%APPDATA%\shefu223-launcher`) and are sent only to Steam, plus shefu223.shop for warranty time. The app asks for administrator access on start so it can update Steam's login files.

## Build on Windows

Install current stable Rust with the x64 MSVC toolchain, Visual Studio Build Tools with Desktop development with C++, the Windows SDK and the WebView2 runtime. In PowerShell, run

```powershell
.\build.ps1
```

The build creates `nfa.exe` in the project root. Opening it again brings the existing window forward. The [Windows workflow](.github/workflows/windows.yml) builds the app, runs the Rust tests and checks concurrent and repeated startup.

## Layout

- `src/main.rs` wires the Tauri commands, single-instance behavior and administrator relaunch.
- `src/token.rs` reads and validates Steam refresh-token JWTs.
- `src/vdf.rs` parses and writes Valve's VDF config format.
- `src/steam.rs` merges accounts into Steam's login files, encrypts tokens with DPAPI and manages the Steam process and registry.
- `src/probe.rs` checks tokens against Steam's connection managers and reads CS2 stats, profiles, bans, levels and inventory value.
- `src/vault.rs` persists the roster, check results and settings.
- `src/shop.rs` talks to the warranty API and the release manifest.
- `src/launch.rs` guards against overlapping Open Steam requests.
- `ui/` contains the embedded HTML, CSS, JavaScript and artwork.
- `preview/` contains the browser sample data and images. These files are excluded from the executable.
- `tauri.conf.json` and `capabilities/` configure the window and its permissions.
- `latest.json` is the release manifest read by the update check.
