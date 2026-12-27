//! machine-metrics の Prometheus を呼ぶ所。HTTP API の `GET /api/v1/query`（今の値）と `GET /api/v1/query_range`（点の並び）。
//!
//! - 送る問いの字（PromQL）は、呼ぶ側（[`crate::metrics`] の表）が決めた定数だけ。画面の引数から組まない
//!   （引数から作るのは、時刻と点の間の数だけ）。
//! - 待つのは 1 度に [`TIMEOUT`]（つなぐ・送る・答えを読み終えるまでの全部）。送り直さない。接続は使い回さない。
//! - 聞けなかった訳は `upstream-failed`（`why` に訳の鍵）。詳しい字は記録に書き、答えの本文の字は記録に出さない
//!   （誤りの型の名 `errorType` まで）。
use std::collections::BTreeMap;
use std::time::Duration;

use axum::body::Bytes;
use axum::http::{Request, StatusCode};
use http_body_util::{BodyExt, Empty, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use machine_metrics_view_core::query;
use machine_metrics_view_core::text::Text;
use serde_json::Value;

/// 1 度の問いを待つ長さ（server の 1 つの問い合わせの長さ 5 秒より短く）。
pub const TIMEOUT: Duration = Duration::from_secs(4);

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const NAME: &str = "prometheus";

/// 答えの本文の上限（container の全ての系列を 24 時間ぶん読んでも 1 MiB ほど）。
const BODY_LIMIT: usize = 4 * 1024 * 1024;

/// 系列の label（`__name__` は除く）。
pub type Labels = BTreeMap<String, String>;

/// 点の並び（時刻は秒、古い順）。
pub type Points = Vec<(i64, f64)>;

/// machine-metrics の Prometheus。
#[derive(Clone, Debug)]
pub struct Prometheus {
    /// 聞く先（`http://<host>:<port>`）。
    pub api: String,
    client: Client<HttpConnector, Empty<Bytes>>,
}

impl Prometheus {
    /// `api` は、聞く先（`http://<host>:<port>`）。
    pub fn new(api: &str) -> Self {
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(TIMEOUT));
        let client = Client::builder(TokioExecutor::new())
            .pool_max_idle_per_host(0)
            .build(connector);
        Self {
            api: api.trim_end_matches('/').to_owned(),
            client,
        }
    }

    /// 今の値（`query`）。聞けなければ、画面に出す訳。
    pub async fn instant(&self, promql: &'static str) -> Result<Vec<(Labels, f64)>, Text> {
        let uri = format!("{}/api/v1/query?query={}", self.api, query::encode(promql));
        let body = self.ask("query", &uri).await?;
        parse_vector(&body).ok_or_else(|| self.fail("query", "200 unreadable answer", unreadable()))
    }

    /// 初め `start`・終わり `end`・間 `step`（どれも秒）の点の並び（`query_range`）。聞けなければ、画面に出す訳。
    pub async fn range(
        &self,
        promql: &'static str,
        start: i64,
        end: i64,
        step: i64,
    ) -> Result<Vec<(Labels, Points)>, Text> {
        let uri = format!(
            "{}/api/v1/query_range?query={}&start={start}&end={end}&step={step}",
            self.api,
            query::encode(promql)
        );
        let body = self.ask("query_range", &uri).await?;
        parse_matrix(&body)
            .ok_or_else(|| self.fail("query_range", "200 unreadable answer", unreadable()))
    }

    async fn ask(&self, operation: &'static str, uri: &str) -> Result<Bytes, Text> {
        match tokio::time::timeout(TIMEOUT, self.fetch(operation, uri)).await {
            Ok(answer) => answer,
            Err(_) => Err(self.fail(operation, "timeout", Text::new("upstream-slow"))),
        }
    }

    async fn fetch(&self, operation: &'static str, uri: &str) -> Result<Bytes, Text> {
        let request = Request::get(uri)
            .body(Empty::new())
            .map_err(|e| self.fail(operation, e, unreadable()))?;
        let response = self.client.request(request).await.map_err(|e| {
            let why = if e.is_connect() {
                Text::new("upstream-unreachable")
            } else {
                unreadable()
            };
            self.fail(operation, chain(&e), why)
        })?;
        let status = response.status();
        let body = Limited::new(response.into_body(), BODY_LIMIT)
            .collect()
            .await
            .map_err(|e| self.fail(operation, format!("{} {e}", status.as_u16()), unreadable()))?
            .to_bytes();
        if status != StatusCode::OK {
            // 誤りの答えは `{"status":"error","errorType":…,"error":…}`。型の名だけを記録に書く。
            let kind = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v["errorType"].as_str().map(str::to_owned))
                .unwrap_or_else(|| "（型の名が無い）".to_owned());
            return Err(self.fail(
                operation,
                format!("{} {kind}", status.as_u16()),
                Text::new("upstream-returned").with("status", status.as_u16()),
            ));
        }
        Ok(body)
    }

    fn fail(&self, operation: &str, error: impl std::fmt::Display, why: Text) -> Text {
        tracing::warn!(upstream = NAME, api = self.api, operation, %error, "呼ぶ先に聞けない");
        failed(why)
    }
}

