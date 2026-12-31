//! 2D の計器盤: 今の値のパネル（CPU・load・メモリ・memory pressure・温度・ネットワーク・disk）と、container と process の表（[`now`]）、
//! 窓（1 時間・24 時間）の線の図（[`range`]）。
//!
//! 値を集める job（`container`・`pressure`・`process` の部）の最後に読めた時刻が、server の読んだ時刻より [`STALE`] 秒
//! 古い部の節には「古い」を出す（[`stale`]）。host の値（CPU など）は Prometheus が自分で集めるので、古さを持たない。
use egui::{Grid, RichText, Ui};
use machine_metrics_view_core::metrics::{Now, Range, Sample, Series, Window};
use machine_metrics_view_core::section::Section;

use crate::chart::{Chart, Top};
use crate::format::{bytes, celsius, load, percent, rate};
use crate::i18n::{t, t_with};
use crate::parts::{boxed, chip, failed, frame, heading, note};
use crate::theme;

/// 古いとみなす長さ（秒）。job は 15 秒ごとに読むので、6 回続けて読めていない。
pub const STALE: i64 = 90;

/// 古さを持つ job の部（名の順）。
pub const PARTS: [&str; 3] = ["container", "pressure", "process"];

/// パネルの幅（枠の線と余白を含む外の幅）。
const CARD: f32 = 178.0;

/// パネルの中の高さ（題・大きな字・注 2 行が入る）。
const CARD_HEIGHT: f32 = 92.0;

/// 古い部（[`PARTS`] の順）。最後に読めた時刻が無い部も古い。古さの節が読めなければ空（古さを言えない）。
pub fn stale(now: &Now) -> Vec<&'static str> {
    let Some(fresh) = now.fresh.ready() else {
        return Vec::new();
    };
    let at = now.at / 1000;
    PARTS
        .into_iter()
        .filter(|part| {
            #[allow(clippy::cast_possible_truncation)]
            let last = fresh
                .iter()
                .find(|sample| sample.name == *part)
                .map(|sample| sample.value as i64);
            last.is_none_or(|last| at - last > STALE)
        })
        .collect()
}

/// 値 `name` を引く。
fn value(samples: &[Sample], name: &str) -> Option<f64> {
    samples.iter().find(|s| s.name == name).map(|s| s.value)
}

/// 古いことの印。
fn stale_mark(ui: &mut Ui) {
    let text = t_with("stale", [("seconds", STALE.into())]);
    ui.label(RichText::new(text).small().color(theme::WARN));
}

/// パネル 1 つ（枠の線と余白を含む外の幅 `width`）: 題・節が読めれば `body`、読めなければ訳・古ければ印。
fn card(
    ui: &mut Ui,
    width: f32,
    title: String,
    section: &Section<Vec<Sample>>,
    old: bool,
    body: fn(&mut Ui, &[Sample]),
) {
    ui.vertical(|ui| {
        ui.set_width(width);
        boxed(ui, |ui| {
            // 枠の余白と線（左右 15 ずつ）を引いた、中の幅。
            ui.set_width((width - frame().total_margin().sum().x).max(0.0));
            // 中の行の数がパネルごとに違っても、並びの高さを揃える。
            ui.set_min_height(CARD_HEIGHT);
            heading(ui, title);
            match section {
                Section::Ready(samples) => body(ui, samples),
                Section::Failed(why) => failed(ui, why),
            }
            if old {
                stale_mark(ui);
            }
        });
    });
}

