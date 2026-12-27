# はじめに

machine-metrics-view は、machine-metrics の値（host の CPU・load・メモリ・memory pressure・disk・網・温度と、container・process ごとの負荷）を見せる画面。データは machine-metrics の Prometheus の HTTP API（読むだけ）から、サーバーが読む。

今は骨で、画面は題と版と、値の読みがまだ無いことを出すだけ（[画面](screen.md)）。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- 画面は egui で書き、WebAssembly にしてブラウザで動かす。描き手は WebGL2 だけ。
- サーバー（`machine-metrics-view-server`）は、画面の file を配り、`/healthz` に答える（[画面が読む API](api.md)）。画面は、同じ源の道だけを読む。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- データは持たない。鍵も token も持たない。
- license は MIT。