/// 聞けなかった訳。
pub fn failed(why: Text) -> Text {
    Text::new("upstream-failed")
        .with("service", NAME)
        .with("why", why)
}

fn unreadable() -> Text {
    Text::new("upstream-unreadable")
}

/// 誤りと、その訳の鎖。
fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut source = e.source();
    while let Some(e) = source {
        out.push_str(": ");
        out.push_str(&e.to_string());
        source = e.source();
    }
    out
}

/// 答えの `data.result`（`resultType` が `kind` の物）。形が違えば無い。
fn result<'a>(answer: &'a Value, kind: &str) -> Option<&'a Vec<Value>> {
    if answer["status"] != "success" || answer["data"]["resultType"] != kind {
        return None;
    }
    answer["data"]["result"].as_array()
}

/// 系列の label（`__name__` を除く。字でない値が在れば無い）。
fn labels(metric: &Value) -> Option<Labels> {
    let Some(metric) = metric.as_object() else {
        return Some(Labels::new());
    };
    metric
        .iter()
        .filter(|(name, _)| *name != "__name__")
        .map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
        .collect()
}

/// 点 `[時刻, "値"]`。時刻は秒に丸める。形が違えば無い。
fn point(point: &Value) -> Option<(i64, f64)> {
    let [at, value] = point.as_array()?.as_slice() else {
        return None;
    };
    #[allow(clippy::cast_possible_truncation)]
    let at = at.as_f64()?.round() as i64;
    Some((at, value.as_str()?.parse().ok()?))
}

/// `query` の答え（`resultType` が `vector`）を読む。数でない値（`NaN` など）の系列は除く。形が違えば無い。
pub fn parse_vector(body: &[u8]) -> Option<Vec<(Labels, f64)>> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let mut out = Vec::new();
    for one in result(&answer, "vector")? {
        let (_, value) = point(&one["value"])?;
        if value.is_finite() {
            out.push((labels(&one["metric"])?, value));
        }
    }
    Some(out)
}

/// `query_range` の答え（`resultType` が `matrix`）を読む。数でない値の点は除く。形が違えば無い。
pub fn parse_matrix(body: &[u8]) -> Option<Vec<(Labels, Points)>> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let mut out = Vec::new();
    for one in result(&answer, "matrix")? {
        let mut points = Vec::new();
        for value in one["values"].as_array()? {
            let (at, value) = point(value)?;
            if value.is_finite() {
                points.push((at, value));
            }
        }
        out.push((labels(&one["metric"])?, points));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(pairs: &[(&str, &str)]) -> Labels {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn 今の値の答えを読む() {
        let body = br#"{"status":"success","data":{"resultType":"vector","result":[
            {"metric":{"cpu":"1","job":"node"},"value":[1798356230.854,"0.25"]},
            {"metric":{"cpu":"0"},"value":[1798356230.854,"NaN"]},
            {"metric":{},"value":[1798356230.854,"3"]}]}}"#;
        assert_eq!(
            parse_vector(body),
            Some(vec![
                (named(&[("cpu", "1"), ("job", "node")]), 0.25),
                (Labels::new(), 3.0)
            ])
        );
        for odd in [
            &br#"{"status":"error","errorType":"bad_data","error":"x"}"#[..],
            br#"{"status":"success","data":{"resultType":"matrix","result":[]}}"#,
            br#"{"status":"success","data":{"resultType":"vector","result":[{"metric":{},"value":[0]}]}}"#,
            br#"{"status":"success","data":{"resultType":"vector","result":[{"metric":{"a":1},"value":[0,"1"]}]}}"#,
            b"<html>",
        ] {
            assert_eq!(parse_vector(odd), None, "{}", String::from_utf8_lossy(odd));
        }
    }

    #[test]
    fn 点の並びの答えを読む() {
        let body = br#"{"status":"success","data":{"resultType":"matrix","result":[
            {"metric":{"__name__":"node_load1","job":"node"},"values":[[0,"1.5"],[60.0004,"2.25"],[120,"NaN"]]}]}}"#;
        assert_eq!(
            parse_matrix(body),
            Some(vec![(
                named(&[("job", "node")]),
                vec![(0, 1.5), (60, 2.25)]
            )])
        );
        let empty = br#"{"status":"success","data":{"resultType":"matrix","result":[]}}"#;
        assert_eq!(parse_matrix(empty), Some(vec![]));
        for odd in [
            &br#"{"status":"success","data":{"resultType":"vector","result":[]}}"#[..],
            br#"{"status":"success","data":{"resultType":"matrix","result":[{"values":[[0, 1]]}]}}"#,
        ] {
            assert_eq!(parse_matrix(odd), None, "{}", String::from_utf8_lossy(odd));
        }
    }
}
