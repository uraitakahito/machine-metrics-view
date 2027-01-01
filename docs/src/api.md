# API リファレンス

画面は、ブラウザから同一オリジンのエンドポイントだけを呼ぶ（CSP の `connect-src 'self'`）。どのエンドポイントも `GET`（と `HEAD`）だけで、アクセス制御の層を通る。

| エンドポイント | 中身 |
|---|---|
| `GET /api/now` | 今の値（下の節） |
| `GET /api/range?window=1h\|24h` | 点の並び（下の節） |
| `GET /healthz` | machine-metrics-view 自身が生きているか（バージョン・今の時刻・埋め込んだ画面が build した物か）。Prometheus には聞かない |
| `GET /licenses/<名>` | 画面と一緒に配る物の許しの文 |

## 値の取得方法

server は、machine-metrics の Prometheus（`MACHINE_METRICS_VIEW_PROMETHEUS_URL`）の HTTP API に、決めた問い（PromQL）だけを送る（`crates/server/src/metrics.rs` の表。画面の引数から組まない）。1 度の問いは 4 秒まで待ち、送り直さない。節の中の問いは並べて送り、節ごとに 4 秒で切る（過ぎた節は `upstream-slow` の訳。`/api/range` は container の組を決める `/api/now` の読みも並べて送る）。答えは 15 秒控え、その間の問い合わせには Prometheus に聞き直さない（値を集める job が 15 秒ごとなので）。聞けなかった答えも同じ長さ控える。

答えはパネル・図ごとの節に分ける。節は `{"state":"ready","data":…}` か `{"state":"failed","data":<訳>}` で、聞けなかった節だけが訳を持つ（ほかの節は出す）。訳の鍵は `prometheus-unset`（聞く先が設定されていない）と `upstream-failed`（`why` が `upstream-unreachable`・`upstream-slow`・`upstream-unreadable`・`upstream-returned`）。

| 節 | 中身 | 名 | 問い（`/api/now` と 1h の窓。24h の窓は `[1m]` を `[5m]` にした物） |
|---|---|---|---|
| `cpu` | コアごとの使用率（0〜1） | コアの番号（番号の順） | `1 - avg by (cpu) (rate(node_cpu_seconds_total{mode="idle"}[1m]))` |
| `load` | load | `1m`・`5m`・`15m` | `node_load1`・`node_load5`・`node_load15` |
| `memory` | メモリ（byte。purgeable は足さない） | `active`・`wired`・`compressed`・`total`・`swapUsed` | `node_memory_active_bytes` など |
| `pressure` | memory pressure（1・2・4。窓の中の最大） | `level` | `max_over_time(machine_metrics_memory_pressure_level[1m])` |
| `temperature` | 温度（℃。sensor の最大） | `max` | `max(node_thermal_temperature_celsius)` |
| `network` | ネットワークの出入り（byte/s。`en<数>` の口だけ） | `receive`・`transmit` | `sum(rate(node_network_receive_bytes_total{device=~"en[0-9]+"}[1m]))` など |
| `disk` | disk の読み書き（byte/s） | `read`・`written` | `sum(rate(node_disk_read_bytes_total[1m]))` など |
| `containers` | container の CPU（秒/s）。`/api/now` は多い順に 12 個 | container の名 | `topk(12, rate(machine_metrics_container_cpu_seconds_total[1m]))`（図は `rate(…[1m])`） |
| `containerMemory` | 上の container のメモリ（byte） | container の名 | `machine_metrics_container_memory_usage_bytes` |
| `processes` | process の CPU（秒/s。5 分の平均）。多い順に 10 個。`/api/now` だけ | process の名 | `topk(10, rate(machine_metrics_process_cpu_seconds_total[5m]))` |
| `fresh` | 値を集める job が最後に読めた時刻（秒）。`/api/now` だけ | job の部分 | `machine_metrics_job_last_success_timestamp_seconds` |

## `GET /api/now`

引数は受けない（付ければ 400。空の値の引数（`?x=`）は、付けなかったのと同じ）。`at` は server が読んだ時刻（ms）で、ほかは上の節。節の中は `[{"name":…,"value":…}]`。

## `GET /api/range`

引数は `window`（`1h` か `24h`。無ければ `1h`。空の値の引数は、付けなかったのと同じ）だけ。ほかの名・2 つ目の `window`・知らない窓は 400 `ValidationException`。

| 窓 | 点の間 | 点の数 |
|---|---|---|
| `1h` | 15 秒 | 240 |
| `24h` | 5 分 | 288 |

`start`・`end`（初めと終わりの点の時刻。秒。終わりは今を点の間に切り下げた時刻）と `step` と、`/api/now` の `processes`・`fresh` を除いた節を返す。節の中は `[{"name":…,"points":[[時刻, 値], …]}]`（数でない点は除く）。container の CPU とメモリは、`/api/now` の 12 個の組の系列だけを、その順で残す（点ごとに上位が入れ替わって線の数が揺れるのと、CPU とメモリで組が揃わないのを防ぐ）。

## アクセス制御

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（訳の鍵 `errors.host`）。
- `GET`・`HEAD` のほかは 405（`Allow: GET, HEAD`）。`Origin` の付いた `GET` でない要求は 403（`errors.origin`）。
- 1 つの問い合わせは 5 秒まで（過ぎれば 503）。本文は 2 MiB まで（超えれば 413）。
- どの答えにも `X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付け、HTML には CSP を付ける。

断る答えは JSON の `{"message":…,"code":…,"values":{…}}` で、header `X-Amzn-Errortype` に型の名が付く。

## `GET /healthz`

```json
{"now":"2026-12-27T00:00:00Z","status":"ok","version":"0.1.3","web":"built"}
```

`web` は、埋め込んだ画面が build した物なら `built`、代わりの物なら `placeholder`。