/// 幅 `width` に、幅 [`CARD`] のパネル `count` 枚を間 `gap` で並べる時の、行ごとの枚数。1 行に入る枚数から行の数を
/// 決め、行の枚数を揃える（入るのが 6 枚なら、7 枚は 6 と 1 でなく 4 と 3。3 行なら 3・2・2）。
///
/// egui の `horizontal_wrapped` は、中に置いた枠（`ui.vertical`）を折り返さない。並びが幅を越えると、その下の表と線の図まで
/// 越えた幅で組まれ、画面の右で切れる。だから行を自分で分ける。
fn rows(count: usize, width: f32, gap: f32) -> Vec<usize> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = ((width + gap) / (CARD + gap)).floor().max(1.0) as usize;
    let lines = count.div_ceil(fit);
    if lines == 0 {
        return Vec::new();
    }
    // 余りの枚数ぶんの行（上から）に、1 枚ずつ多く置く。
    let (each, extra) = (count / lines, count % lines);
    (0..lines)
        .map(|line| each + usize::from(line < extra))
        .collect()
}

/// 節は読めたが、パネルの値が無い（Prometheus が空の答えを返した）。0 と取り違えないよう、値が無いと出す。
fn missing(ui: &mut Ui) {
    note(ui, t("no-value"));
}

/// 出入りの 2 つの値の和と、それぞれの字（無い方は「—」）。どちらも無ければ無し。
fn pair(samples: &[Sample], a: &str, b: &str) -> Option<(f64, String, String)> {
    let (a, b) = (value(samples, a), value(samples, b));
    if a.is_none() && b.is_none() {
        return None;
    }
    let text = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), rate);
    Some((a.unwrap_or(0.0) + b.unwrap_or(0.0), text(a), text(b)))
}

/// パネルの大きな字。
fn big(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(22.0).strong());
}

/// 今の値: パネルの並びと、container と process の表。
pub fn now(ui: &mut Ui, now: &Now) {
    let old = stale(now);
    type Card<'a> = (
        String,
        &'a Section<Vec<Sample>>,
        bool,
        fn(&mut Ui, &[Sample]),
    );
    let cards: [Card<'_>; 7] = [
        (t("card-cpu"), &now.cpu, false, |ui, cores| {
            if cores.is_empty() {
                return missing(ui);
            }
            #[allow(clippy::cast_precision_loss)]
            let mean = cores.iter().map(|c| c.value).sum::<f64>() / cores.len() as f64;
            big(ui, percent(mean));
            note(ui, t_with("cpu-cores", [("cores", cores.len().into())]));
        }),
        (t("card-load"), &now.load, false, |ui, loads| {
            let Some(one) = value(loads, "1m") else {
                return missing(ui);
            };
            big(ui, load(one));
            let rest: Vec<String> = loads
                .iter()
                .map(|s| format!("{} {}", s.name, load(s.value)))
                .collect();
            note(ui, rest.join(" / "));
        }),
        (t("card-memory"), &now.memory, false, |ui, memory| {
            let used: Vec<f64> = ["active", "wired", "compressed"]
                .iter()
                .filter_map(|name| value(memory, name))
                .collect();
            if used.is_empty() {
                return missing(ui);
            }
            big(ui, bytes(used.iter().sum()));
            if let Some(total) = value(memory, "total") {
                note(ui, t_with("memory-of", [("total", bytes(total).into())]));
            }
            if let Some(swap) = value(memory, "swapUsed") {
                note(ui, t_with("memory-swap", [("swap", bytes(swap).into())]));
            }
        }),
        (
            t("card-pressure"),
            &now.pressure,
            old.contains(&"pressure"),
            |ui, levels| {
                let Some(level) = value(levels, "level") else {
                    return missing(ui);
                };
                let (word, color) = pressure(level);
                ui.label(RichText::new(word).size(22.0).strong().color(color));
            },
        ),
        (
            t("card-temperature"),
            &now.temperature,
            false,
            |ui, sensors| {
                let Some(max) = value(sensors, "max") else {
                    return missing(ui);
                };
                big(ui, celsius(max));
            },
        ),
        (t("card-network"), &now.network, false, |ui, network| {
            let Some((sum, receive, transmit)) = pair(network, "receive", "transmit") else {
                return missing(ui);
            };
            big(ui, rate(sum));
            note(
                ui,
                t_with(
                    "network-values",
                    [("receive", receive.into()), ("transmit", transmit.into())],
                ),
            );
        }),
        (t("card-disk"), &now.disk, false, |ui, disk| {
            let Some((sum, read, written)) = pair(disk, "read", "written") else {
                return missing(ui);
            };
            big(ui, rate(sum));
            note(
                ui,
                t_with(
                    "disk-values",
                    [("read", read.into()), ("written", written.into())],
                ),
            );
        }),
    ];
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let mut cards = cards.into_iter();
    for count in rows(cards.len(), width, gap) {
        ui.horizontal(|ui| {
            for (title, section, old, body) in cards.by_ref().take(count) {
                card(ui, CARD.min(width), title, section, old, body);
            }
        });
    }
    ui.add_space(12.0);
    ui.columns(2, |columns| {
        boxed(&mut columns[0], |ui| {
            heading(ui, t("containers"));
            if old.contains(&"container") {
                stale_mark(ui);
            }
            containers(ui, now);
        });
        boxed(&mut columns[1], |ui| {
            heading(ui, t("processes"));
            if old.contains(&"process") {
                stale_mark(ui);
            }
            match &now.processes {
                Section::Ready(processes) => table(ui, "processes", processes, None),
                Section::Failed(why) => failed(ui, why),
            }
        });
    });
}

