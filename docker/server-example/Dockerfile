# End Ship Gateway の運用例（公式イメージではない）。
# GitHub Releases から指定した版のバイナリを取り、SHA256SUMS で検証して置く。
#   docker build --build-arg REPO=<owner>/<repo> --build-arg VERSION=0.1.0 -t end-ship-gateway .
FROM debian:bookworm-slim

ARG REPO
ARG VERSION
# itzg/minecraft-server の既定（1000:1000）に合わせる。MC サーバの mods/ に書き込むため
ARG UID=1000
ARG GID=1000

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*

RUN set -eu; \
    test -n "${REPO}" -a -n "${VERSION}" || { echo "REPO and VERSION build args are required" >&2; exit 1; }; \
    case "$(dpkg --print-architecture)" in \
      amd64) arch=x86_64 ;; \
      arm64) arch=aarch64 ;; \
      *) echo "unsupported architecture" >&2; exit 1 ;; \
    esac; \
    name="end-ship-gateway-${VERSION}-linux-${arch}"; \
    base="https://github.com/${REPO}/releases/download/v${VERSION}"; \
    cd /tmp; \
    curl -fsSLO "${base}/${name}"; \
    curl -fsSLO "${base}/SHA256SUMS"; \
    grep " ${name}\$" SHA256SUMS | sha256sum -c -; \
    install -m 0755 "${name}" /usr/local/bin/end-ship-gateway; \
    rm -f "${name}" SHA256SUMS

RUN groupadd -g "${GID}" gateway && useradd -m -u "${UID}" -g "${GID}" gateway \
 && mkdir -p /data && chown gateway:gateway /data
USER gateway
ENV END_SHIP_GATEWAY_DATA_DIR=/data
VOLUME /data

# コンテナの中の 127.0.0.1 はホストから届かないので、0.0.0.0 で待ち受ける。
# 管理 API の公開範囲は compose 側で 127.0.0.1 に絞る
ENTRYPOINT ["end-ship-gateway"]
CMD ["serve", "--listen", "0.0.0.0:25590", "--admin-listen", "0.0.0.0:25591"]
