# 画面が読む API

画面は、ブラウザから同じ源の道だけを読む（CSP の `connect-src 'self'`）。どの道も `GET`（と `HEAD`）だけで、アクセス制御の層を通る。

| 道 | 中身 |
|---|---|
| `GET /healthz` | machine-metrics-view 自身が生きているか（版・今の時刻・埋め込んだ画面が build した物か）。Prometheus には聞かない |
| `GET /licenses/<名>` | 画面と一緒に配る物の許しの文 |

## アクセス制御

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（訳の鍵 `errors.host`）。
- `GET`・`HEAD` のほかは 405（`Allow: GET, HEAD`）。`Origin` の付いた `GET` でない要求は 403（`errors.origin`）。
- 1 つの問い合わせは 5 秒まで（過ぎれば 503）。本文は 2 MiB まで（超えれば 413）。
- どの答えにも `X-Content-Type-Options: nosniff` と `Referrer-Policy: no-referrer` を付け、HTML には CSP を付ける。

断る答えは JSON の `{"message":…,"code":…,"values":{…}}` で、header `X-Amzn-Errortype` に型の名が付く。

## `GET /healthz`

```json
{"now":"2026-12-27T00:00:00Z","status":"ok","version":"0.1.0","web":"built"}
```

`web` は、埋め込んだ画面が build した物なら `built`、代わりの物なら `placeholder`。
