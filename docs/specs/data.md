# 保存するデータと形式

時刻は UNIX エポックからのミリ秒で保存する（照合結果のキャッシュだけは秒）。

## Gateway

データディレクトリ（[gateway-process.md](gateway-process.md#データディレクトリ)）の中身:

| パス | 中身 |
|---|---|
| `config.toml` | 設定 |
| `gateway.db` | SQLite のデータベース |
| `admin.token` | 管理用トークン（所有者だけが読める。初回に作る） |
| `files/<sha512[0..2]>/<sha512>`（先頭 2 文字のフォルダに分ける） | カスタム MOD と配布ファイルの実体 |
| `cache/jars/<sha512>` | Modrinth から取得した jar |
| `logs/` | ログ |

### `gateway.db`

| テーブル | 主な列 | 意味 |
|---|---|---|
| `servers` | `gateway_id`、`display_name`、`dir`（一意）、`mc_version`、`loader`、`loader_version`、`server_address`、`enabled`、`disabled_message` | 登録 |
| `tokens` | `gateway_id`、`hash`（SHA-256）、`created_at`、`last_used_at`、`revoked_at` | token |
| `entries` | `id`、`gateway_id`、`kind`、`source`、`project_id`、`pinned_version`、`current_sha512`、`requirement`、`policy`、`tags_json`、`comment` | 明示的に追加した項目 |
| `custom_files` | `sha512`、`original_name`、`jar_meta_json`、`stored_path` | カスタム MOD と配布ファイルの実体 |
| `revisions` | `gateway_id`、`revision`、`lock_json`（ロックファイル）、`state`（`written` / `published`） | リビジョン |
| `revision_files` | `gateway_id`、`revision`、`sha512` | リビジョンが参照するカスタムの実体 |
| `installed_files` | `gateway_id`、`path`、`item_id`、`sha512`、`revision` | MC サーバに置いたファイル |
| `ignored_files` | `gateway_id`、`sha512` | 「取り込まない」を選んだ管理外のファイル |

登録を削除すると、その登録の行をほかのテーブルからもまとめて削除する。

## End Ship

データディレクトリの場所は次の順で決める。

1. `--data-dir <path>`
2. 環境変数 `END_SHIP_DATA_DIR`
3. OS のアプリケーションデータの場所の下の `end-ship`

| パス | 中身 |
|---|---|
| `end-ship.db` | SQLite のデータベース |
| `tokens.json` | OS の資格情報ストアが使えないときの token（所有者だけが読める） |
| `prism/` | Prism Launcher と、そのインスタンス（`prism/instances/<instance-id>/`） |
| `cache/` | キャッシュ |
| `logs/` | ログ |

token は、OS の資格情報ストアにサービス名 `end-ship`、アカウント名をプロファイルの key として保存する。

### `end-ship.db`

| テーブル | 主な列 | 意味 |
|---|---|---|
| `profiles` | `key`（ランダムな UUID）、`base_url`（エンドポイント URL）、`gateway_id`、`custom_name`（プレイヤーが付けた名前）、`server_name`（Gateway が付けた名前）、`target_json`、`server_address`、`jvm_args_recommended`、`jvm_args_override`（`NULL` は未設定）、`instance_id` | プロファイル |
| `optional_choices` | `profile_key`、`item_id`、`enabled`、`keep` | 任意 MOD の状態（`enabled` なら有効、`keep` なら無効、どちらも偽なら入れていない） |
| `settings` | `key`、`value` | 設定（表示の言語 `locale`、平文 http の警告を出さない、Gateway から最後に受けた状態など） |

`target_json`・`server_address`・`server_name`・`jvm_args_recommended` は、Gateway に接続できないときの起動と表示に使う。

### インスタンス

```
prism/instances/<instance-id>/
  instance.cfg   mmc-pack.json        # Prism の設定
  minecraft/                          # Minecraft のフォルダ（mods/、config/ など）
  .end-ship/
    state.json                        # 同期の記録
    manifest.json                     # 最後に同期したマニフェスト
    modrinth-lookup.json              # ユーザ MOD の照合結果
    managed/                          # Gateway の MOD（有効と無効）
    user/                             # ユーザ MOD
    base/  incoming/  overwritten/    # 配布ファイルの記録（end-ship-files.md）
```

### `state.json`

| フィールド | 中身 |
|---|---|
| `format_version` | 形式の版 |
| `revision` | 最後に同期したリビジョン（0 は未同期） |
| `managed` | 使う MOD（item_id → ファイル名と sha512） |
| `kept` | 無効にして残している MOD（形は `managed` と同じ） |
| `user` | ユーザ MOD（ファイル名 → sha512、MOD ID、リンクするか、自動で使わない理由、「それでも使う」、自分で無効にしたか） |
| `files` | 配布ファイル（item_id → パス、配り方、置いた中身の sha512、`base/` のパス、プレイヤーが削除したか） |
| `mods_dir` | 前回 `minecraft/mods/` に組み立てたファイル名 |
| `conflicts` | 未解決の設定ファイルの差分（item_id、パス、Gateway の新しい中身の sha512） |

### `modrinth-lookup.json`

jar の sha512 → `{ "checked_at": <unix-seconds>, "version": <modrinth-version | null> }`。`checked_at` は照合した時刻（UNIX 秒）、`version` は Modrinth の版（見つからなければ `null`）
