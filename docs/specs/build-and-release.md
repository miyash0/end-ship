# ビルドとリリース

## 開発環境

ツールチェーン（Rust、Node、pnpm、Tauri の Linux 用の依存）は開発用コンテナに入っている。手順は [../development.md](../development.md)。

## CI（`.github/workflows/ci.yml`）

push と pull request で、`scripts/check.sh` を次の 3 つに分けて動かす。

| ジョブ | 内容 |
|---|---|
| `backend` | rustfmt、clippy（警告はエラー）、テスト、Gateway の静的リンクのビルド（Linux musl） |
| `frontend` | lint、型の確認、テスト、ビルド |
| `types` | Rust の API の型から TypeScript の型を生成し、コミット済みのものと一致するか確かめる |

## リリース（`.github/workflows/release.yml`）

`v` で始まるタグの push、または手動の実行（公開するタグを指定）で動く。

1. タグ（`v` を除いたもの）と `backend/Cargo.toml` の `workspace.package.version` が一致するか確かめる
2. Gateway と End Ship を OS ごとにビルドする

   | 成果物 | ビルドの方法 |
   |---|---|
   | `end-ship-gateway-<version>-linux-x86_64`、`-linux-aarch64` | musl で静的リンク |
   | `end-ship-gateway-<version>-windows-x86_64.exe` | |
   | `end-ship-gateway-<version>-macos-universal` | Apple Silicon 用と Intel 用をまとめる |
   | `end-ship-<version>-windows-x86_64.exe` | `tauri build --no-bundle` |
   | `end-ship-<version>-macos-universal.app.zip` | `tauri build --target universal-apple-darwin` |
   | `end-ship-<version>-linux-x86_64.AppImage` | `tauri build --bundles appimage`（Ubuntu 22.04 でビルドする） |

3. Gateway の成果物は、ビルドしたマシンで `version` を実行して確かめる
4. `SHA256SUMS` を作り、GitHub のリリースに成果物と一緒に公開する。タグに `-` を含む（`v0.1.0-beta.1` など）ときはプレリリースにする

## ビルドに埋め込む値

| 値 | 出どころ |
|---|---|
| 版 | `backend/Cargo.toml` の `workspace.package.version` |
| 新しい版の確認先 | 環境変数 `END_SHIP_RELEASES_API`（リリースのワークフローが `https://api.github.com/repos/<owner>/<repo>/releases/latest` を設定する） |
| End Ship の画面 | `frontend/apps/client/dist`（`tauri build` の前に `beforeBuildCommand` でビルドする） |
| 管理画面 | `frontend/apps/server/dist` |

End Ship の release ビルドは `tauri build` で行う。`cargo build --release` で End Ship をビルドするとコンパイルエラーにする。
