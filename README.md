# End Ship

Minecraft サーバの MOD 構成を、参加者のクライアントへ配布・同期して起動するためのツールです。

- **End Ship**（`end-ship`）: プレイヤー向けのクライアント
- **End Ship Gateway**（`end-ship-gateway`）: サーバ管理者が MOD 構成を管理し、End Ship に配布する

設計は `docs/superpowers/specs/` を参照してください。

## 使い方

### サーバ管理者（End Ship Gateway）

1. GitHub Releases から `end-ship-gateway-<version>-<os>-<arch>` を取得し、`SHA256SUMS` で確かめる。MC サーバと同じ機械に置き、MC サーバと同じユーザで動かす
2. 公開 URL を設定して起動する（公開 URL は End Ship から見えるアドレス。リバースプロキシのサブパスも書ける）

   ```sh
   end-ship-gateway config set public_url https://mc.example.com/endship
   end-ship-gateway serve
   ```

   公開 API は既定で `127.0.0.1:25590`、管理画面は `127.0.0.1:25591` で待ち受けます。公開 API は、リバースプロキシ・Tailscale Serve / Funnel・ポート開放などで外に出してください（Gateway は通信を暗号化しません）。常駐させるには `sudo end-ship-gateway service install --run-as <MC サーバのユーザ>` を使います（Linux は systemd、Mac は LaunchDaemon、Windows はタスク スケジューラ）。Linux のシステムのサービスはデータを `/var/lib/end-ship-gateway` に置くので、以降の CLI は `sudo -u <ユーザ> end-ship-gateway --data-dir /var/lib/end-ship-gateway …` の形で実行します。ユーザのサービスにするときは `end-ship-gateway service install --user`（`loginctl enable-linger $USER` も実行）
3. サーバを登録する。MC と Loader のバージョンはサーバのディレクトリから検出します

   ```sh
   end-ship-gateway register survival --dir /srv/minecraft/survival --name "みんなのサバイバル"
   ```

   表示された接続コード（`endship://…`）を参加者に共有します。接続コードは 1 度しか表示しません。作り直すときは `end-ship-gateway token rotate survival`
4. MOD を追加する（依存関係は自動で解決します。変更はサーバの次回の再起動から有効です）

   ```sh
   end-ship-gateway mod add survival sodium lithium                 # 必須
   end-ship-gateway mod add survival https://modrinth.com/mod/xaeros-minimap --optional
   end-ship-gateway mod upload survival ./my-plugin.jar            # Modrinth に無い MOD
   end-ship-gateway untracked import survival                       # 既に mods/ にある MOD を取り込む
   end-ship-gateway file add survival ./xaerominimap.txt --as config/xaerominimap.txt --policy once
   ```

5. 画面で操作するときは `end-ship-gateway gui` で表示される URL をブラウザで開きます（5 分以内に 1 度だけ使えます。別の機械からは `ssh -L 25591:127.0.0.1:25591` で転送してください）

Docker で MC サーバを動かしている場合は `docker/server-example/` を参照してください。

### プレイヤー（End Ship）

1. GitHub Releases から End Ship を取得する（Windows: `.exe`、Mac: `.app.zip`、Linux: `.AppImage`）
2. 起動して「Gateway を追加」に接続コードを貼り付ける
3. 再生ボタンで起動する。初回は Prism Launcher が自動で取得され、Prism の画面で Microsoft アカウントにログインします

CLI でも同じことができます（`end-ship gateway add <接続コード>`、`end-ship launch`）。

### 初回起動の警告（署名していないため）

- **Mac**: 「開発元を検証できません」と出たら、Finder で `End Ship.app` を右クリックして「開く」を選ぶ。または `xattr -d com.apple.quarantine "End Ship.app"`
- **Windows**: 「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」
- **Linux**: `chmod +x end-ship-*.AppImage` してから実行する

Prism Launcher は GPL-3.0 で配布されている別のソフトウェアです（ソース: https://github.com/PrismLauncher/PrismLauncher）。End Ship は Prism を同梱せず、初回に取得して別のプロセスとして起動します。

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
- End Ship を配布と同じ形でビルドするときは `tauri build` を使います（`frontend/apps/client/dist` のビルドも行います）。`cargo build --release` は画面を Vite から読もうとする不完全なバイナリになるため、コンパイルエラーにしています
  ```sh
  scripts/dev.sh bash -c 'cd backend/bins/client && ../../../frontend/apps/client/node_modules/.bin/tauri build --no-bundle'
  ```
  成果物は `backend/target/release/end-ship` です（`--no-bundle` を外すと AppImage も `backend/target/release/bundle/appimage/` に作ります）
- `backend/crates/api` の型を変えたら `cargo xtask gen-types`（`backend/` で）を実行し、生成物もコミットしてください

## ライセンス

MIT または Apache-2.0 のいずれかを選べます（`LICENSE-MIT`、`LICENSE-APACHE`）。
