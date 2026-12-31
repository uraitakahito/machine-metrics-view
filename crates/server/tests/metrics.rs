//! 画面に値を返すエンドポイント（`GET /api/now`・`GET /api/range`）を、偽の Prometheus を相手に見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::routing::get;
use common::{Fake, NOWHERE, app_with, get as request, json, read, send};
use machine_metrics_view::Config;
use machine_metrics_view::metrics::ALL;
use machine_metrics_view_core::metrics::{Now, Range, Sample, Series};
use machine_metrics_view_core::query;
use machine_metrics_view_core::section::Section;
use machine_metrics_view_core::text::Text;

/// 系列 1 つ（label 1 つ）の JSON。
fn metric(label: &str, value: &str) -> String {
    if label.is_empty() {
        "{}".to_owned()
    } else {
        format!(r#"{{"{label}":"{value}","job":"node"}}"#)
    }
}

/// 問い `promql` の、名（label の値）ごとの値。
fn found(promql: &str) -> (&'static str, Vec<(&'static str, f64)>) {
    if promql.contains("node_cpu_seconds_total") {
        (
            "cpu",
            vec![("10", 0.1), ("2", 0.2), ("0", 0.5), ("1", 0.25)],
        )
    } else if promql.starts_with("topk(12, ") {
        ("id", vec![("b.box", 0.5), ("a.box", 0.9), ("c.box", 0.1)])
    } else if promql.contains("machine_metrics_container_cpu_seconds_total") {
        (
            "id",
            vec![
                ("d.box", 0.7),
                ("c.box", 0.1),
                ("b.box", 0.5),
                ("a.box", 0.9),
            ],
        )
    } else if promql.contains("machine_metrics_container_memory_usage_bytes") {
        (
            "id",
            vec![
                ("d.box", 4e6),
                ("a.box", 1e6),
                ("c.box", 3e6),
                ("b.box", 2e6),
            ],
        )
    } else if promql.starts_with("topk(10, ") {
        ("name", vec![("shell", 0.01), ("server", 0.3)])
    } else if promql.contains("last_success") {
        (
            "part",
            vec![("process", 1_798_356_200.0), ("container", 1_798_356_210.0)],
        )
    } else {
        ("", vec![("", 1.5)])
    }
}

/// 偽の Prometheus。問いの字で、決めた系列を返す。
async fn prometheus() -> Fake {
    prometheus_after(Duration::ZERO).await
}

