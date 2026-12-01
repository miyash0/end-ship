# Gateway のプロセスと設定

## データディレクトリ

場所は次の順で決める。

1. `--data-dir <path>`
2. 環境変数 `END_SHIP_GATEWAY_DATA_DIR`
3. OS のアプリケーションデータの場所の下の `end-ship-gateway`

中身は [data.md](data.md#gateway) にまとめる。

## 設定（`config.toml`）

| キー | 既定値 | 意味 |
|---|---|---|
| `listen` | `127.0.0.1:25590` | 公開 API の待ち受けアドレス |
| `admin_listen` | `127.0.0.1:25591` | 管理 API と管理画面の待ち受けアドレス |
| `public_url` | 未設定 | 公開 URL。末尾の `/` は除いて保存する。リバースプロキシのサブパスも書ける |
| `locale` | `auto` | CLI と管理画面の言語（`auto`・`ja`・`en`。[cli.md](cli.md#表示の言語)）。管理画面の `auto` はブラウザの言語に従う |

`end-ship-gateway config set <key> <value>` で変える。`public_url` は空の値で未設定に戻る。

### 接続コードとマニフェストに入れるアドレス

次の順で最初に決まったものを使う。

1. `public_url`
2. `serve --listen` で指定したアドレス（その起動の間だけ。`config.toml` は変わらない）
3. `listen`

## 常駐（`serve`）

`end-ship-gateway serve` で公開 API と管理 API を待ち受ける。

- `--listen` / `--admin-listen` で、その起動の間だけ待ち受けアドレスを変える
- 起動時に、次の場合は警告をログに出す
  - 管理 API の待ち受けアドレスがループバック以外
  - `public_url` が未設定で、公開 API の待ち受けアドレスがループバックか全アドレス（`0.0.0.0`、`::`）
- 起動時に、登録ごとに MC サーバのディレクトリからバージョンを検出し、登録の対象バージョンと違えば警告をログに出す
- 起動時に新しいリリースを確認し、あれば管理画面に表示する

## OS のサービスとして登録する（`service`）

`end-ship-gateway service install` は `serve` を常駐させる定義を書き、起動する。

| OS | 登録先 |
|---|---|
| Linux（システム） | `/etc/systemd/system/` の systemd サービス。`--run-as <user>` で動かすユーザを指定し、データディレクトリは `/var/lib/end-ship-gateway` |
| Linux（`--user`） | ユーザの systemd サービス |
| macOS（root） | `/Library/LaunchDaemons/` の LaunchDaemon（`UserName` 付き） |
| macOS（root 以外） | `~/Library/LaunchAgents/` の LaunchAgent |
| Windows | タスク スケジューラのタスク |

- 異常終了したら再起動する
- `--print` は書き込む内容を表示するだけ。`--platform` で別の OS の定義を表示できる
- `service uninstall` で外し、`service status` で状態を表示する

## 管理画面へのログイン

1. `end-ship-gateway gui` が一時トークン付きの URL（`http://127.0.0.1:25591/#t=…`）を表示し、ブラウザで開く（`--no-open` で開かない）
2. 一時トークンは 300 秒有効で、1 回だけセッションに交換できる
3. セッションは cookie（`HttpOnly`、`SameSite=Strict`）で持つ

ログインすると、画面の右上のプルダウンで表示の言語（自動・日本語・English）を選べる。設定は `config.toml` の `locale` に保存する。その右のボタンでカラーテーマを切り替える（[end-ship-ui.md](end-ship-ui.md#カラーテーマ)。ブラウザごとに保存する）。

## 管理 API の受け付け条件

- `Host` ヘッダが `127.0.0.1`、`localhost`、`[::1]`（ポートは任意）の要求だけを受け付ける。それ以外は 403（`forbidden_host`）
- `/admin/api/` の要求は、次のどちらかで認証する
  - `Authorization: Bearer <admin-token>`
  - セッションの cookie。GET と HEAD 以外は `X-End-Ship: 1` ヘッダも必要（無ければ 403 `csrf`）
- 認証に失敗すると 401（`unauthorized`）
- アップロードの上限は 256 MiB
