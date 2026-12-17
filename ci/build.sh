#!/bin/sh
# Runs in ci/Dockerfile's image with the repo at /project and the caches at /cache: builds the AppImage and the Windows
# installer and copies them, with their update signatures (.sig), to dist/.
set -eu
export CARGO_TARGET_DIR=/cache/target XWIN_CACHE_DIR=/cache/xwin APPIMAGE_EXTRACT_AND_RUN=1
npm ci --no-audit --no-fund
# the target cache keeps the bundles of earlier versions: without this, dist/ gets the old installer too (2.0.1 did)
rm -rf /cache/target/release/bundle /cache/target/x86_64-pc-windows-msvc/release/bundle
npx tauri build --bundles appimage
npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
rm -rf dist && mkdir dist
cp /cache/target/release/bundle/appimage/*.AppImage* /cache/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe* dist/
ls -la dist
