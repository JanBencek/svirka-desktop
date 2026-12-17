# Svirka Desktop

Tauri 2 (Rust) since 2.0.0; 1.x was Electron. See README.md for the parts and the release steps.

## Git, CI and releases

- CI is Forgejo Actions (`.forgejo/workflows/build.yml`). GitHub only gets the push mirror.
  - The Windows installer (cross-compiled with cargo-xwin) and the AppImage build on the main PC runner, in
    `ci/Dockerfile`'s image (`ci/build.sh`).
  - The macOS app builds on the MacBook runner (label `macos`), only for a `v*` tag or a manual run.
- Never build on the homelab. For a test build, run `ci/build.sh` in that image on the main PC (`mainpc-run`).
- A `v*` tag publishes the release on git.bencit.com. The apps update from `releases/download/latest/latest.json`
  (Tauri updater, signed with the `TAURI_SIGNING_PRIVATE_KEY` secret; copy in `~/.tauri/svirka-desktop.key`).
- Bridges to delete after about a week (from 2026-12-17): the GitHub release step (for installs of 1.9.0 and older),
  and later `latest.yml` / `latest-linux.yml` in `ci/release.mjs` (for Electron installs).
- Uploads over 100 MB to git.bencit.com go over Tailscale (`curl --resolve git.bencit.com:443:100.112.41.121`), because
  Cloudflare refuses them.
