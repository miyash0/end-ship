# End Ship

[![CI](https://github.com/miyash0/end-ship/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/miyash0/end-ship/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/miyash0/end-ship?include_prereleases&label=release)](https://github.com/miyash0/end-ship/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#ライセンス)

MOD 入りの Minecraft サーバに、**接続コードを貼って起動ボタンを押すだけ**で参加できるようにするツールです。

サーバ管理者が決めた MOD 構成（MOD・バージョン・設定ファイル）を、参加者の Minecraft へ自動で配って揃えます。参加者が MOD を探したり、バージョンを合わせたり、`mods/` フォルダを手で直したりする必要はありません。

| | 使う人 | やること |
|---|---|---|
| **End Ship** | プレイヤー | 接続コードを貼って、起動ボタンを押す |
| **End Ship Gateway** | サーバ管理者 | MC サーバの横で動かし、MOD 構成を管理して配る |

- 対応 OS: Windows 11 / macOS / Linux
- 対応 Loader: Fabric / Quilt / Forge / NeoForge
- ゲームの起動・Microsoft アカウントのログイン・Java の用意は [Prism Launcher](https://prismlauncher.org/) に任せます（初回に End Ship が自動で取得します）

---

## プレイヤー向け

### はじめかた（5 分くらい）

1. [Releases](https://github.com/miyash0/end-ship/releases) から自分の OS のファイルを取得する
   - Windows: `end-ship-<版>-windows-x86_64.exe`
   - Mac: `end-ship-<版>-macos-universal.app.zip`（展開して `End Ship.app` を「アプリケーション」へ）
   - Linux: `end-ship-<版>-linux-x86_64.AppImage`
2. End Ship を起動する（初回の警告は[下の手順](#初回起動の警告)で開けます）
3. 右上の **＋（Gateway を追加）** を押し、サーバ管理者から受け取った接続コード（`endship://…`）を貼り付ける
4. 一覧の **▶（起動）** を押す
   - 任意 MOD（入れなくても参加できる MOD）があれば、使うものを選ぶ画面が出ます
   - ダウンロードする量を確かめてから起動します
   - 初回だけ Prism Launcher の画面が開くので、Microsoft アカウントでログインしてください

2 回目からは ▶ を押すだけです。サーバ側で MOD が変わっていれば、起動の前に自動で揃えます。

### 初回起動の警告

End Ship はコード署名をしていないため、初回だけ OS の警告が出ます。

- **Windows**: 「Windows によって PC が保護されました」→「詳細情報」→「実行」
- **Mac**: 「開発元を検証できません」→ Finder で `End Ship.app` を右クリック →「開く」
- **Linux**: `chmod +x end-ship-*.AppImage` してから実行

### よく使う操作

一覧の各行のボタンから開きます。

- **MOD の数（必須・任意・ユーザ）を押す** → MOD インスペクタ
  - MOD ごとのバージョンと依存関係を確かめられます
  - 任意 MOD のインストール・無効化・削除。無効にした MOD はファイルを残すので、有効に戻すときにダウンロードし直しません
  - **ユーザ MOD**（サーバとは別に自分で入れたい MOD）の追加・無効化・削除
  - 数に `*` が付いていたら、次の起動で反映される変更があります
- **⚙（Gateway の設定）** → 表示名、エンドポイント URL、token の変更、Gateway の削除
  - サーバのアドレスが変わったと言われたら、ここでエンドポイント URL を直します（接続コードの貼り直しは要りません）
- **ⓘ（サーバの情報）** → Minecraft のバージョン、Loader、サーバのアドレス（コピーできます）
- **📁** → インスタンスのフォルダを開く

### 困ったとき

| 表示 | どうする |
|---|---|
| 「接続できません」 | Gateway が止まっているか、アドレスが変わった可能性があります。サーバ管理者に確認し、アドレスが変わっていれば ⚙ で直します。▶ を押すと、前回同期した状態のまま起動することもできます |
| 「接続できません（token が無効か、削除されました）」 | サーバ管理者が token を作り直したか、サーバの登録を消しました。新しい接続コードか token をもらい、⚙ の token 欄に貼ります |
| 「End Ship x.y.z 以降が必要です」 | [Releases](https://github.com/miyash0/end-ship/releases) から新しい End Ship を取得します。新しい版があるときは一覧の上にも表示されます |
| 「無効 · …」 | サーバ管理者が配布を止めています（メンテナンスなど）。表示されたメッセージを確認してください |
| 「設定ファイルが更新されました」 | 自分で変えた設定ファイルを、サーバも変えました。変更箇所ごとに「自分」と「Gateway」のどちらを使うか選びます |
| ユーザ MOD が「重複のため不使用」 | サーバの MOD と同じ MOD です。「それでも使う」で使えます |

コマンドラインでも同じ操作ができます（`end-ship gateway add <接続コード>`、`end-ship launch`、`end-ship --help`）。

---

## サーバ管理者向け

End Ship Gateway は、MC サーバと同じ機械で動かす小さな常駐プログラムです。MOD を追加すると依存関係を自動で解決し、サーバの `mods/` に置き、参加者に配る構成を作ります。

### はじめかた（15 分くらい）

1. [Releases](https://github.com/miyash0/end-ship/releases) から `end-ship-gateway-<版>-<os>-<arch>` を取得し、`SHA256SUMS` で確かめる。MC サーバと同じ機械に置き、MC サーバと同じユーザで動かします
2. 公開 URL（参加者の End Ship から見えるアドレス）を設定して起動する

   ```sh
   end-ship-gateway config set public_url https://mc.example.com/endship
   end-ship-gateway serve
   ```

3. サーバを登録する（MC と Loader のバージョンはサーバのフォルダから検出します）

   ```sh
   end-ship-gateway register survival --dir /srv/minecraft/survival --name "みんなのサバイバル"
   ```

   表示された接続コード（`endship://…`）を参加者に渡します。**接続コードは 1 度しか表示されません。** なくしたら `end-ship-gateway token rotate survival` で作り直します（古い token は使えなくなります）。

4. MOD を追加する

   ```sh
   end-ship-gateway mod add survival sodium lithium                                  # 必須 MOD（Modrinth の slug / URL / ID）
   end-ship-gateway mod add survival https://modrinth.com/mod/xaeros-minimap --optional  # 任意 MOD
   end-ship-gateway mod upload survival ./my-mod.jar                                 # Modrinth に無い MOD
   end-ship-gateway untracked import survival                                        # すでに mods/ にある MOD を取り込む
   end-ship-gateway file add survival ./xaerominimap.txt --as config/xaerominimap.txt --policy once  # 設定ファイルを配る
   ```

   MOD の変更は、MC サーバを再起動すると有効になります。

### 管理画面で操作する

```sh
end-ship-gateway gui
```

表示された URL をブラウザで開きます（5 分以内に 1 度だけ使えます）。別の機械からは `ssh -L 25591:127.0.0.1:25591 <サーバ>` で転送してから開きます。MOD の追加・更新・削除、配布の停止、token の作り直しができます。

### インターネットに公開する

Gateway は既定で `127.0.0.1:25590`（参加者向け）と `127.0.0.1:25591`（管理画面）で待ち受けます。参加者向けのほうだけを、次のどれかで外に出してください。

- リバースプロキシ（nginx / Apache / Caddy）で HTTPS にする（おすすめ）
- Tailscale Serve / Funnel
- ポート開放（`--listen 0.0.0.0:25590`）

Gateway 自体は通信を暗号化しません。HTTP のまま公開すると token が経路上で読めるので、できるだけ HTTPS にしてください。**管理画面（25591）は外に出さないでください。**

公開のしかたを変えてアドレスが変わったら、`public_url` を直して参加者に新しいアドレスを伝えます。参加者は End Ship の ⚙ からアドレスだけ直せます（token の作り直しは要りません）。

### 常駐させる

```sh
sudo end-ship-gateway service install --run-as <MC サーバのユーザ>
```

Linux は systemd、Mac は LaunchDaemon、Windows はタスク スケジューラに登録します。Linux のシステムのサービスはデータを `/var/lib/end-ship-gateway` に置くので、以降のコマンドは `sudo -u <ユーザ> end-ship-gateway --data-dir /var/lib/end-ship-gateway …` の形で実行します。ユーザのサービスにするときは `end-ship-gateway service install --user`（`loginctl enable-linger $USER` も実行）。

### Docker で動かしている場合

`itzg/minecraft-server` の横に Gateway を置く例を [`docker/server-example/`](docker/server-example/) に用意しています。

---

## ライセンス

MIT または Apache-2.0 のいずれかを選べます（[`LICENSE-MIT`](LICENSE-MIT)、[`LICENSE-APACHE`](LICENSE-APACHE)）。

Prism Launcher は GPL-3.0 で配布されている別のソフトウェアです（ソース: https://github.com/PrismLauncher/PrismLauncher）。End Ship は Prism を同梱せず、初回に取得して別のプロセスとして起動します。

## 開発に参加する

ビルドとテストの方法は [`docs/development.md`](docs/development.md) を参照してください。
