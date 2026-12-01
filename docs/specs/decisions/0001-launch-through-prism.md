# 0001 Minecraft の起動を Prism Launcher に任せる

## 背景

End Ship は、MOD を揃えた Minecraft を起動する必要がある。自前で起動するには、Microsoft アカウントの認証、Java の用意、Loader の導入（Forge・NeoForge のインストーラを含む）をすべて実装する必要がある。

## 決定

Minecraft の起動は Prism Launcher に任せる。End Ship は版を固定した Prism の portable 版を初回に取得し、プロファイルごとに Prism のインスタンスを作って `--launch` で起動する。

## 理由

- 認証、Java、Loader の導入を Prism が行う
- Prism は Windows・macOS・Linux に対応している
- 版を固定し sha256 を確かめることで、End Ship が使う Prism の動作を一定にできる

## 結果

- 初回の Microsoft アカウントのログインは、Prism の画面で行う
- Prism（GPL-3.0）は初回に取得し、別のプロセスとして起動する
- Prism の版を上げるときは、`backend/crates/client/data/prism.toml` の URL と sha256 を更新する
