# Svirka Desktop

## Git, CI and releases

- CI is Forgejo Actions (`.forgejo/workflows/build.yml`), since 2026-12-16. GitHub only gets the push mirror.
  - The Windows installer and the AppImage build on the main PC runner, in Docker with Wine.
  - The macOS .dmg builds on the MacBook runner (label `macos`), only for a `v*` tag or a manual run.
- A `v*` tag publishes the release on git.bencit.com (since 1.9.1, 2026-12-17). The apps update from
  `releases/download/latest` (electron-updater generic provider). The Mac app does not update itself (ad-hoc signed).
- A bridge step still also publishes on GitHub (secret GH_RELEASE_TOKEN) for installs of 1.9.0 and older, which look
  there. Delete it after about a week (from 2026-12-17).
- Uploads over 100 MB to git.bencit.com go over Tailscale (`curl --resolve git.bencit.com:443:100.112.41.121`), because
  Cloudflare refuses them.
- The Windows screenshot workflow stays on GitHub (`.github/workflows/screenshot.yml`), started by hand: it needs real
  Windows.
- Measured run time on GitHub, before the move (successful runs, median, with p90 in brackets): build 2.5 minutes (3).
