#!/bin/sh
# CI と同じ確認を行う。CI（.github/workflows/ci.yml）もこのスクリプトを呼ぶ
#   scripts/check.sh frontend   lint、型、テスト、ビルド
#   scripts/check.sh backend    fmt、clippy、テスト、Gateway の静的リンクのビルド
#   scripts/check.sh types      API の型を生成し、コミット済みのものと一致するか確かめる
#   scripts/check.sh ui         @end-ship/ui のコントラストとフォーカスを実ブラウザで確かめる（Chromium が要る。CI では行わない）
#   scripts/check.sh all        すべて（手元では scripts/dev.sh scripts/check.sh all）
set -eu
cd "$(dirname "$0")/.."

frontend() {
  (cd frontend && pnpm install --frozen-lockfile && pnpm lint && pnpm typecheck && pnpm test && pnpm build)
}

backend() {
  # end-ship のビルド（tauri::generate_context!）には frontend/apps/client/dist が、
  # end-gateway には管理画面の frontend/apps/server/dist が必要
  (cd frontend && pnpm install --frozen-lockfile && pnpm --filter @end-ship/client --filter @end-ship/server build)
  (cd backend \
    && cargo fmt --check \
    && cargo clippy --workspace --all-targets -- -D warnings \
    && cargo test --workspace \
    && cargo build -p es-server-bin --release --target x86_64-unknown-linux-musl)
}

types() {
  (cd backend && cargo xtask gen-types)
  if ! git diff --exit-code -- frontend/packages/api-types \
    || [ -n "$(git status --porcelain -- frontend/packages/api-types)" ]; then
    echo "error: generated API types are out of date; run 'cargo xtask gen-types' in backend/ and commit the result" >&2
    exit 1
  fi
}

ui() {
  node scripts/ui-check.mjs
}

case "${1:-all}" in
  frontend) frontend ;;
  backend) backend ;;
  types) types ;;
  ui) ui ;;
  all) frontend && backend && types && ui ;;
  *) echo "usage: scripts/check.sh [frontend|backend|types|ui|all]" >&2; exit 2 ;;
esac
