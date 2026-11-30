#!/bin/sh
# タグ（v0.1.0）と backend/Cargo.toml の workspace.package.version が一致するか確かめる
#   scripts/check-version.sh v0.1.0
set -eu
cd "$(dirname "$0")/.."
tag="${1:?usage: scripts/check-version.sh <tag>}"
want="${tag#v}"
have=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' backend/Cargo.toml)
if [ "$want" != "$have" ]; then
  echo "error: tag $tag does not match backend/Cargo.toml version $have" >&2
  exit 1
fi
echo "$have"
