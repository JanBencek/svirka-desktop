# The build image for the Linux AppImage and the Windows installer (cross-compiled: cargo-xwin and NSIS), for
# .forgejo/workflows/build.yml. The runner's Docker keeps the built image, so only a change here rebuilds it.
FROM rust:1-trixie
RUN apt-get update \
 && apt-get install -y --no-install-recommends libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev \
    librsvg2-dev file nsis lld llvm clang nodejs npm \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-msvc \
 && cargo install --locked cargo-xwin
