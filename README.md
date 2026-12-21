# Svirka Desktop

Svirka (music.bencit.com) in its own window, for Windows, macOS and Linux. It is the web app, so new Svirka features
show up without updating this. The window adds a kept login, media keys and the OS media overlay, close to tray, Jam
links (`svirka://jam/<id>`), and its own entry in Svirka Connect ("Svirka Desktop"), so playback moves between it, the
phone and browsers.

Built with Tauri 2 (Rust): the window is the system's own webview (WebView2 on Windows, WKWebView on macOS, WebKitGTK on
Linux), so the app is a few MB and no browser comes with it. Version 1.x was Electron.

- Code: `src-tauri/src/main.rs` (window, tray, Jam links, updates), `src-tauri/tauri.conf.json`, `web/index.html` (the
  start page, which waits until music.bencit.com answers).
- Run from source: `npm install && npx tauri dev` (needs Rust and, on Linux, the WebKitGTK development packages; see
  `ci/Dockerfile`).
- Build: CI only (`.forgejo/workflows/build.yml`). The AppImage and the Windows installer (cross-compiled with
  cargo-xwin) build in `ci/Dockerfile`'s image on the homelab runner; the macOS app on the MacBook's runner.
- Release: bump `version` in package.json, then `git tag vX.Y.Z && git push origin vX.Y.Z` (to git.bencit.com). The run
  attaches `Svirka-Setup-X.Y.Z.exe`, `Svirka-X.Y.Z.AppImage` and `latest.json` to the release on git.bencit.com; its mac
  job then adds `Svirka-X.Y.Z-mac.dmg` and the Mac update (the Mac part comes when the Mac is awake).
- Updates: the app checks `releases/download/latest/latest.json` at start and every 4 hours, downloads the new version
  in the background and installs it when Svirka quits (or from the tray's "Restart to update"). Updates are signed with
  the key in the `TAURI_SIGNING_PRIVATE_KEY` secret (a copy is in `~/.tauri/svirka-desktop.key` on the homelab); the
  public key is in tauri.conf.json. Without that key, no update can be published.
- macOS: the app is ad-hoc signed (no Apple Developer ID). The first start needs System Settings → Privacy & Security →
  Open Anyway. Updates work, because Tauri checks its own signature.
- From 1.x: `latest.yml` and `latest-linux.yml` let the Electron app update itself to 2.x; the Windows installer then
  removes 1.x (`src-tauri/windows/hooks.nsh`). Svirka asks to sign in once.
