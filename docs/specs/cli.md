# コマンドライン

## 共通

| 選択肢 | 意味 |
|---|---|
| `--data-dir <path>` | データディレクトリ |
| `--json` | 一覧・状態・プレビューを JSON で出す |
| `-y` / `--yes` | 確認を省く |
| `-q` / `--quiet` | 完了のメッセージを出さない |
| `-v` / `--verbose` | Gateway の `serve` のログを詳しくする（`-vv` でさらに詳しく）。End Ship では受け付けるだけで何も変わらない |
| `-h` / `--help` | ヘルプを表示する。`help <command>` でも表示できる |
| `-V` / `--version` | バージョンを表示する |

| 終了コード | 意味 |
|---|---|
| 0 | 成功 |
| 1 | 失敗 |
| 2 | 引数の誤り |
| 3 | プレイヤーやサーバ管理者の判断が必要で止まった（対話できない端末での確認、未解決の設定ファイルの差分） |

- メッセージとヘルプは、日本語か英語で出す（[表示の言語](#表示の言語)）。ログとエラーコードは英語
- `completions <shell>` でシェル補完を出す。`version` で版と新しい版の知らせを出す

## 表示の言語

`locale <value>` で設定し、値を省くと今の設定と使っている言語を表示する。

| 値 | 言語 |
|---|---|
| `auto`（既定） | 実行環境の言語。`LC_ALL` ＞ `LC_MESSAGES` ＞ `LANG` の順に見て、どれも無ければ OS の設定。日本語なら日本語、それ以外は英語 |
| `ja` | 日本語 |
| `en` | 英語 |

- 値は言語コードだけで書く（`ja-JP` などは受け付けない）
- 保存先: End Ship はデータベースの `settings`（GUI と共有する）、Gateway は `config.toml` の `locale`（`config set locale <value>` でも変えられ、管理画面と共有する）
- ヘルプも翻訳するため、引数を解釈する前に `--data-dir` だけを先に読んで設定を探す
- 英語の文を正とし、日本語は同じ意味にする

## End Ship（`end-ship`）

引数なしで GUI を開く。`<gw>` は表示名・Gateway ID・プロファイルの key で指定し、プロファイルが 1 つなら省ける。

| コマンド | 内容 |
|---|---|
| `gateway add <connection-code>` | 追加する。`--url --id --token-stdin` で個別に指定、`--name` で表示名 |
| `gateway list` | 一覧（表示名、Gateway が付けた名前、Gateway ID、対象バージョン、同期済みのリビジョン、エンドポイント URL）。`--json` には MOD の数も入る |
| `gateway set <gw> --url … --name …` | エンドポイント URL と表示名を変える。どちらかが必要。`--no-verify` で確認を省く |
| `gateway token <gw>` | token を標準入力から読んで差し替える。`--no-verify` で確認を省く |
| `gateway remove <gw>` | プロファイル、インスタンス、token を削除する |
| `status <gw>` | 同期済みのリビジョン、Gateway のリビジョン、構成の変更の数 |
| `sync <gw>` | 同期だけ行う |
| `launch <gw>` | 同期してから起動する。`--offline`、`--no-sync`、`--on-conflict` |
| `diff <gw>` | 未解決の設定ファイルの差分を解決する |
| `optional list <gw>` | 任意 MOD と状態 |
| `optional enable / disable / remove [<gw>] <item>...` | 有効・無効・入れていないにする |
| `usermod list <gw>` | ユーザ MOD と判定 |
| `usermod add / remove [<gw>] <jar>` | ユーザ MOD を追加・削除する |
| `usermod enable / disable [<gw>] <file>` | 自分で無効にした印を外す・付ける |
| `usermod force [<gw>] <file> [--off]` | 「それでも使う」を付ける・外す |
| `mods <gw>` | 必須・任意・ユーザ MOD の一覧（版、状態、依存先、使っている MOD） |
| `jvm show / set / reset <gw> [<args>]` | Java の実行時引数（[jvm-args.md](jvm-args.md)）。`show` は推奨・上書き・実際に書く値と差分、`set` は上書きを保存（`""` で空）、`reset` は上書きを外す。どちらも保存したらインスタンスに書く |
| `open <gw>` | インスタンスのフォルダを開く |
| `doctor` | Prism、OS の資格情報ストア、各 Gateway への接続を確かめる |
| `locale [<value>]` | 表示の言語を表示・変更する |

`<item>` は項目の ID、Modrinth の project ID、項目の名前で指定する。

## Gateway（`end-gateway`）

| コマンド | 内容 |
|---|---|
| `serve` | 常駐する。`--listen`、`--admin-listen` |
| `gui` | 管理画面のログイン URL を出してブラウザで開く。`--no-open` |
| `service install / uninstall / status` | OS のサービスとして登録する（[gateway-process.md](gateway-process.md)） |
| `config show / set <key> <value>` | 設定 |
| `locale [<value>]` | 表示の言語を表示・変更する |
| `list` / `show <ID>` | 登録の一覧・詳細 |
| `register` / `set` / `enable` / `disable` / `unregister` / `detect` / `retarget` | 登録の操作（[gateway-registration.md](gateway-registration.md)） |
| `token rotate / show <ID>` | token |
| `jvm-args show / set <ID> [<args>]` | Java の実行時引数の推奨（[jvm-args.md](jvm-args.md)）。`set` は `end-gateway/jvm-args.txt` に書く（`""` で消す） |
| `mod list / add / upload / remove / set / outdated / update` | MOD（[gateway-mod-config.md](gateway-mod-config.md)） |
| `file list / add / remove` | 配布ファイル |
| `publish <ID>` / `discard <ID>` | 書き込み済みのリビジョンを公開・破棄する |
| `revision list / rollback` | リビジョン |
| `untracked list / import / restore` | 管理外のファイル（[gateway-server-mods.md](gateway-server-mods.md)） |

- `serve`・`service`・`config`・`locale`・`version`・`completions` 以外のコマンド（`gui` を含む）は、動いている `serve` の管理 API を通して操作する。`serve` が動いていなければエラーにする
- `config` と `locale` の変更は、`serve` が動いていれば管理 API を通し、動いていなければ設定ファイルを直接読み書きする。`listen` と `admin_listen` の変更は、`serve` を起動し直すと使われる
- 構成を変えるコマンドは、プレビューを出して確認を求める。`--write-only` で公開せずに書き込みだけ行う
