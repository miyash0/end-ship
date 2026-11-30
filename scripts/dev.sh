#!/bin/sh
# 開発用コンテナでコマンドを実行する。ホストの UID / GID で動かし、作ったファイルの所有者をホストに合わせる
#   scripts/dev.sh                 シェルを開く
#   scripts/dev.sh <command>...    コマンドを実行する
#   scripts/dev.sh --web           2 つの Vite を起動する（HMR）
# bash では UID が読み取り専用の変数なので、HOST_UID / HOST_GID という名前で compose に渡す
set -eu
cd "$(dirname "$0")/.."
: "${HOST_UID:=$(id -u)}"
: "${HOST_GID:=$(id -g)}"
export HOST_UID HOST_GID
compose="docker compose -f docker/dev/compose.yaml"
if [ "${1:-}" = "--web" ]; then
  shift
  exec $compose up --build web "$@"
fi
if [ $# -eq 0 ]; then
  set -- bash
fi
exec $compose run --rm --build dev "$@"
