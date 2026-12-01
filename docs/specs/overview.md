# 構成要素と全体の流れ

## 構成要素

```mermaid
flowchart LR
    subgraph PC["プレイヤーの PC"]
        ES["End Ship<br/>GUI / CLI"]
        Prism["Prism Launcher"]
    end
    subgraph Host["MC サーバのマシン"]
        PubAPI["公開 API :25590"]
        AdminAPI["管理 API :25591<br/>管理画面"]
        MC["MC サーバ<br/>mods/"]
    end
    Modrinth[("Modrinth")]
    ES -->|"プロファイル・マニフェスト・ファイル（HTTP）"| PubAPI
    ES -->|起動| Prism
    AdminAPI -->|書き込み| MC
    ES -->|MOD を取得| Modrinth
    AdminAPI -->|MOD を解決・取得| Modrinth
```

- End Ship と Gateway は、それぞれ 1 つの実行ファイルとして配布する
- MC サーバは、Gateway とは別に用意して動かす。Minecraft の起動は Prism Launcher が行う

## 全体の流れ

1. サーバ管理者が Gateway を起動し、MC サーバを登録する。Gateway は接続コードを 1 度だけ表示する
2. サーバ管理者が MOD を追加する。Gateway は依存関係を解決して新しいリビジョンを作り、MC サーバの `mods/` に書き込み、公開する
3. サーバ管理者がプレイヤーに接続コードを渡す
4. プレイヤーが End Ship に接続コードを貼る。End Ship は Gateway に接続を確かめ、プロファイルを作る
5. プレイヤーが起動を押す。End Ship はマニフェストを取得してインスタンスを同期し、Prism Launcher で Minecraft を起動する。MC サーバのアドレスがあれば、起動と同時にそのサーバに接続する

## 対応環境

| 項目 | 対応 |
|---|---|
| End Ship の OS | Windows（x86_64）、macOS（Apple Silicon と Intel のユニバーサル）、Linux（x86_64） |
| Gateway の OS | Windows（x86_64）、macOS（ユニバーサル）、Linux（x86_64、aarch64） |
| Loader | Fabric、Quilt、Forge、NeoForge |
| MOD の取得元 | Modrinth、アップロードした jar（カスタム MOD） |
