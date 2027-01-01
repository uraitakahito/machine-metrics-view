//! 画面（[`App`]）の試験。egui_kittest で部品を名で引いて見る（絵の比べはしない）。
//!
//! 日本語の字は、試験の font に無いので、描けない字を許す（部品は名で引くので、字が描けなくても見られる）。値も名も作り物。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::{answer, harness};
use egui_kittest::kittest::Queryable as _;
use machine_metrics_view_app::{App, Effect, Failure, Lang, STALE, Status};
use machine_metrics_view_core::metrics::{Now, Range, Sample, Series, Window};
use machine_metrics_view_core::problem::Problem;
use machine_metrics_view_core::section::Section;
use machine_metrics_view_core::text::Text;
use machine_metrics_view_core::{NAME, VERSION};

/// 2026-12-26 10:00:00（UTC）。
const AT: i64 = 1_798_279_200_000;

fn samples(pairs: &[(&str, f64)]) -> Section<Vec<Sample>> {
    Section::Ready(
        pairs
            .iter()
            .map(|(name, value)| Sample {
                name: (*name).to_owned(),
                value: *value,
            })
            .collect(),
    )
}

/// 作り物の今の値。job の部 `old` だけ、最後に読めた時刻が古い。
#[allow(clippy::cast_precision_loss)]
fn now(old: &[&str]) -> Now {
    let fresh = |part: &str| {
        let ago = if old.contains(&part) { STALE + 1 } else { 10 };
        (AT / 1000 - ago) as f64
    };
    Now {
        at: AT,
        cpu: samples(&[("0", 0.5), ("1", 0.25), ("2", 0.75), ("3", 0.5)]),
        load: samples(&[("1m", 1.25), ("5m", 1.0), ("15m", 0.75)]),
        memory: samples(&[
            ("active", 4.0 * GIB),
            ("wired", 2.0 * GIB),
            ("compressed", 1.0 * GIB),
            ("total", 16.0 * GIB),
            ("swapUsed", 0.5 * GIB),
        ]),
        pressure: samples(&[("level", 2.0)]),
        temperature: samples(&[("max", 47.6)]),
        network: samples(&[("receive", 1024.0), ("transmit", 2048.0)]),
        disk: samples(&[("read", 0.0), ("written", 4096.0)]),
        containers: samples(&[("sample-01.box", 0.4), ("sample-02.box", 0.1)]),
        container_memory: samples(&[("sample-02.box", 64.0 * MIB), ("sample-01.box", GIB)]),
        processes: samples(&[("alpha", 0.3), ("(other)", 0.2)]),
        fresh: samples(&[
            ("container", fresh("container")),
            ("pressure", fresh("pressure")),
            ("process", fresh("process")),
        ]),
    }
}

const MIB: f64 = 1024.0 * 1024.0;
const GIB: f64 = 1024.0 * MIB;

fn range(window: Window) -> Range {
    let (start, end) = window.span(AT / 1000);
    let series = |name: &str| Series {
        name: name.to_owned(),
        points: vec![(start, 0.25), (end, 0.5)],
    };
    let all = |names: &[&str]| Section::Ready(names.iter().map(|n| series(n)).collect());
    Range {
        window,
        start,
        end,
        step: window.step(),
        cpu: all(&["0", "1"]),
        load: all(&["1m"]),
        memory: all(&["active"]),
        pressure: all(&["level"]),
        temperature: all(&["max"]),
        network: all(&["receive", "transmit"]),
        disk: all(&["read", "written"]),
        containers: all(&["sample-01.box"]),
        container_memory: Section::Failed(Text::new("upstream-slow")),
    }
}

fn json<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(value).unwrap())
}

/// 開いて、初めの読みに答えた画面。
fn opened(location: &str, now: Result<Vec<u8>, Failure>) -> App {
    let mut app = App::new(Lang::Ja, location);
    let effects = app.take_effects();
    let window = if location.contains("24h") {
        Window::Day
    } else {
        Window::Hour
    };
    answer(&mut app, &effects, "/api/now", now);
    let url = format!("/api/range?window={}", window.as_str());
    answer(&mut app, &effects, &url, json(&range(window)));
    app
}

#[test]
fn 上の帯に名とバージョンと読んだ時刻を出す() {
    let harness = harness(opened("/", json(&now(&[]))));
    harness.get_by_label(NAME);
    harness.get_by_label(&format!("バージョン {VERSION}"));
    harness.get_by_label("2026-12-26 19:00:00 に読んだ値");
}

#[test]
fn パネルに今の値を出す() {
    let harness = harness(opened("/", json(&now(&[]))));
    for label in [
        "50%",
        "4 コアの平均",
        "1.25",
        "1m 1.25 / 5m 1.00 / 15m 0.75",
        "7.0 GiB",
        "全部で 16 GiB",
        "swap 512 MiB",
        "注意",
        "48 °C",
        "3.0 KiB/s",
        "受け 1.0 KiB/s・送り 2.0 KiB/s",
        "4.0 KiB/s",
        "読み 0 B/s・書き 4.0 KiB/s",
    ] {
        harness.get_by_label(label);
    }
}

