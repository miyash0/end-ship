# 開発

開発に使うツールチェーン（Rust、Node、pnpm、Tauri の Linux 依存、Playwright の Chromium）は、すべて開発用コンテナに入っています。ホストに必要なのは Docker と docker compose だけです。

```sh
scripts/dev.sh                     # コンテナでシェルを開く
scripts/dev.sh <command>...        # コンテナでコマンドを実行する
scripts/dev.sh --web               # 2 つの Vite を起動する（HMR）
scripts/dev.sh scripts/check.sh    # CI と同じ確認（lint、型、テスト、ビルド、API の型の生成）に加え、画面部品のコントラストとフォーカスの確認
scripts/dev.sh scripts/check.sh ui # 画面部品（@end-ship/ui）のコントラスト・フォーカスの輪・視差効果の確認だけ（Playwright。CI では行わない）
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
- End Ship を配布と同じ形でビルドするときは `tauri build` を使います（`frontend/apps/client/dist` のビルドも行います）。`cargo build --release` は画面を Vite から読もうとする不完全なバイナリになるため、コンパイルエラーにしています
  ```sh
  scripts/dev.sh bash -c 'cd backend/bins/client && ../../../frontend/apps/client/node_modules/.bin/tauri build --no-bundle'
  ```
  成果物は `backend/target/release/end-ship` です（`--no-bundle` を外すと AppImage も `backend/target/release/bundle/appimage/` に作ります）
- 利用者に見せる文は翻訳ファイルに英語と日本語で書きます。バックエンドは `backend/locales/*.json`（1 つのキーに `en` と `ja` を並べる）、フロントエンドは `frontend/packages/i18n/locales/{en,ja}/`。英語の文を正とし、日本語は同じ意味にします（[0010](specs/decisions/0010-languages.md)）
- アイコンは `assets/icons/` に置きます。元画像は `end-ship/icon.svg`（End Ship）と `end-gateway/icon.svg`（管理画面の favicon と Windows の `end-gateway.exe`）で、変えたら `scripts/dev.sh scripts/icons.sh` で各大きさと形式を作り直し、生成物もコミットしてください
- `backend/crates/api` の型を変えたら `cargo xtask gen-types`（`backend/` で）を実行し、生成物もコミットしてください

## 画面の確認（Playwright）

`@playwright/test` は `frontend/` の開発用パッケージに、Chromium は開発用コンテナに入っています。2 つの版は合わせてください（`docker/dev/Dockerfile` の `PLAYWRIGHT_VERSION`）。

Vite とブラウザは同じコンテナで動かします（`scripts/dev.sh --web` は別のコンテナで動くため、そこには届きません）。たとえば End Ship の画面のスクリーンショットは次のように撮ります。

```sh
scripts/dev.sh bash -c 'cd frontend && (pnpm --filter @end-ship/client dev >/dev/null 2>&1 &) && sleep 5 && pnpm exec playwright screenshot http://localhost:5173 shot.png'
```

- 管理画面は `@end-ship/server` と `http://localhost:5174` にします
- End Ship の画面は、Tauri の外（ブラウザ）で開くと、Tauri のコマンドの代わりに `frontend/apps/client/src/mock/ipc.ts` の架空のデータで動きます（`mockIPC`。開発サーバのときだけで、配布のビルドには入りません）。画面に新しいコマンドを足したら、ここにも足してください
