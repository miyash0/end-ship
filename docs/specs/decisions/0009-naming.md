# 0009 呼び方を End Ship / Gateway と client / server で混ぜない

## 背景

Minecraft にもクライアントとサーバがある。製品の 2 つのプログラムを「クライアント」「サーバ」と呼ぶと、MC サーバと取り違える。

## 決定

- 利用者が見るもの（README、画面、リリースの成果物とワークフローのジョブ名、リリースノート）では、End Ship と End Ship Gateway（Gateway）と呼ぶ。「クライアント」「サーバ」は Minecraft のものだけを指す
- 開発者が見るもの（コード、crate、開発用の文書、CI の確認）では、End Ship と Gateway を client と server と呼んでよい
- どちらの場合も、2 つの組を混ぜない（client と Gateway を並べない）

## 理由

利用者が MC サーバと Gateway を取り違えないようにするため。

## 結果

- crate は `es-client` と `es-server`、リリースの成果物は `end-ship-…` と `end-ship-gateway-…`
