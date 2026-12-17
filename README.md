# Svirka Desktop

Svirka (music.bencit.com) in its own window, for Windows, macOS and Linux. It's the web app, so new Svirka features show up
without updating this. The window adds a kept login, media keys and the OS media overlay, and its own entry in
Svirka Connect ("Svirka Desktop"), so playback moves between it, the phone and browsers.

- Run from source: `npm install && npm start`
- Build: `npm run dist` → `dist/` (the Windows installer needs Windows, Wine or CI; the AppImage builds on Linux)
- Release: bump `version` in package.json, then `git tag vX.Y.Z && git push --tags` (to git.bencit.com). Forgejo Actions
  (`.forgejo/workflows/build.yml`, on the runner on the main PC) builds both and attaches `Svirka-Setup-X.Y.Z.exe` and
  `Svirka-X.Y.Z.AppImage` to the GitHub release; its mac job, on the MacBook's runner, then adds `Svirka-X.Y.Z-mac.dmg`
  (the .dmg comes when the Mac is awake). GitHub only gets a push mirror and keeps the manual Windows screenshot run.
- macOS: the .dmg is ad-hoc signed (no Apple Developer ID). The first start needs System Settings → Privacy & Security →
  Open Anyway, and the Mac app does not update itself: download the new .dmg.
- Updates: installed apps check the GitHub releases at start and every 4 hours, download the new version in the
  background and install it when Svirka restarts (or from the tray's "Restart to update"). The repo is public for this.