#[test]
fn 節が読めても値が無いパネルは_0_でなく値が無いと出す() {
    let mut empty = now(&[]);
    for section in [
        &mut empty.cpu,
        &mut empty.load,
        &mut empty.memory,
        &mut empty.pressure,
        &mut empty.temperature,
        &mut empty.network,
        &mut empty.disk,
    ] {
        *section = Section::Ready(Vec::new());
    }
    let blank = harness(opened("/", json(&empty)));
    assert_eq!(blank.query_all_by_label("値がありません").count(), 7);
    assert!(blank.query_by_label("0 B/s").is_none());
    // 2 つの値の片方だけが無ければ、その値だけ「—」。
    let mut half = now(&[]);
    half.network = samples(&[("transmit", 2048.0)]);
    harness(opened("/", json(&half))).get_by_label("受け —・送り 2.0 KiB/s");
}

#[test]
fn 表は_container_の_cpu_とメモリと_process_の_cpu() {
    let harness = harness(opened("/", json(&now(&[]))));
    // container の名は、表と、container の CPU の図の凡例の 2 か所に出る。
    assert_eq!(harness.query_all_by_label("sample-01.box").count(), 2);
    for label in [
        "40%",
        "1.0 GiB",
        "sample-02.box",
        "64 MiB",
        "alpha",
        "(other)",
        "30%",
    ] {
        harness.get_by_label(label);
    }
}

#[test]
fn 線の図は節ごとに出し_聞けなかった節は訳を出す() {
    let harness = harness(opened("/", json(&now(&[]))));
    for label in ["CPU（コアごと）", "コア 0", "コア 1", "受け", "書き"] {
        harness.get_by_label(label);
    }
    harness.get_by_label("時間内に答えがありません");
}

#[test]
fn 古い_job_の部の節に印を出す() {
    let app = opened("/", json(&now(&["process", "pressure"])));
    assert_eq!(app.status().stale, "pressure,process");
    let old = harness(app);
    let mark = format!("古い値（{STALE} 秒より長く読めていません）");
    assert_eq!(old.query_all_by_label(&mark).count(), 2);
    let fresh = harness(opened("/", json(&now(&[]))));
    assert!(fresh.query_by_label(&mark).is_none());
}

#[test]
fn 読めなければ訳と読み直すを出し_押すと読み直す() {
    let body = serde_json::to_vec(&Problem::new(Text::new("upstream-unreachable"))).unwrap();
    let mut harness = harness(opened("/", Err(Failure::Answered { status: 503, body })));
    harness.get_by_label("つながりません");
    harness.get_by_label("読み直す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Fetch(f) if f.url == "/api/now"))
    );
}

#[test]
fn 期間の切り替えボタンを押すと_24_時間の点を読む() {
    let mut harness = harness(opened("/", json(&now(&[]))));
    harness.get_by_label("24 時間").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push("/?window=24h".into()));
    assert!(matches!(&effects[1], Effect::Fetch(f) if f.url == "/api/range?window=24h"));
    assert_eq!(harness.state().status().window, "24h");
}

#[test]
fn 英語でも同じ物を出す() {
    let mut app = App::new(Lang::En, "/");
    let effects = app.take_effects();
    answer(&mut app, &effects, "/api/now", json(&now(&[])));
    let harness = harness(app);
    harness.get_by_label(&format!("Version {VERSION}"));
    harness.get_by_label("Mean of 4 cores");
    harness.get_by_label("Warning");
}

#[test]
fn 状態は窓と読みと古さ() {
    let app = opened("/?window=24h", json(&now(&["container"])));
    assert_eq!(
        app.status(),
        Status {
            state: "ready",
            lang: "ja",
            window: "24h",
            now: "ready",
            range: "ready",
            stale: "container".into(),
            // まだ描いていない。
            glow: 0,
        }
    );
    let waiting = App::new(Lang::En, "/");
    assert_eq!(
        (waiting.status().now, waiting.status().stale.as_str()),
        ("loading", "")
    );
}

#[test]
fn 光のグラフィックは今の値を読めたら描き_物の数を状態に出す() {
    let lit = harness(opened("/", json(&now(&[]))));
    lit.get_by_label("光のグラフィック");
    // 地 1・柱 4（コア 4 つ）・尾 4（1 回ぶん）・環 1・粒 2。
    assert_eq!(lit.state().status().glow, 12);
    // 今の値を読めていなければ、描かない。
    let waiting = harness(App::new(Lang::Ja, "/"));
    assert!(waiting.query_by_label("光のグラフィック").is_none());
    assert_eq!(waiting.state().status().glow, 0);
}

#[test]
fn memory_pressure_が注意より上なら間を置いて描き直し_動きを減らす設定では止まる() {
    let mut app = opened("/", json(&now(&[])));
    app.tick(AT);
    // 脈は毎フレームでなく、間を置く。
    assert!(app.next_frame().is_some_and(|ms| ms > 0));
    app.set_calm(true);
    assert_eq!(app.next_frame(), None);
}