/// 問いごとに `wait` だけ待ってから答える偽の Prometheus。
async fn prometheus_after(wait: Duration) -> Fake {
    let routes = Router::new()
        .route(
            "/api/v1/query",
            get(move |RawQuery(raw): RawQuery| async move {
                tokio::time::sleep(wait).await;
                let pairs = query::parse(&raw.unwrap_or_default());
                let (label, values) = found(query::one(&pairs, "query").unwrap());
                let result: Vec<String> = values
                    .iter()
                    .map(|(name, value)| {
                        format!(r#"{{"metric":{},"value":[1798356230.5,"{value}"]}}"#, metric(label, name))
                    })
                    .collect();
                json(
                    StatusCode::OK,
                    &format!(
                        r#"{{"status":"success","data":{{"resultType":"vector","result":[{}]}}}}"#,
                        result.join(",")
                    ),
                )
            }),
        )
        .route(
            "/api/v1/query_range",
            get(move |RawQuery(raw): RawQuery| async move {
                tokio::time::sleep(wait).await;
                let pairs = query::parse(&raw.unwrap_or_default());
                let (label, values) = found(query::one(&pairs, "query").unwrap());
                let start = query::one(&pairs, "start").unwrap();
                let result: Vec<String> = values
                    .iter()
                    .map(|(name, value)| {
                        format!(
                            r#"{{"metric":{},"values":[[{start},"{value}"],[{start}.0001,"NaN"]]}}"#,
                            metric(label, name)
                        )
                    })
                    .collect();
                json(
                    StatusCode::OK,
                    &format!(
                        r#"{{"status":"success","data":{{"resultType":"matrix","result":[{}]}}}}"#,
                        result.join(",")
                    ),
                )
            }),
        );
    Fake::start(routes).await
}

fn config(prometheus: &str) -> Config {
    Config {
        prometheus: Some(prometheus.to_owned()),
        ..Config::default()
    }
}

/// 偽の Prometheus が受けた問い（path と、引数の名と値）。
fn asked(fake: &Fake) -> Vec<(String, Vec<(String, String)>)> {
    fake.seen()
        .into_iter()
        .map(|seen| {
            let (path, raw) = seen.uri.split_once('?').unwrap();
            (path.to_owned(), query::parse(raw))
        })
        .collect()
}

fn names(samples: &Section<Vec<Sample>>) -> Vec<&str> {
    samples
        .ready()
        .unwrap()
        .iter()
        .map(|s| s.name.as_str())
        .collect()
}

fn series_names(series: &Section<Vec<Series>>) -> Vec<&str> {
    series
        .ready()
        .unwrap()
        .iter()
        .map(|s| s.name.as_str())
        .collect()
}

/// どの問いも、表の決めた字（`range` なら窓の物）。
fn only_table(
    fake: &Fake,
    pick: impl Fn(&machine_metrics_view::metrics::Ask) -> Vec<Option<&'static str>>,
) {
    let table: Vec<&str> = ALL
        .iter()
        .flat_map(|asks| asks.iter().flat_map(&pick).flatten())
        .collect();
    for (_, pairs) in asked(fake) {
        let promql = query::one(&pairs, "query").unwrap();
        assert!(table.contains(&promql), "表に無い問い: {promql}");
    }
}

#[tokio::test]
async fn 今の値を節ごとに読み_container_は上位の組だけ() {
    let fake = prometheus().await;
    let now: Now = read(&app_with(config(&fake.url())), "/api/now").await;
    // コアは番号の順。
    assert_eq!(names(&now.cpu), ["0", "1", "2", "10"]);
    assert_eq!(names(&now.load), ["1m", "5m", "15m"]);
    assert_eq!(
        names(&now.memory),
        ["active", "wired", "compressed", "total", "swapUsed"]
    );
    assert_eq!(
        now.pressure.ready().unwrap(),
        &[Sample {
            name: "level".into(),
            value: 1.5
        }]
    );
    assert_eq!(names(&now.network), ["receive", "transmit"]);
    assert_eq!(names(&now.disk), ["read", "written"]);
    // container は CPU の多い順。メモリは同じ組を同じ順で（組の外の d.box は出さない）。
    assert_eq!(names(&now.containers), ["a.box", "b.box", "c.box"]);
    assert_eq!(names(&now.container_memory), ["a.box", "b.box", "c.box"]);
    assert_eq!(now.container_memory.ready().unwrap()[0].value, 1e6);
    assert_eq!(names(&now.processes), ["server", "shell"]);
    assert_eq!(names(&now.fresh), ["container", "process"]);
    // 送ったのは今の値の問いだけで、どれも表の字。
    assert!(asked(&fake).iter().all(|(path, _)| path == "/api/v1/query"));
    assert_eq!(
        asked(&fake).len(),
        ALL.iter().map(|asks| asks.len()).sum::<usize>()
    );
    only_table(&fake, |ask| vec![ask.now]);
}

#[tokio::test]
async fn 窓ごとに決めた問いと点の間で読む() {
    for (window, step, points) in [("1h", 15, 240), ("24h", 300, 288)] {
        let fake = prometheus().await;
        let app = app_with(config(&fake.url()));
        let range: Range = read(&app, &format!("/api/range?window={window}")).await;
        assert_eq!(range.window.as_str(), window);
        assert_eq!(range.step, step);
        assert_eq!((range.end - range.start) / step + 1, points);
        assert_eq!(range.end % step, 0);
        assert_eq!(series_names(&range.cpu), ["0", "1", "2", "10"]);
        // 数でない点は除く。
        assert_eq!(range.load.ready().unwrap()[0].points, [(range.start, 1.5)]);
        // container は `/api/now` の組だけを、その順で。
        assert_eq!(series_names(&range.containers), ["a.box", "b.box", "c.box"]);
        assert_eq!(
            series_names(&range.container_memory),
            ["a.box", "b.box", "c.box"]
        );
        let ranged: Vec<_> = asked(&fake)
            .into_iter()
            .filter(|(path, _)| path == "/api/v1/query_range")
            .collect();
        assert!(!ranged.is_empty());
        for (_, pairs) in &ranged {
            assert_eq!(query::one(pairs, "step"), Some(step.to_string().as_str()));
            assert_eq!(
                query::one(pairs, "start"),
                Some(range.start.to_string().as_str())
            );
            assert_eq!(
                query::one(pairs, "end"),
                Some(range.end.to_string().as_str())
            );
            let promql = query::one(pairs, "query").unwrap();
            if window == "24h" {
                assert!(!promql.contains("[1m]"), "{promql}");
            }
        }
        only_table(&fake, |ask| vec![ask.now, ask.hour, ask.day]);
    }
}

#[tokio::test]
async fn 答えは控え_控えの間は聞き直さない() {
    let fake = prometheus().await;
    let app = app_with(config(&fake.url()));
    let _: Now = read(&app, "/api/now").await;
    let once = fake.seen().len();
    let _: Now = read(&app, "/api/now").await;
    assert_eq!(fake.seen().len(), once);
    // 控えない設定なら、毎回聞く。
    let fake = prometheus().await;
    let app = app_with(Config {
        keep: Duration::ZERO,
        ..config(&fake.url())
    });
    let _: Now = read(&app, "/api/now").await;
    let _: Now = read(&app, "/api/now").await;
    assert_eq!(fake.seen().len(), 2 * once);
}

fn why(section: &Section<Vec<Sample>>) -> &Text {
    section.failed().unwrap_or_else(|| panic!("{section:?}"))
}

#[tokio::test]
async fn 聞く先が無ければ_どの節も設定されていないの訳() {
    let app = app_with(Config::default());
    let now: Now = read(&app, "/api/now").await;
    for section in [&now.cpu, &now.memory, &now.containers, &now.fresh] {
        assert_eq!(why(section).key(), Some("prometheus-unset"));
    }
    let range: Range = read(&app, "/api/range").await;
    assert_eq!(range.window.as_str(), "1h");
    assert_eq!(range.cpu.failed().unwrap().key(), Some("prometheus-unset"));
}

#[tokio::test]
async fn 聞けなければ_その訳を節に書く() {
    let now: Now = read(&app_with(config(NOWHERE)), "/api/now").await;
    let failed = why(&now.load);
    assert_eq!(failed.key(), Some("upstream-failed"));
    assert_eq!(
        failed.value("why"),
        Some(&Text::new("upstream-unreachable").into())
    );
    // Prometheus が誤りを返した時は、その status。
    let fake = Fake::start(Router::new().fallback(|| async {
        json(
            StatusCode::BAD_REQUEST,
            r#"{"status":"error","errorType":"bad_data","error":"x"}"#,
        )
    }))
    .await;
    let now: Now = read(&app_with(config(&fake.url())), "/api/now").await;
    assert_eq!(
        why(&now.cpu).value("why"),
        Some(
            &Text::new("upstream-returned")
                .with("status", 400_u16)
                .into()
        )
    );
}

#[tokio::test]
async fn 知らない引数と窓は_400() {
    let app = app_with(Config::default());
    for path in [
        "/api/range?window=7d",
        "/api/range?window=1h&window=24h",
        "/api/range?x=1",
        "/api/now?window=1h",
    ] {
        let (status, headers, body) = send(&app, request(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        assert_eq!(
            common::error_type(&headers),
            "ValidationException",
            "{path}"
        );
    }
}

#[tokio::test]
async fn 遅い時も_問いを並べて送り_上限より前に答える() {
    let fake = prometheus_after(Duration::from_millis(1500)).await;
    let app = app_with(config(&fake.url()));
    let begun = Instant::now();
    let range: Range = read(&app, "/api/range?window=24h").await;
    assert!(
        begun.elapsed() < Duration::from_secs(4),
        "{:?}",
        begun.elapsed()
    );
    assert_eq!(series_names(&range.containers), ["a.box", "b.box", "c.box"]);
    assert!(range.memory.ready().is_some());
}

#[tokio::test]
async fn 節が上限を過ぎれば時間切れの訳で答え_控える() {
    let fake = prometheus_after(Duration::from_secs(6)).await;
    let app = app_with(config(&fake.url()));
    let begun = Instant::now();
    let now: Now = read(&app, "/api/now").await;
    assert!(
        begun.elapsed() < Duration::from_secs(5),
        "{:?}",
        begun.elapsed()
    );
    assert_eq!(
        why(&now.memory).value("why"),
        Some(&Text::new("upstream-slow").into())
    );
    // 控えの間は、聞き直さない。
    let asked = fake.seen().len();
    let _: Now = read(&app, "/api/now").await;
    assert_eq!(fake.seen().len(), asked);
}
