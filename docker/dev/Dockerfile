# End Ship 開発用コンテナ（Rust + Node + Tauri の Linux 依存）
FROM rust:1.91.0-bookworm

ARG UID=1000
ARG GID=1000
ARG NODE_MAJOR=22

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl gnupg \
 && mkdir -p /etc/apt/keyrings \
 && curl -fsSL https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key | gpg --dearmor -o /etc/apt/keyrings/nodesource.gpg \
 && echo "deb [signed-by=/etc/apt/keyrings/nodesource.gpg] https://deb.nodesource.com/node_${NODE_MAJOR}.x nodistro main" > /etc/apt/sources.list.d/nodesource.list \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
      nodejs \
      libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libxdo-dev \
      build-essential file wget musl-tools \
 && rm -rf /var/lib/apt/lists/*

RUN corepack enable

# frontend/package.json の @playwright/test と同じ版にする
ARG PLAYWRIGHT_VERSION=1.65.1
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
RUN npx -y playwright@${PLAYWRIGHT_VERSION} install --with-deps chromium \
 && rm -rf /var/lib/apt/lists/* /root/.npm \
 && chmod -R a+rX /ms-playwright

RUN groupadd -g ${GID} dev || true \
 && useradd -m -u ${UID} -g ${GID} -s /bin/bash dev \
 && mkdir -p /work && chown ${UID}:${GID} /work

ENV CARGO_HOME=/home/dev/.cargo \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_TARGET_DIR=/work/backend/target \
    COREPACK_HOME=/home/dev/.cache/corepack \
    COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    PATH=/home/dev/.cargo/bin:/usr/local/cargo/bin:$PATH

RUN rustup component add rustfmt clippy \
 && rustup target add x86_64-unknown-linux-musl \
 && chmod -R a+w /usr/local/rustup

USER dev
RUN mkdir -p /home/dev/.cargo/registry /home/dev/.local/share/pnpm
WORKDIR /work
