# <img src="assets/icons/end-ship/icon.svg" width="40" alt="" align="top"> End Ship

[![CI](https://github.com/miyash0/end-ship/actions/workflows/ci.yml/badge.svg?branch=stage)](https://github.com/miyash0/end-ship/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/miyash0/end-ship?include_prereleases&label=release)](https://github.com/miyash0/end-ship/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#ライセンス)

MOD 入りの Minecraft サーバに、**接続コードを貼って起動ボタンを押すだけ**で参加できるようにするツールです。MOD とその設定は、サーバ管理者が決めた構成に自動で揃います。

- **End Ship**: プレイヤーが使うアプリ。接続コードを貼って起動すると、MOD を揃えてから Minecraft を起動する
- **End Gateway**: サーバ管理者が MC サーバと同じマシンで動かす。MOD の構成を管理し、End Ship に配る

```mermaid
flowchart LR
    Admin(["サーバ管理者"])
    Player(["プレイヤー"])
    subgraph Host["MC サーバのマシン"]
        GW["End Gateway"]
        MC["MC サーバ"]
    end
    subgraph PC["プレイヤーの PC"]
        ES["End Ship"]
        Game["Minecraft<br/>（Prism Launcher で起動）"]
    end
    Admin -->|MOD を追加| GW
    GW -->|mods/ に書き込む| MC
    Admin -.->|接続コードを渡す| Player
    Player -->|接続コードを貼る・▶| ES
    ES -->|MOD の構成を取得| GW
    ES -->|MOD を揃えて起動| Game
    Game -->|接続| MC
```

- 対応 OS: Windows 11 / macOS / Linux
- 対応 Loader: Fabric / Quilt / Forge / NeoForge
- MOD の取得元: Modrinth、アップロードした jar

## プレイヤー（5 分）

1. [Releases](https://github.com/miyash0/end-ship/releases) から自分の OS のファイルを取得する
   - Windows: `end-ship-<version>-windows-x86_64.exe`
   - Mac: `end-ship-<version>-macos-universal.app.zip`
   - Linux: `end-ship-<version>-linux-x86_64.AppImage`
2. 起動する。初回だけ OS の警告が出るので、次の操作で開く
   - Windows: 「詳細情報」→「実行」
   - Mac: Finder で右クリック →「開く」
   - Linux: `chmod +x end-ship-*.AppImage`

3. **＋** を押し、サーバ管理者から受け取った接続コード（`endship://…`）を貼る
4. **⟳** を押して、サーバの MOD を揃える。確認が出たら「同期」を押す
5. **▶** を押す。初回だけ Prism Launcher が開くので、Microsoft アカウントでログインする

2 回目からは ▶ だけです。サーバの MOD が変わっていると、状態に印が付き、⟳ が目立ちます。▶ を押すと、「同期して起動」か「このまま起動」を選べます。

### 困ったとき

- **「接続できません」**: サーバ管理者に確認する。アドレスが変わっていたら ⚙ でエンドポイント URL を直す
- **「token が無効か、削除されました」**: 新しい token をもらい、⚙ の token 欄に貼る
- **任意 MOD やユーザ MOD（自分で入れる MOD）を使いたい**: 一覧の MOD の数を押す

### コマンドラインで使う

GUI と同じ操作をコマンドでもできます（引数なしで実行すると GUI が開きます）。

| コマンド | 内容 |
|---|---|
| `end-ship gateway add 'endship://…'` | Gateway を追加する |
| `end-ship launch` | 同期して起動する（Gateway が複数なら名前を付ける） |
| `end-ship optional enable "Xaero's Minimap"` | 任意 MOD を有効にする（名前で指定） |
| `end-ship usermod add ./my-mod.jar` | ユーザ MOD を追加する |
| `end-ship --help` | すべてのコマンド |

コマンドの一覧と終了コードは [`docs/specs/cli.md`](docs/specs/cli.md) にあります。

## サーバ管理者（15 分）

1. [Releases](https://github.com/miyash0/end-ship/releases) から `end-gateway-…` を取得し、MC サーバと同じマシンに置く（MC サーバと同じユーザで動かす）
2. 公開 URL（End Ship から見えるアドレス）を設定して起動する

   ```sh
   end-gateway config set public_url https://mc.example.com/endship
   end-gateway serve
   ```

3. サーバを登録し、表示された接続コードをプレイヤーに渡す（**1 度しか表示されません**。なくしたら `end-gateway token rotate survival` で作り直す）

   ```sh
   end-gateway register survival --dir /srv/minecraft/survival --name "Survival"
   ```

4. MOD を追加し、MC サーバを再起動する

   | コマンド | 内容 |
   |---|---|
   | `end-gateway mod add survival sodium lithium` | 必須 MOD を追加する（Modrinth の slug・URL・ID） |
   | `end-gateway mod add survival xaeros-minimap --optional` | 任意 MOD を追加する |
   | `end-gateway mod upload survival ./my-mod.jar` | Modrinth に無い MOD を追加する |

5. 公開 API を外に出す

   | ポート | 用途 | 公開 |
   |---|---|---|
   | `127.0.0.1:25590` | 公開 API（End Ship が接続する） | 任意の方法で公開する（例: リバースプロキシ（HTTPS）、Tailscale Serve / Funnel、ポート開放） |
   | `127.0.0.1:25591` | 管理画面 | **公開しない** |

6. 常駐させる: `sudo end-gateway service install --run-as <minecraft-user>`

- 画面で操作する: `end-gateway gui` の URL をブラウザで開く
- すべてのコマンド: `end-gateway --help`
- Docker で動かす: [`docker/server-example/`](docker/server-example/)

### 0.1 から上げるとき

0.2 で名前が End Ship Gateway（`end-ship-gateway`）から End Gateway（`end-gateway`）に変わり、サービス名、データディレクトリ、環境変数の名前もあわせて変わりました。次の順に移してください。

1. 常駐させているなら、古い実行ファイルで止めて外す: `sudo end-ship-gateway service uninstall`（入れたときに `sudo` を付けなかったなら外す）
2. データディレクトリの名前を変える

   | 場所 | 古い名前 | 新しい名前 |
   |---|---|---|
   | Linux のシステムのサービス | `/var/lib/end-ship-gateway` | `/var/lib/end-gateway` |
   | それ以外 | OS のアプリケーションデータの場所の下の `end-ship-gateway`（Linux では `~/.local/share/end-ship-gateway`） | 同じ場所の下の `end-gateway` |

3. 環境変数 `END_SHIP_GATEWAY_DATA_DIR` を使っているなら、`END_GATEWAY_DATA_DIR` に変える
4. 新しい実行ファイルで常駐させ直す: `sudo end-gateway service install --run-as <minecraft-user>`

## ライセンス

MIT または Apache-2.0（[`LICENSE-MIT`](LICENSE-MIT)、[`LICENSE-APACHE`](LICENSE-APACHE)）。Prism Launcher（GPL-3.0）は同梱せず、初回に取得して別のプロセスとして起動します。

仕様は [`docs/specs/`](docs/specs/)、開発については [`docs/development.md`](docs/development.md) を参照してください。
