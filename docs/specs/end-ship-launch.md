# 起動と Prism Launcher

## Prism Launcher の取得

- End Ship は、版を固定した Prism Launcher（現在 11.1.1）の portable 版を使う。OS ごとのダウンロード先と sha256 は End Ship に埋め込んである（`backend/crates/client/data/prism.toml`）
- 初めて起動するときに取得し、sha256 を確かめてから End Ship のデータディレクトリの `prism/` に展開する
- 展開した版と sha256 を記録し、固定した版と違えば取得し直す
- Microsoft アカウントのログインと Java の取得は、Prism が行う。ログインは初回に Prism の画面で行う

## インスタンス

- インスタンスは Prism の `prism/instances/<instance-id>/` に作る
- 同期のたびに `instance.cfg`（名前は表示名）と `mmc-pack.json`（Minecraft と Loader の版）を書く。`instance.cfg` のほかのキーは残す

## 起動

`end-ship launch <gw>`、または GUI の「同期して起動」。GUI の ▶ と「このまま起動」は、2 の同期をせずに手元の構成で起動する（[end-ship-ui.md](end-ship-ui.md#同期と起動)）。

1. ゲームが起動中なら、同期も起動もせずに知らせる
2. 同期する（[end-ship-sync.md](end-ship-sync.md#同期の手順)）
3. Prism を次の引数で起動する

   ```
   <prism-exe> --dir <prism-dir> --launch <instance-id> [--server <server-address>]
   ```

   MC サーバのアドレスがあれば、Minecraft は起動後にそのサーバへ接続する

### Gateway に接続できないとき

| 状況 | 扱い |
|---|---|
| 接続できない（ネットワークの失敗） | 前回同期した状態で起動する |
| 前回の接続で配布の停止（503）を受けた | 起動しない |
| 前回の接続で token の無効（401）を受けた | 起動しない |
| 一度も同期していない | 起動しない |

End Ship は、最後に Gateway から受けた「配布の停止」と「token の無効」を覚え、次に正常な応答を受けるまで、接続せずに起動する操作（`launch --offline`）も止める。

### CLI の起動の選択肢

| 選択肢 | 意味 |
|---|---|
| `--offline` | Gateway に接続せず、前回同期した状態で起動する |
| `--no-sync` | 同期を確かめずに起動する |
| `--on-conflict` | 設定ファイルの差分の扱い（[end-ship-files.md](end-ship-files.md#cli)） |

## 新しい版の知らせ

End Ship と Gateway は、ビルド時に埋め込んだリリースの API（`END_SHIP_RELEASES_API`）に問い合わせ、自分より新しい正式版があれば、版とリリースの URL を知らせる。

| 場所 | 知らせ方 |
|---|---|
| End Ship の GUI | 一覧の上に版と URL を表示する |
| `end-ship version`、`end-gateway version` | 版のあとに表示する |
| 管理画面 | `serve` の起動時に確認した結果を表示する |

問い合わせに失敗しても、それぞれの操作はそのまま続ける。
