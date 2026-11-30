# End Ship

Minecraft サーバの MOD 構成を、参加者のクライアントへ配布・同期して起動するためのツールです。

- **End Ship**（`end-ship`）: プレイヤー向けのクライアント
- **End Ship Gateway**（`end-ship-gateway`）: サーバ管理者が MOD 構成を管理し、End Ship に配布する

設計は `docs/superpowers/specs/` を参照してください。

## 開発

開発に使うツールチェーン（Rust、Node、pnpm、Tauri の Linux 依存）は、すべて開発用コンテナに入っています。ホストに必要なのは Docker と docker compose だけです。

```sh
scripts/dev.sh                     # コンテナでシェルを開く
scripts/dev.sh <command>...        # コンテナでコマンドを実行する
scripts/dev.sh --web               # 2 つの Vite を起動する（HMR）
scripts/dev.sh scripts/check.sh    # CI と同じ確認（lint、型、テスト、ビルド、API の型の生成）
```

- `scripts/dev.sh` はホストの UID / GID でコンテナを動かし、作ったファイルの所有者をホストに合わせます（compose を直接使うときは `HOST_UID` / `HOST_GID` を渡してください。bash では `UID` が読み取り専用のため、この名前にしています）
- リポジトリのルートはコンテナの `/work` にマウントされます
- `--web` で開く画面（ファイルの変更が届かない環境、たとえば Docker Desktop では `VITE_POLL=1 scripts/dev.sh --web`）
  - End Ship: http://localhost:5173
  - Gateway の管理画面: http://localhost:5174
- cargo のレジストリと pnpm のストアは名前付きボリュームに置きます
- `pnpm install` はコンテナの中だけで実行してください。`frontend/node_modules` にはコンテナ（Linux）向けのネイティブ依存が入るため、ホストで実行すると入れ替わってしまいます
- ビルド成果物（`backend/target/`、`frontend/**/dist/`）はホストからも参照できます。Mac / Windows のホストではバインドマウントのため、ビルドが Linux より遅くなります
- `end-ship` のビルドには `frontend/apps/client/dist` が必要です。初めて `cargo test` などを実行する前に `pnpm --filter @end-ship/client build`（`frontend/` で）を実行するか、`scripts/check.sh backend` を使ってください
- `backend/crates/api` の型を変えたら `cargo xtask gen-types`（`backend/` で）を実行し、生成物もコミットしてください

## ライセンス

MIT または Apache-2.0 のいずれかを選べます（`LICENSE-MIT`、`LICENSE-APACHE`）。
