# 接続コード、token、公開 API

## 接続コード

```
endship://<ホスト>[:<ポート>][/<パス>]/<Gateway ID>?token=<token>&tls=<0|1>
```

- `tls=1` なら `https://`、`tls=0` か省略なら `http://` のエンドポイント URL になる
- 例: `endship://mc.example.com/endship/survival?token=es_…&tls=1` → エンドポイント URL `https://mc.example.com/endship`、Gateway ID `survival`
- Gateway は、登録したときと token を作り直したときにだけ接続コードを返す。アドレスの部分は [gateway-process.md](gateway-process.md#接続コードとマニフェストに入れるアドレス) の規則で決める

## token

- `es_` に続けて、ランダムな 32 バイトを URL セーフな base64 にした文字列
- Gateway は token の SHA-256（16 進）だけを保存し、照合は定数時間で行う
- 1 つの登録に有効な token は 1 つ。作り直すと、それまでの token はすべて無効になる
- End Ship は token を OS の資格情報ストアに保存する。使えないときは、データディレクトリの `tokens.json`（所有者だけが読める）に保存し、その旨を表示する

## 公開 API

待ち受けは `listen`（既定 `127.0.0.1:25590`）。認証は `Authorization: Bearer <token>`。

| メソッドとパス | 認証 | 返すもの |
|---|---|---|
| `GET /api/v1/info` | なし | Gateway の版、API の版（`1`）、対応する End Ship の最低の版 |
| `GET /api/v1/gateways/{id}` | 要る | Gateway ID、表示名、対象バージョン、MC サーバのアドレス、Java の実行時引数の推奨（[jvm-args.md](jvm-args.md)）、公開済みの最新のリビジョン番号 |
| `GET /api/v1/gateways/{id}/manifest` | 要る | 公開済みの最新のリビジョンのマニフェスト |
| `GET /api/v1/gateways/{id}/files/{sha512}` | 要る | カスタム MOD と配布ファイルの中身（公開済みの最新のリビジョンに含まれ、End Ship に配る項目だけ） |

### 認証と状態の確かめ方

1. token が無い、一致しない、または Gateway ID が存在しない → 401
2. 配布を停止している → 503（`gateway_disabled`、メッセージ付き）
3. それ以外 → 要求に応える

### エラーの形

`code` は snake_case のコード、`message` は英語のメッセージ。

```json
{ "code": "<snake_case_code>", "message": "<message>" }
```

## マニフェスト

| フィールド | 意味 |
|---|---|
| `format_version` | 形式の版 |
| `revision` | リビジョン番号 |
| `gateway_id` | Gateway ID |
| `target` | 対象バージョン（`mc_version`、`loader`、`loader_version`） |
| `items` | 項目の一覧 |

マニフェストの項目は、ロックファイルの項目のうちクライアント側が「非対応」でないもの。各項目は次を持つ。

| フィールド | 意味 |
|---|---|
| `item_id` | 項目の ID。Modrinth の MOD は `modrinth:<project ID>` |
| `kind` | `mod` か `file` |
| `path` | インスタンスの `minecraft/` からの相対パス（MOD は `mods/<file>`） |
| `download` | ダウンロード先の URL。カスタム MOD と配布ファイルは `<address>/api/v1/gateways/<id>/files/<sha512>` |
| `hashes` | sha1 と sha512 |
| `size` | バイト数 |
| `requirement` | `required`（必須）か `optional`（任意） |
| `reason` | `explicit`（明示的に追加）か `dependency`（依存） |
| `title`、`tags`、`comment` | 表示名、タグ、サーバ管理者のコメント |
| `mod` | MOD のとき: MOD ID、版、動く環境、依存先、非互換の相手 |
| `file` | 配布ファイルのとき: 配り方（`always` か `once`） |

End Ship は、`download` が `…/api/v1/gateways/<ID>/files/` を含むとき、その前の部分をプロファイルのエンドポイント URL に付け替えてから取得し、その URL にだけ token を付ける。

## End Ship の版の確認

End Ship は `info` の「対応する End Ship の最低の版」と自分の版を比べ、自分の版が古ければ接続しない。版は SemVer の順序で比べる（`1.2.10` は `1.2.9` より新しく、`0.2.0-rc.1` は `0.2.0` より古い）。SemVer でない版は比べず、接続を断らない。
