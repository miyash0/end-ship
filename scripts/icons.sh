#!/bin/sh
# assets/icons/*/icon.svg から各アプリが使う大きさと形式を作る（開発用コンテナで実行する）
#   scripts/dev.sh scripts/icons.sh
set -eu
cd "$(dirname "$0")/.."
tauri=frontend/apps/client/node_modules/.bin/tauri
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

"$tauri" icon assets/icons/end-ship/icon.svg -o "$tmp/end-ship"
for f in 32x32.png 128x128.png 128x128@2x.png icon.png icon.icns icon.ico; do
  cp "$tmp/end-ship/$f" assets/icons/end-ship/
done

"$tauri" icon assets/icons/end-gateway/icon.svg -o "$tmp/end-gateway"
cp "$tmp/end-gateway/icon.ico" assets/icons/end-gateway/
