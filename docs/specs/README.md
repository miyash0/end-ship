# End Ship 仕様書

End Ship と End Gateway の現在の仕様をまとめる。用語は [glossary.md](glossary.md) で定義したものを使う。

## 全体

- [glossary.md](glossary.md): 用語
- [overview.md](overview.md): 構成要素と全体の流れ

## End Gateway

- [gateway-process.md](gateway-process.md): データディレクトリ、設定、常駐、管理画面へのログイン
- [gateway-registration.md](gateway-registration.md): サーバの登録、配布の停止、登録の削除、バージョンの検出
- [gateway-mod-config.md](gateway-mod-config.md): 構成の変更、リビジョン、公開
- [gateway-server-mods.md](gateway-server-mods.md): MC サーバの `mods/` への書き込み、管理外のファイル
- [gateway-ui.md](gateway-ui.md): 管理画面

## End Ship と Gateway の間

- [connection.md](connection.md): 接続コード、token、公開 API

## End Ship

- [end-ship-gateways.md](end-ship-gateways.md): Gateway の追加と設定
- [end-ship-sync.md](end-ship-sync.md): 同期と MOD の状態
- [end-ship-files.md](end-ship-files.md): 配布ファイルと設定ファイルの差分
- [jvm-args.md](jvm-args.md): Java の実行時引数の推奨と上書き
- [end-ship-launch.md](end-ship-launch.md): 起動と Prism Launcher
- [end-ship-ui.md](end-ship-ui.md): 画面

## 共通

- [ui.md](ui.md): 画面の規則
- [cli.md](cli.md): コマンドライン
- [data.md](data.md): 保存するデータと形式
- [build-and-release.md](build-and-release.md): ビルドとリリース

## 意思決定記録

[decisions/](decisions/) に、重要な決定を 1 件 1 ファイルで置く。

| 番号 | 決定 |
|---|---|
| [0001](decisions/0001-launch-through-prism.md) | Minecraft の起動を Prism Launcher に任せる |
| [0002](decisions/0002-sync-before-launch.md) | 起動の前に同期し、ダウンロードが要らない変更はその場で反映する |
| [0003](decisions/0003-rebuild-mods-dir.md) | `minecraft/mods/` を毎回組み立て直し、無効な MOD のファイルを残す |
| [0004](decisions/0004-protect-server-files.md) | Gateway は自分が置いたファイルだけを消す |
| [0005](decisions/0005-token-hash.md) | Gateway は token のハッシュだけを保存する |
| [0006](decisions/0006-http-gateway.md) | Gateway は HTTP で待ち受け、暗号化は外側で行う |
| [0007](decisions/0007-editable-endpoint.md) | End Ship でエンドポイント URL と表示名を直せるようにする |
| [0008](decisions/0008-written-and-published.md) | 構成の変更を「書き込み」と「公開」に分ける |
| [0009](decisions/0009-naming.md) | 呼び方を End Ship / Gateway と client / server で混ぜない |
| [0010](decisions/0010-languages.md) | 表示の言語を日本語と英語にし、英語の文を正とする |
| [0011](decisions/0011-versioning.md) | バージョンは SemVer に従い、プレリリースの目印を付けない |
| [0012](decisions/0012-separate-sync-and-launch.md) | GUI では同期と起動を別の操作にする |
