# Docker での運用例

`itzg/minecraft-server` で動かしている MC サーバの横に End Ship Gateway を置く例です。公式のイメージではありません。

## 使い方

1. `REPO`（このリポジトリの `owner/repo`）と `VERSION` を指定して起動する

   ```sh
   REPO=<owner>/<repo> VERSION=0.1.0 docker compose up -d
   ```

2. 公開 URL を設定する（接続コードに入ります。設定しないと、接続コードはコンテナの待ち受けアドレスを指してしまいます）

   ```sh
   docker compose exec gateway end-ship-gateway config set public_url https://mc.example.com/endship
   ```

3. MC サーバの初回の起動が終わってから（`libraries/` ができてから）、サーバを登録する。MC サーバのデータは Gateway のコンテナの `/server` に見えています

   ```sh
   docker compose exec gateway end-ship-gateway register survival --dir /server --name "Survival"
   ```

   表示された接続コードを参加者に共有します。バージョンを検出できないときは `--mc 1.21.1 --loader fabric --loader-version <version>` を付けます。

4. 管理画面を開く

   ```sh
   docker compose exec gateway end-ship-gateway gui --no-open
   ```

   表示された `http://127.0.0.1:25591/#t=…` をホストのブラウザで開きます。

## 注意

- itzg の MOD 同期機能（`MODRINTH_PROJECTS`、`CURSEFORGE_FILES`、`REMOVE_OLD_MODS` など）は Gateway と競合するので使わないでください。
- Gateway と MC サーバは同じ UID / GID（itzg の既定は 1000）で動かします。違うと `mods/` に書き込めません。
- 管理画面のポートは `127.0.0.1:25591:25591` の形で、ホストのループバックにだけ公開します。
- MOD の変更は、MC サーバの再起動後に有効になります（`docker compose restart minecraft`）。
