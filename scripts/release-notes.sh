#!/bin/sh
# リリースノートを標準出力に書く。直前のタグから指定の版（既定は HEAD）までの、stage へのマージコミットの件名
# 「Merge <branch> into stage (v0.2.0: パッチノート)」のパッチノートを集める
#   scripts/release-notes.sh [<rev>]
set -eu
rev="${1:-HEAD}"
prev=$(git describe --tags --abbrev=0 --match 'v*' "$rev^" 2>/dev/null || true)
range="${prev:+$prev..}$rev"
git log --merges --reverse --format=%s "$range" \
  | sed -n 's/^Merge .* into stage (v[0-9][^:]*: \(.*\))$/- \1/p' \
  | awk '!seen[$0]++'
if [ -n "$prev" ] && [ -n "${GITHUB_REPOSITORY:-}" ]; then
  printf '\n**Full Changelog**: https://github.com/%s/compare/%s...%s\n' "$GITHUB_REPOSITORY" "$prev" "$rev"
fi
