# サーバの登録

## 登録する

`end-gateway register <gateway-id> --dir <server-dir>`（管理画面では「サーバの登録」。[gateway-ui.md](gateway-ui.md#サーバの登録)）

| 入力 | 必須 | 意味 |
|---|---|---|
| Gateway ID | はい | [用語](glossary.md) の規則に従う |
| `--dir` | はい | MC サーバのディレクトリ（存在する絶対パス） |
| `--name` | いいえ | 表示名 |
| `--server-address` | いいえ | MC サーバのアドレス。End Ship は起動時にこのアドレスへ接続する |
| `--mc` `--loader` `--loader-version` | いいえ | 対象バージョン。省略するとディレクトリから検出する |

- 登録すると token を 1 つ作り、接続コードを 1 度だけ返す
- 受け付けない場合

  | エラー | 条件 |
  |---|---|
  | `invalid_gateway_id` | Gateway ID が規則に合わない |
  | `gateway_exists` | 同じ Gateway ID が登録済み |
  | `invalid_dir` | ディレクトリが存在しないか、絶対パスでない |
  | `dir_in_use` | 同じディレクトリが別の登録で使われている |
  | `target_unknown` | 対象バージョンを省略し、検出もできなかった |

## バージョンの検出

`end-gateway detect <ID>`、または登録時に対象バージョンを省略したときに行う。MC サーバのディレクトリの `libraries/` を調べる。

| 調べる場所 | 分かるもの |
|---|---|
| `libraries/net/neoforged/neoforge/<version>` | NeoForge と版。MC の版は NeoForge の版から求める（`21.1.x` → `1.21.1`） |
| `libraries/net/minecraftforge/forge/<version>` | Forge と版 |
| `libraries/org/quiltmc/quilt-loader/<version>` | Quilt と版 |
| `libraries/net/fabricmc/fabric-loader/<version>` | Fabric と版 |
| `libraries/net/minecraft/server/<version>`、`.fabric/server/<version>-server.jar` | MC の版 |

- 候補が複数あれば、起動スクリプトが参照している版を優先し、無ければ最も新しい版を選ぶ
- `detect --dir <path>` で、登録前のディレクトリも調べられる

## 登録を変える

| 操作 | コマンド | 内容 |
|---|---|---|
| 表示名とアドレス | `set <ID> --name … --server-address …` | `--server-address ""` でアドレスを消す |
| 対象バージョン | `retarget <ID> --mc … --loader-version …` | MC と Loader の版を変え、全 MOD を解決し直して新しいリビジョンを作る |
| 配布の停止 | `disable <ID> --message …` | 公開 API が、認証に成功した要求に 503（`gateway_disabled`）とメッセージを返す。構成の変更と MC サーバへの書き込みは続けられる |
| 配布の再開 | `enable <ID>` | |
| token の作り直し | `token rotate <ID>` | それまでの token をすべて無効にし、新しい token と接続コードを 1 度だけ返す |
| token の情報 | `token show <ID>` | 発行日時と最終使用日時（最終使用日時の記録は 1 分に 1 回まで） |

## 登録を削除する

`end-gateway unregister <ID>`

- CLI は確認として Gateway ID の入力を求め、一致したときだけ削除する（`-y` で省く）
- 登録に関する記録（構成、リビジョン、token、MC サーバに置いたファイルの記録）をすべて削除する
- `--purge-files` を付けると、Gateway が MC サーバに置き、内容が変わっていないファイルも削除する。付けなければ MC サーバのファイルはそのまま
- 削除後、その Gateway ID への公開 API の要求には 401 を返す
