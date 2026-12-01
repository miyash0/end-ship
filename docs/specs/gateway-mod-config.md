# 構成の変更とリビジョン

## 変更の操作

| 操作 | CLI | 内容 |
|---|---|---|
| Modrinth の MOD を追加 | `mod add <ID> <project>... [--optional] [--tag …] [--comment …]` | project は URL・slug・project ID のどれでもよい |
| カスタム MOD を追加 | `mod upload <ID> <jar>... [--optional] [--server-only] …` | jar の `fabric.mod.json` などから MOD ID・版・依存先を読む。同じ中身の jar は 1 つにまとめて保存する |
| MOD を削除 | `mod remove <ID> <item>...` | ほかの MOD から使われなくなった依存も一緒に外れる |
| 属性を変える | `mod set <ID> <item> [--required|--optional] [--tag …] [--comment …]` | |
| 更新を確認 | `mod outdated <ID>` | Modrinth の MOD ごとに、対象バージョンと互換性のある新しい版を一覧にする |
| 更新 | `mod update <ID> [<item>...]` | 省略時はすべて。版の固定を外して解決し直す |
| 配布ファイルを追加 | `file add <ID> <local-path> --as <dest> --policy always|once [--optional]` | フォルダを指定すると中のファイルごとに登録する |
| 配布ファイルを削除 | `file remove <ID> <dest>...` | |
| 管理外のファイルを取り込む | `untracked import <ID>` | [gateway-server-mods.md](gateway-server-mods.md) |
| 対象バージョンを変える | `retarget <ID>` | 全 MOD を解決し直す |
| 戻す | `revision rollback <ID> <revision>` | 指定したリビジョンのロックファイルを、新しいリビジョンとして作る |

1 回の変更に複数の操作を含められる（管理 API の `POST /gateways/{id}/changes`）。変更は 1 つずつ順に処理する。

## 解決

Gateway は明示的に追加した項目から、次の規則でロックファイルを作る。

- Modrinth に問い合わせる Loader

  | Loader | 問い合わせる Loader |
  |---|---|
  | Fabric | `fabric` |
  | Quilt | `quilt`、`fabric` |
  | Forge | `forge` |
  | NeoForge | `neoforge`（MC 1.20.1 では `neoforge`、`forge`） |

- 版は、Loader と MC の版が対象バージョンと合うものから選ぶ。種類は release、beta、alpha の順に優先し、同じ種類では公開日時が新しいもの
- Modrinth の版の「必須」の依存先を、依存として構成に加える。依存先は、必須 MOD からたどれれば必須、そうでなければ任意になる
- 構成の中に互いに「非互換」とされる MOD がある場合、互換性のある版が見つからない場合、同じ MOD に別々の版が求められた場合は、変更を受け付けない
- MOD が MC サーバとクライアントのどちらで動くかは、Modrinth のプロジェクトの情報から決める。カスタム MOD は `--server-only` で MC サーバだけに置ける

## プレビューと書き込み

1. Gateway は変更後の構成と、前のリビジョンとの差（追加・更新・削除・属性の変更、対象バージョンの変更）を作る
2. CLI はプレビューを表示して確認を求める（`-y` で省く）。管理 API は `dry_run` でプレビューだけを返す
3. 確定すると、MC サーバの `mods/` に書き込み（[gateway-server-mods.md](gateway-server-mods.md)）、新しいリビジョンを作る
4. 既定では同時に公開する。`--write-only` を付けると「書き込み済み」のまま残す

変更のあと、どこからも参照されず、アップロードから 1 時間以上たったカスタム MOD と配布ファイルの実体を削除する。

## リビジョン

| 状態 | 意味 |
|---|---|
| 書き込み済み（`written`） | MC サーバに書き込んだが、End Ship からは見えない |
| 公開済み（`published`） | End Ship に配る |

- End Ship に配るのは、公開済みの最新のリビジョン
- `publish <ID>`: 書き込み済みのリビジョンを公開する
- `discard <ID>`: 書き込み済みのリビジョンを破棄し、MC サーバの `mods/` を公開済みの構成に戻す
- `revision list <ID>`: リビジョンの一覧

## 配布ファイル

- 配る先のパスは、`config/`、`resourcepacks/`、`shaderpacks/`、`defaultconfigs/` のどれかの下に限る。`..`、絶対パス、`\` は受け付けない
- 同じパスに登録すると、項目を変えずに中身を差し替える
- ファイルとフォルダが重なるパス（`config/a` と `config/a/b`）は受け付けない
- 配布ファイルは End Ship に配る
- 配り方は [end-ship-files.md](end-ship-files.md) のとおり