/// memory pressure の段（1・2・4）の字と色。
fn pressure(level: f64) -> (String, egui::Color32) {
    if level >= 4.0 {
        (t("pressure-critical"), theme::BAD)
    } else if level >= 2.0 {
        (t("pressure-warn"), theme::WARN)
    } else {
        (t("pressure-normal"), theme::GOOD)
    }
}

/// container の表（CPU の多い順。メモリは同じ組の値）。
fn containers(ui: &mut Ui, now: &Now) {
    match (&now.containers, &now.container_memory) {
        (Section::Ready(cpu), Section::Ready(memory)) => {
            table(ui, "containers", cpu, Some(memory.as_slice()));
        }
        (Section::Ready(cpu), Section::Failed(why)) => {
            failed(ui, why);
            table(ui, "containers", cpu, None);
        }
        (Section::Failed(why), _) => failed(ui, why),
    }
}

/// 名・CPU・（あれば）メモリの表。
fn table(ui: &mut Ui, id: &str, cpu: &[Sample], memory: Option<&[Sample]>) {
    if cpu.is_empty() {
        note(ui, t("no-value"));
        return;
    }
    Grid::new(id).striped(true).num_columns(3).show(ui, |ui| {
        ui.label(RichText::new(t("column-name")).small().color(theme::MUTE));
        ui.label(RichText::new(t("column-cpu")).small().color(theme::MUTE));
        if memory.is_some() {
            ui.label(RichText::new(t("column-memory")).small().color(theme::MUTE));
        }
        ui.end_row();
        for one in cpu {
            ui.label(one.name.as_str());
            ui.label(percent(one.value));
            if let Some(memory) = memory {
                ui.label(value(memory, &one.name).map(bytes).unwrap_or_default());
            }
            ui.end_row();
        }
    });
}

/// 期間の切り替えボタン（1 時間・24 時間）。押した窓を返す。
pub fn windows(ui: &mut Ui, chosen: Window) -> Option<Window> {
    let mut picked = None;
    ui.horizontal(|ui| {
        heading(ui, t("charts"));
        for window in Window::ALL {
            let label = match window {
                Window::Hour => t("window-hour"),
                Window::Day => t("window-day"),
            };
            if chip(ui, label, window == chosen) && window != chosen {
                picked = Some(window);
            }
        }
    });
    picked
}

