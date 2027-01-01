# はじめに

machine-metrics-view は、machine-metrics の値（host の CPU・load・メモリ・memory pressure・disk・ネットワーク・温度と、container・process ごとの負荷）を見せる画面。データは machine-metrics の Prometheus の HTTP API（読むだけ）から、サーバーが読む。

画面は、今の値を柱や粒の光で表す光のグラフィックと、今の値のパネル・表・1 時間と 24 時間の線の図を出す（[画面](screen.md)）。画面が呼ぶ API と、server が Prometheus から値を取得する方法は、[API リファレンス](api.md) にある。起動方法は [セットアップと起動](run.md)、バージョンの出し方は [release を出す](release.md)、開発方法は [開発](development.md) にある。

- 画面は egui で書き、WebAssembly にしてブラウザで動かす。描き手は WebGL2 だけ。
- サーバー（`machine-metrics-view-server`）は、画面の file を配り、`/healthz` に答え、Prometheus に決めた問いだけを聞いて画面の形にした値を返す（`/api/now`・`/api/range`。[API リファレンス](api.md)）。画面は、同一オリジンのエンドポイントだけを呼ぶ。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- データは持たない。鍵も token も持たない。
- license は MIT。

## システム構成

<figure>{{#include ../figures/architecture.svg}}</figure>

図: どこで動き、どの口でつながり、どちら向きに読み書きするか（矢印は、動く側から相手へ。画面と server は聞き、agent は node_exporter から引いて Prometheus へ送り、job は node_exporter が読む file に書く。青い枠は machine-metrics-view の部品、灰の枠は machine-metrics の部品）。host のブラウザの画面は、machine-metrics-view の container の server（host の `127.0.0.1:8824`）から画面の file を読み、`/api/now`・`/api/range` を聞く。server は、machine-metrics の Prometheus の container（同じ container ネットワークの中から `machine-metrics.box:9090`。host には `127.0.0.1:8810`）に、決めた PromQL だけを聞く（読むだけ。書かない）。Prometheus に値を入れるのは machine-metrics の側で、host の agent が 15 秒ごとに node_exporter（`127.0.0.1:9100`）を引いて remote write で送る。container と process ごとの値は、値を集める job が textfile に書き、node_exporter が出す。
