//! machine-metrics-view の server: machine-metrics の値（host と container・process の負荷）を見せる画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・アクセス制御の層（`guard.rs`）・`/healthz`・画面を配るパス（`/` と、その script・style・wasm・
//! tab の印。`web.rs`）・画面と一緒に配る物の許しの文（`/licenses/<名>`。`licenses.rs`）。
//! Prometheus を読んで画面の形にして返すエンドポイントは、次の段で足す。data は持たない。鍵も token も持たない。
pub mod config;
mod errors;
mod guard;
mod licenses;
pub mod metrics;
pub mod prometheus;
mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use machine_metrics_view_core::metrics as metrics_core;
use tower_http::compression::CompressionLayer;

pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};

/// 画面の応答に付ける Content-Security-Policy。script と style は、machine-metrics-view 自身が配る file だけを許す。
/// 画面は WebAssembly で配るので、`'wasm-unsafe-eval'` で wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・`<style>` は許さない。
/// 要素の `style` 属性だけは `style-src-attr 'unsafe-inline'` で許す。egui の Web バージョン（eframe 0.38）は、文字の入力を受ける
/// 見えない要素などの位置を `style` 属性に書くため（断ると console に CSP の違反が出る）。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// アクセス制御の層・許しの文のパスの設定（既定は、それぞれの定数。試験は短くする・folder を替える）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
    /// 値を読む Prometheus の聞く先（`http://<host>:<port>`。既定は無し: どの節も「設定されていません」）。
    pub prometheus: Option<String>,
    /// `/api/…` の答えを控える長さ（既定は [`metrics::KEEP`]）。
    pub keep: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
            prometheus: None,
            keep: metrics::KEEP,
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（設定を渡す）。
pub fn app_with(config: Config) -> Router {
    let licenses_dir = Arc::new(config.licenses_dir);
    let values = Arc::new(metrics::Metrics::new(
        config.prometheus.as_deref(),
        config.keep,
    ));
    let for_range = values.clone();
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route(
            licenses::PATH,
            get(move |Path(name): Path<String>| async move {
                licenses::serve(&licenses_dir, &name).await
            }),
        )
        .route(
            "/api/now",
            get(move |RawQuery(raw): RawQuery| async move {
                match window_of(raw.as_deref(), false) {
                    Ok(_) => answer(&*values.now().await),
                    Err(refused) => refused,
                }
            }),
        )
        .route(
            "/api/range",
            get(move |RawQuery(raw): RawQuery| async move {
                match window_of(raw.as_deref(), true) {
                    Ok(window) => answer(&*for_range.range(window).await),
                    Err(refused) => refused,
                }
            }),
        );
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    router
        // 一番内に置く: パスの答え（画面の file・`/healthz` など）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // アクセス制御の層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `/api/…` の引数を読む。受けるのは `/api/range` の `window`（`1h`・`24h`。無ければ `1h`）だけで、ほかの名・2 つ目の
/// `window`・知らない窓は 400。
fn window_of(raw: Option<&str>, range: bool) -> Result<metrics_core::Window, Response> {
    let pairs = machine_metrics_view_core::query::parse(raw.unwrap_or_default());
    let refuse = |key| {
        Err(errors::reply(
            StatusCode::BAD_REQUEST,
            "ValidationException",
            &key,
        ))
    };
    if !range && !pairs.is_empty() {
        return refuse(errors::Text::new("errors.noArguments"));
    }
    if pairs.iter().any(|(name, _)| name != "window") || pairs.len() > 1 {
        return refuse(errors::Text::new("errors.window"));
    }
    match pairs.first() {
        None => Ok(metrics_core::Window::Hour),
        Some((_, value)) => match metrics_core::Window::parse(value) {
            Some(window) => Ok(window),
            None => refuse(errors::Text::new("errors.window")),
        },
    }
}

/// `/api/…` の答え（JSON。控えは server が持つので、ブラウザには控えさせない）。
fn answer(body: &impl serde::Serialize) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        serde_json::to_string(body).unwrap_or_default(),
    )
        .into_response()
}

/// `GET /healthz`: machine-metrics-view 自身が生きているか。Prometheus には依らない。
async fn healthz() -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
        // 埋め込んだ画面が、build した物（built）か、代わりの物（placeholder）か。
        "web": web::KIND,
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