/// 線の図の並び。
pub fn range(ui: &mut Ui, range: &Range) {
    let span = (range.start, range.end);
    type Make<'a> = (
        String,
        &'a Section<Vec<Series>>,
        fn(&str) -> String,
        Top,
        fn(f64) -> String,
    );
    let charts: [Make<'_>; 7] = [
        (
            t("chart-cpu"),
            &range.cpu,
            core_name,
            Top::Fixed(1.0),
            percent,
        ),
        (t("chart-load"), &range.load, same, Top::Most, load),
        (
            t("chart-memory"),
            &range.memory,
            memory_name,
            Top::Most,
            bytes,
        ),
        (
            t("chart-network"),
            &range.network,
            flow_name,
            Top::Most,
            rate,
        ),
        (t("chart-disk"), &range.disk, flow_name, Top::Most, rate),
        (
            t("chart-containers"),
            &range.containers,
            same,
            Top::Most,
            percent,
        ),
        (
            t("chart-container-memory"),
            &range.container_memory,
            same,
            Top::Most,
            bytes,
        ),
    ];
    let mut charts = charts.into_iter();
    while let Some(left) = charts.next() {
        let right = charts.next();
        ui.columns(2, |columns| {
            for (ui, chart) in columns.iter_mut().zip([Some(left), right]) {
                let Some((title, section, name, top, label)) = chart else {
                    continue;
                };
                boxed(ui, |ui| {
                    heading(ui, title);
                    match section {
                        Section::Ready(series) => Chart {
                            span,
                            step: range.step,
                            series: series.iter().map(|s| (s, name(&s.name))).collect(),
                            top,
                            label,
                        }
                        .show(ui, 140.0),
                        Section::Failed(why) => failed(ui, why),
                    }
                });
            }
        });
        ui.add_space(8.0);
    }
}

fn same(name: &str) -> String {
    name.to_owned()
}

fn core_name(name: &str) -> String {
    t_with("core", [("core", name.to_owned().into())])
}

fn memory_name(name: &str) -> String {
    match name {
        "active" => t("memory-active"),
        "wired" => t("memory-wired"),
        "compressed" => t("memory-compressed"),
        "total" => t("memory-total"),
        "swapUsed" => t("memory-swap-used"),
        other => other.to_owned(),
    }
}

