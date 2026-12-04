# ビルドとリリース

## 開発環境

ツールチェーン（Rust、Node、pnpm、Tauri の Linux 用の依存）は開発用コンテナに入っている。手順は [../development.md](../development.md)。

## CI（`.github/workflows/ci.yml`）

stage への push と、main へのプルリクエストで、`scripts/check.sh` を次の 3 つに分けて動かす。作業ブランチは手元で `scripts/check.sh` を通してから stage にマージする。

| ジョブ | 内容 |
|---|---|
| `backend` | rustfmt、clippy（警告はエラー）、テスト、Gateway の静的リンクのビルド（Linux musl） |
| `frontend` | lint、型の確認、テスト、ビルド |
| `types` | Rust の API の型から TypeScript の型を生成し、コミット済みのものと一致するか確かめる |

## バージョン

[SemVer 2.0.0](https://semver.org/lang/ja/) に従う（[0011](decisions/0011-versioning.md)）。

- End Ship と Gateway は同じバージョンで出す。正は `backend/Cargo.toml` の `workspace.package.version`
- `0.x` の間は、互換性の無い変更でマイナー、それ以外（機能の追加を含む）でパッチを上げる
- ベータであることはバージョンに書かない。プレリリース（`-rc.1` など）は、正式版の前に試験版を配るときだけ使う
- 版を比べるときは SemVer の順序を使う（`0.1.0-beta.1` < `0.1.0` < `0.1.10`）。新しい版の知らせと、[対応する End Ship の最低の版](connection.md) の確認が使う
- 公開 API の互換性が無くなる変更では `API_VERSION`（URL の `/api/v<n>/`）を上げる。古い End Ship が正しく動かなくなる変更では、Gateway の `MIN_CLIENT_VERSION` を上げる

## リリース（`.github/workflows/release.yml`）

`v` で始まるタグの push、または手動の実行（公開するタグを指定）で動く。

1. タグ（`v` を除いたもの）と `backend/Cargo.toml` の `workspace.package.version` が一致するか確かめる。あわせて、そのタグのリリースが公開済みなら止める（成果物が差し替わり、中身とハッシュが変わるため）。前のランが公開の前に失敗して残した draft は、そのまま使い直す
2. Gateway と End Ship を OS ごとにビルドする

   | 成果物 | ビルドの方法 |
   |---|---|
   | `end-gateway-<version>-linux-x86_64`、`-linux-aarch64` | musl で静的リンク |
   | `end-gateway-<version>-windows-x86_64.exe` | |
   | `end-gateway-<version>-macos-universal` | Apple Silicon 用と Intel 用をまとめる |
   | `end-ship-<version>-windows-x86_64.exe` | `tauri build --no-bundle` |
   | `end-ship-<version>-macos-universal.app.zip` | `tauri build --target universal-apple-darwin` |
   | `end-ship-<version>-linux-x86_64.AppImage` | `tauri build --bundles appimage`（Ubuntu 22.04 でビルドする） |

3. Gateway の成果物は、ビルドしたマシンで `version` を実行して確かめる
4. パッチノートを作る。直前のタグから今のタグまでの、stage へのマージコミットの件名（`Merge <branch> into stage (v0.2.0: パッチノート)`）の、パッチノートの部分を箇条書きにし（`scripts/release-notes.sh`）、末尾に直前のタグとの比較へのリンクを付ける。stage から main へのプルリクエストは、スカッシュせず通常のマージコミットで取り込む（件名が履歴に残らなくなるため）
5. `SHA256SUMS` を作り、GitHub のリリースに成果物とパッチノートを付けて公開する。タグに `-` を含む（`v0.2.0-rc.1` など）ときはプレリリースにする

## ビルドに埋め込む値

| 値 | 出どころ |
|---|---|
| 版 | `backend/Cargo.toml` の `workspace.package.version` |
| 新しい版の確認先 | 環境変数 `END_SHIP_RELEASES_API`（リリースのワークフローが `https://api.github.com/repos/<owner>/<repo>/releases/latest` を設定する） |
| End Ship の画面 | `frontend/apps/client/dist`（`tauri build` の前に `beforeBuildCommand` でビルドする） |
| 管理画面 | `frontend/apps/server/dist` |

End Ship の release ビルドは `tauri build` で行う。`cargo build --release` で End Ship をビルドするとコンパイルエラーにする。
