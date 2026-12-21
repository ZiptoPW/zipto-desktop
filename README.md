# Zipto Desktop

![Zipto Desktop](.github/social-preview.png)

Rust (Tauri v2) desktop app. One window loads https://zipto.pw, so the website and the client (the `/client` page) run together. Adds Discord Rich Presence.

## Layout

At start a small launcher window (`dist/launcher.html`, `src/launcher.rs`) shows while the app checks for updates and the site loads. The main window stays hidden until zipto.pw has loaded, so there is no white flash, then opens in a window or full screen. If the site does not load, the launcher offers Try again; after 10 seconds it also offers Open anyway.

The window holds two webviews:

- `shell`: the bundled title bar and frame in `dist/` (window buttons, resize edges).
- `content`: the live site, under the title bar. `src/layout.rs` keeps it sized on resize, maximize and full screen.

All navigation is the site's own. The title bar uses the site's look: Quicksand, the navbar's tab style, and the site's colours. `src/bridge.js` reads the site's CSS variables (`--navbar-bg`, `--primary-color`, `--secondary-color` and others) and sends them to the shell, so the title bar follows the site's theme and admin-set colours.

Features:

- Title bar: logo (goes home), back, forward, reload, page title, full screen, minimize, maximize and close.
- F11 or the title bar button: full screen with no frame, for the hotel.
- Tray icon: click to show the window. The menu has Open Zipto, Enter Hotel and Quit.
- One instance only: starting the app again focuses the open window.
- Window size, position and maximized state are restored on start.
- Logins: WebView2 offers to save passwords and fills them in next time (`src/autofill.rs`). Saved passwords and cookies stay in the app's own profile under `%LOCALAPPDATA%\pw.zipto.desktop`, separate from Edge and Chrome. Browser-extension password managers do not run inside the app.

Pages call Rust only through the commands listed in `build.rs`, and `capabilities/` limits which webview may call which.

## Run

```
cargo run
```

Environment variables:

- `ZIPTO_DISCORD_CLIENT_ID`: overrides the Discord application ID, at run time or at build time.
- `ZIPTO_URL`: site to load instead of https://zipto.pw, for example a local CMS on `http://localhost:3000`.

## Installer

`installer/` is Zipto Setup, a small Tauri app styled like zipto.pw. It carries the Zipto app inside it.

```
npx @tauri-apps/cli@2 build --no-bundle
cargo build --release --manifest-path installer/Cargo.toml
```

The first command builds `target/release/zipto-desktop.exe`. The second builds `installer/target/release/zipto-setup.exe` around it (set `ZIPTO_APP_EXE` to use another build).

Zipto Setup installs per user, with no admin prompt, to `%LOCALAPPDATA%\Programs\Zipto`. It adds Start menu and desktop shortcuts and an entry in installed apps, whose Uninstall button runs the same setup with `/UNINSTALL`. Saved logins are kept on uninstall.

Run with `/P` or `/S` (and `/UPDATE`), it installs silently over the existing copy, and `/R` opens Zipto afterwards. This is how the updater runs it.

On Linux the app ships as an AppImage, a `.deb` and an `.rpm`.

## Updates

On start the launcher checks `latest.json` on the newest GitHub release, giving up after 4 seconds. When there is a newer version it downloads the new setup, checks its signature, installs it and reopens Zipto on its own, showing progress in the launcher. While the app is open it checks again every 30 minutes; a newer version then shows as an update button in the title bar, which installs it the same way. On Linux this works for the AppImage only; `.deb` and `.rpm` users update through their package manager.

Updates are signed with a minisign key. The public key is in `tauri.conf.json`. The private key must be in the repository secret `TAURI_SIGNING_PRIVATE_KEY`; keep a backup of it, because a lost key means installed copies can never update again.

## Releases

`.github/workflows/release.yml` builds Zipto Setup on Windows and the Linux packages on Ubuntu, signs them, writes `latest.json` and attaches everything to a draft GitHub release. To release:

1. Raise `version` in `Cargo.toml` and `tauri.conf.json`.
2. Push a tag such as `v0.3.0`.
3. Check the draft release and publish it. Installed copies only see an update once it is published.

The setup is not code-signed, so Windows SmartScreen warns on first run until a signing certificate is added.

## Discord Rich Presence

The app talks to the Discord desktop client over its local IPC pipe (`src/presence.rs`). The default application is "Zipto Bot" (`1582924140384493570`); `ZIPTO_DISCORD_CLIENT_ID` overrides it.

Portal setup:

1. Rename the application to `Zipto`: Discord shows "Playing <application name>".
2. Under Rich Presence > Art Assets, upload the logo with the key `logo`.
3. Under Rich Presence > Invite Image, set the 1024x576 cover shown on invites.

What it shows:

- On the website: "Browsing the website" plus the page name, an elapsed timer and a "Play Zipto" button.
- In a room: "In <room>", "Room by <owner>" and, in open rooms, the party size (users in the room of the room cap, e.g. "3 of 25").
- At a hotel event (when you are in the event room): "At event: <title>".

Visit button:

- In an open room, the status shows "Visit room" (https://zipto.pw/room/<id>) and "Play Zipto". Anyone who clicks it opens the site, logs in if needed and enters the room; the server still applies bans and room rules.
- Rooms with a doorbell or password show their name only: no room id, party size or button. Invisible rooms show "In the hotel".
- Discord never shows activity buttons on your own profile, only to other people.
- Event invites: in an event room (open rooms only) the status carries a join secret instead of buttons, because the classic IPC can't have both. Friends can then be invited with the + button in any Discord chat, and people with the app click Join to go straight into the room. If their app is closed, Discord starts it through the `discord-<application id>` protocol the app registers. A Join while signed out keeps the room for 10 minutes until `/me` loads.

The app reconnects to Discord every 15 seconds if Discord starts later or restarts. The Discord status can be turned off in the settings menu.

## Settings menu

The cog in the title bar opens a popover styled like the site's dropdowns (`dist/menu.html`, a separate webview that takes the site's theme colours): Reload, Open in browser, Zoom (minus, reset, plus), a Discord status switch, Clear cache, Log out (clears cookies and site storage), and the version. Esc or clicking elsewhere closes it. Settings are saved in `%APPDATA%\pw.zipto.desktop\settings.json`.

## Client presence hook

Flash-UI's `useDesktopPresence` posts this to the page that embeds it (only a `zipto.pw` or localhost parent):

```js
window.parent.postMessage({
  type: 'zipto:presence',
  presence: { details: 'In Lobby', state: 'Room by Ghost', roomId: 123, userCount: 3, maxUsers: 25, event: null }
}, parentOrigin);
```

`presence: null` falls back to "In the hotel". Discord needs 2 to 128 characters per text field; the app trims longer text.

## Credits

Made by [Hxmada](https://hxmada.dev) and [Ghost](https://drip.sbs/ghost).

## Links

- Pages on `zipto.pw`, its subdomains, `localhost` (with `ZIPTO_URL`) and `findretros.com` (vote flow) stay in the app.
- Discord's login and authorize pages (`discord.com/login`, `/register`, `/oauth2/authorize`) also stay in the app, so "Sign in with Discord" returns to the site inside the window. They can't call the app's commands: only `zipto.pw` and localhost pages can.
- Other sites open in the default browser.