fn flow_name(name: &str) -> String {
    match name {
        "receive" => t("flow-receive"),
        "transmit" => t("flow-transmit"),
        "read" => t("flow-read"),
        "written" => t("flow-written"),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use egui::vec2;
    use egui_kittest::kittest::Queryable as _;

    use super::*;

    fn samples(values: &[(&str, f64)]) -> Section<Vec<Sample>> {
        Section::Ready(
            values
                .iter()
                .map(|(name, value)| Sample {
                    name: (*name).to_owned(),
                    value: *value,
                })
                .collect(),
        )
    }

    /// パネルがみな値を持つ読み（container と process の表も埋める）。
    fn full() -> Now {
        let names: Vec<String> = (0..10).map(|i| format!("sample-{i:02}.box")).collect();
        let list: Vec<(&str, f64)> = names.iter().map(|n| (n.as_str(), 0.1)).collect();
        Now {
            at: 1_000_000,
            cpu: samples(&[("0", 0.2), ("1", 0.4)]),
            load: samples(&[("1m", 2.5), ("5m", 4.9), ("15m", 3.4)]),
            memory: samples(&[
                ("active", 6e9),
                ("wired", 3e9),
                ("compressed", 2e9),
                ("total", 1.7e10),
                ("swapUsed", 1e9),
            ]),
            pressure: samples(&[("level", 1.0)]),
            temperature: samples(&[("max", 56.0)]),
            network: samples(&[("receive", 1.7e6), ("transmit", 4.6e5)]),
            disk: samples(&[("read", 1.5e6), ("written", 5.8e5)]),
            containers: samples(&list),
            container_memory: samples(&list),
            processes: samples(&list),
            fresh: samples(&[
                ("container", 990.0),
                ("pressure", 990.0),
                ("process", 990.0),
            ]),
        }
    }

    #[test]
    fn パネルは幅に入る枚数で行を分け_行の枚数を揃える() {
        let gap = 8.0;
        // 7 枚が 1 行に入るのは、7 × 178 + 6 × 8 = 1294 から。
        assert_eq!(rows(7, 1294.0, gap), [7]);
        assert_eq!(rows(7, 1904.0, gap), [7]);
        // 6 枚しか入らない（1280px の窓から余白を引いた 1264 も）。6 と 1 でなく 4 と 3。
        assert_eq!(rows(7, 1293.0, gap), [4, 3]);
        assert_eq!(rows(7, 1264.0, gap), [4, 3]);
        assert_eq!(rows(7, 944.0, gap), [4, 3]);
        // 4 枚が入るのは 4 × 178 + 3 × 8 = 736 から。3 枚なら 3 行で、3・2・2。
        assert_eq!(rows(7, 736.0, gap), [4, 3]);
        assert_eq!(rows(7, 735.0, gap), [3, 2, 2]);
        // 1 枚も入らない幅でも、1 行に 1 枚は置く。
        assert_eq!(rows(7, 100.0, gap), [1; 7]);
        assert!(rows(0, 1280.0, gap).is_empty());
    }

    /// 描いた今の値。
    struct Drawn {
        /// 描く前に使えた所の右の端。
        edge: f32,
        /// 描いた物（パネルの並びと、その下の表）の右の端。
        right: f32,
        /// パネルの題「Load」と「Disk」の位置。
        load: egui::Rect,
        disk: egui::Rect,
    }

    /// 幅 `width` の窓（画面と同じく、左右に 8px の余白がある）に、今の値を描く。
    fn drawn(width: f32) -> Drawn {
        let edges = Rc::new(Cell::new((0.0, 0.0)));
        let seen = Rc::clone(&edges);
        let read = full();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(width, 1200.0))
            .build_ui(move |ui| {
                // 試験の font は英数字だけ（日本語の字は、web ではブラウザが描いて補う）なので、英語の字で描く。
                crate::i18n::set(crate::i18n::Lang::En);
                let edge = ui.max_rect().right();
                now(ui, &read);
                seen.set((edge, ui.min_rect().right()));
            });
        harness.run();
        let (edge, right) = edges.get();
        Drawn {
            edge,
            right,
            load: harness.get_by_label("Load").rect(),
            disk: harness.get_by_label("Disk").rect(),
        }
    }

    #[test]
    fn 今の値は_どの幅でも右へはみ出さない() {
        // 窓の幅で、1 行と 2 行の境（使える幅 1294・1293）、1280、2 行と 3 行の境（使える幅 736・735）。
        for width in [1310.0, 1309.0, 1280.0, 960.0, 752.0, 751.0, 600.0] {
            let drawn = drawn(width);
            // パネルの並びも、その下の表も、使える所の右の端を越えない（越えると、下の列が越えた幅で組まれる）。
            assert!(
                drawn.right <= drawn.edge,
                "{width}: {} > {}",
                drawn.right,
                drawn.edge
            );
        }
        // 1 枚も入らない窓でも、パネルは幅に縮める（下の表は名と数の列を縮めないので、ここでは見ない）。
        let drawn = drawn(150.0);
        assert!(drawn.disk.right() <= drawn.edge, "{:?}", drawn.disk);
    }

    #[test]
    fn 境の幅で_disk_は_1_行目か_2_行目に並ぶ() {
        let one = drawn(1310.0);
        assert!(
            (one.disk.top() - one.load.top()).abs() < 1.0,
            "{:?} {:?}",
            one.load,
            one.disk
        );
        let two = drawn(1309.0);
        assert!(
            two.disk.top() > two.load.bottom(),
            "{:?} {:?}",
            two.load,
            two.disk
        );
    }
}
