# End Ship

Minecraft サーバの MOD 構成を、参加者のクライアントへ配布・同期して起動するためのツールです。

- **End Ship**（`end-ship`）: プレイヤー向けのクライアント
- **End Ship Gateway**（`end-ship-gateway`）: サーバ管理者が MOD 構成を管理し、End Ship に配布する

設計は `docs/superpowers/specs/` を参照してください。

## 開発

開発に使うツールチェーン（Rust、Node、pnpm、Tauri の Linux 依存）は、すべて開発用コンテナに入っています。ホストに必要なのは Docker と docker compose だけです。

```sh
# コンテナでシェルを開く（ホストの UID / GID で動かし、作ったファイルの所有者をホストに合わせる）
UID=$(id -u) GID=$(id -g) docker compose -f docker/dev/compose.yaml run --rm dev bash
```

- リポジトリのルートはコンテナの `/work` にマウントされます
- 画面を開発するときは `UID=$(id -u) GID=$(id -g) docker compose -f docker/dev/compose.yaml up web` で 2 つの Vite を起動し、ホストのブラウザで開きます（HMR が効きます）
  - End Ship: http://localhost:5173
  - Gateway の管理画面: http://localhost:5174
  - ファイルの変更が届かない環境（Docker Desktop など）では `VITE_POLL=1` を付けて起動します
- cargo のレジストリと pnpm のストアは名前付きボリュームに置きます
- `pnpm install` はコンテナの中だけで実行してください。`frontend/node_modules` にはコンテナ（Linux）向けのネイティブ依存が入るため、ホストで実行すると入れ替わってしまいます
- ビルド成果物（`backend/target/`、`frontend/**/dist/`）はホストからも参照できます

## ライセンス

MIT または Apache-2.0 のいずれかを選べます（`LICENSE-MIT`、`LICENSE-APACHE`）。
