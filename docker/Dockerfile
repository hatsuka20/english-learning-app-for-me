# Development toolchain for eitan. Nothing but Docker is required on the host.
# Use it through scripts/dev.sh.
FROM ubuntu:24.04

ARG RUST_VERSION=1.100.1
ARG NODE_VERSION=26.15.0
ARG CARGO_XWIN_VERSION=0.25.0
# Keep in sync with @playwright/test in package.json.
ARG PLAYWRIGHT_VERSION=1.66.0

# Line 2: Tauri's Linux prerequisites. Line 3: Windows cross build. Line 4: headless smoke runs.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ca-certificates curl wget file git xz-utils pkg-config build-essential \
      libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
      nsis lld llvm clang \
      xvfb dbus-x11 xdg-utils \
    && rm -rf /var/lib/apt/lists/*

RUN cd /tmp \
    && curl -fsSLO "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
    && curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/SHASUMS256.txt" \
       | grep " node-v${NODE_VERSION}-linux-x64.tar.xz$" | sha256sum -c - \
    && tar -xJf "node-v${NODE_VERSION}-linux-x64.tar.xz" -C /usr/local --strip-components=1 --no-same-owner \
    && rm "node-v${NODE_VERSION}-linux-x64.tar.xz"

ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs \
    | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal \
        --default-toolchain "${RUST_VERSION}" -c clippy -c rustfmt -t x86_64-pc-windows-msvc
RUN CARGO_HOME=/opt/cargo cargo install --locked "cargo-xwin@${CARGO_XWIN_VERSION}" \
    && rm -rf /opt/cargo/registry

# Chromium for the UI tests, and a Japanese font so that screenshots are readable.
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
RUN apt-get update \
    && npx --yes "playwright@${PLAYWRIGHT_VERSION}" install --with-deps --only-shell chromium \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/* /root/.npm

# /cache is a named volume. It is world-writable because the container runs as the host user's UID.
RUN mkdir -p /cache/home && chmod -R 1777 /cache
ENV HOME=/cache/home CARGO_HOME=/cache/cargo XWIN_CACHE_DIR=/cache/xwin npm_config_cache=/cache/npm
VOLUME /cache
WORKDIR /workspace
