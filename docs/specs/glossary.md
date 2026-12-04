# 用語

## 製品

| 用語 | 意味 |
|---|---|
| End Ship | プレイヤーが使うアプリ（`end-ship`）。GUI と CLI がある |
| End Gateway（Gateway） | サーバ管理者が MC サーバと同じマシンで動かす常駐プログラム（`end-gateway`）。MOD の構成を管理し、End Ship に配る |
| MC サーバ | Minecraft Java 版のサーバ。Gateway とは別のプログラム |
| Prism Launcher（Prism） | Minecraft を起動するランチャー。End Ship が取得して使う |
| Modrinth | MOD の配布サイト。Gateway は Modrinth の API で MOD を探し、版を選ぶ |
| Loader | MOD を読み込む仕組み（Fabric、Quilt、Forge、NeoForge） |
| MOD ID | MOD の jar に書かれた識別子（`fabric.mod.json` の `id` など） |

## Gateway 側

| 用語 | 意味 |
|---|---|
| 登録 | Gateway が管理する MC サーバ 1 つ分の設定。1 つの Gateway に複数を登録できる |
| Gateway ID | 登録を識別する文字列。英小文字・数字・`-` で 1〜32 文字、先頭は英小文字か数字 |
| 対象バージョン | 登録の Minecraft のバージョン、Loader、Loader のバージョンの組 |
| 項目 | 構成に含まれる 1 つの MOD または配布ファイル |
| 構成 | ある時点の項目の一覧 |
| 必須 MOD | End Ship が必ず入れる MOD |
| 任意 MOD | End Ship で入れるかどうかを選べる MOD |
| 依存 | ほかの MOD の必須の依存関係として構成に入った項目 |
| 版の固定 | Modrinth の MOD を特定の版に留めること。管理外のファイルを取り込んだときに付き、更新で外れる |
| カスタム MOD | Modrinth を使わず、jar をアップロードして構成に入れた MOD |
| 配布ファイル | MOD 以外に End Ship へ配るファイル（設定ファイルなど） |
| 配り方 | 配布ファイルの扱い。`always`（常に揃える）か `once`（初回だけ置く） |
| リビジョン | 構成の版。構成を変えるたびに番号が 1 つ増える |
| 公開 | リビジョンを End Ship から見える状態にすること |
| ロックファイル | リビジョンごとの、解決済みの項目の一覧（MC サーバだけに置く MOD も含む） |
| マニフェスト | 公開したリビジョンのロックファイルから、End Ship に配る項目だけを取り出したもの |
| 管理外のファイル | MC サーバの `mods/` にある、Gateway が置いていないファイル |
| 配布の停止 | 登録を無効にし、End Ship への配布を止めること（「無効」と表示する） |
| 推奨の実行時引数 | 管理者が MC サーバの `end-gateway/jvm-args.txt` に書く、サーバ推奨の Java の引数 |
| 公開 URL | End Ship から見た Gateway のアドレス（設定 `public_url`） |
| 公開 API | End Ship が使う HTTP API |
| 管理 API | 管理画面と CLI が使う HTTP API |
| 管理画面 | ブラウザで開く Gateway の操作画面 |
| 管理用トークン | 管理 API の認証に使う文字列。Gateway のデータディレクトリに保存する |

## End Ship と Gateway の間

| 用語 | 意味 |
|---|---|
| 接続コード | `endship://` で始まる文字列。Gateway のアドレス、Gateway ID、token を含む |
| token | End Ship が公開 API の認証に使う文字列。`es_` で始まる |
| エンドポイント URL | End Ship が保存する Gateway のアドレス（`http://` か `https://` で始まる URL） |

## End Ship 側

| 用語 | 意味 |
|---|---|
| プロファイル | End Ship が追加した Gateway 1 つ分の記録 |
| インスタンス | プロファイルごとの Prism のインスタンス（Minecraft のフォルダ一式） |
| 同期 | マニフェストに合わせて、インスタンスの MOD と配布ファイルを揃えること |
| 予約 | ダウンロードが必要なため、次の同期で反映する変更 |
| ユーザ MOD | プレイヤーが自分で入れる MOD。Gateway の構成とは別に扱う |
| 上書き | プレイヤーが End Ship で書いた Java の引数。推奨の代わりに全体で使う |
| 表示名 | 一覧に出す名前。プレイヤーが付けた名前があればそれ、無ければ Gateway が付けた名前 |
| 設定ファイルの差分 | プレイヤーと Gateway の両方が変えた配布ファイル。どちらの内容を使うかをプレイヤーが選ぶ |
| MOD のモーダル | 行の「MOD」で開く。MOD のバージョン・依存関係・状態を確かめ、任意 MOD とユーザ MOD を操作する |
| サーバの情報 | 行の ⓘ で開く。MC サーバの情報（Minecraft のバージョン、Loader、アドレス）とインスタンスのフォルダ |
| 接続の設定 | 行の ⚙ で開く。プロファイルの表示名・エンドポイント URL・token を変え、プロファイルを削除する |
| 未反映の変更 | 前回同期したあとの Gateway の構成の変更と、予約。⟳ か「同期して起動」で反映する |
