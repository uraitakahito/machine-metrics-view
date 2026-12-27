//! 2D の計器盤: 今の値の札（CPU・load・メモリ・memory pressure・温度・網・disk）と、container と process の表（[`now`]）、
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
use crate::parts::{boxed, chip, failed, heading, note};
use crate::theme;

/// 古いとみなす長さ（秒）。job は 15 秒ごとに読むので、6 回続けて読めていない。
pub const STALE: i64 = 90;

/// 古さを持つ job の部（名の順）。
pub const PARTS: [&str; 3] = ["container", "pressure", "process"];

/// 札の幅。
const CARD: f32 = 176.0;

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

/// 札 1 つ: 題・節が読めれば `body`、読めなければ訳・古ければ印。
fn card(
    ui: &mut Ui,
    title: String,
    section: &Section<Vec<Sample>>,
    old: bool,
    body: impl FnOnce(&mut Ui, &[Sample]),
) {
    ui.vertical(|ui| {
        ui.set_width(CARD);
        boxed(ui, |ui| {
            ui.set_width(CARD - 28.0);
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

/// 札の大きな字。
fn big(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(22.0).strong());
}

/// 今の値: 札の並びと、container と process の表。
pub fn now(ui: &mut Ui, now: &Now) {
    let old = stale(now);
    ui.horizontal_wrapped(|ui| {
        card(ui, t("card-cpu"), &now.cpu, false, |ui, cores| {
            #[allow(clippy::cast_precision_loss)]
            let mean = cores.iter().map(|c| c.value).sum::<f64>() / cores.len().max(1) as f64;
            big(ui, percent(mean));
            note(ui, t_with("cpu-cores", [("cores", cores.len().into())]));
        });
        card(ui, t("card-load"), &now.load, false, |ui, loads| {
            big(ui, value(loads, "1m").map(load).unwrap_or_default());
            let rest: Vec<String> = loads
                .iter()
                .map(|s| format!("{} {}", s.name, load(s.value)))
                .collect();
            note(ui, rest.join(" / "));
        });
        card(ui, t("card-memory"), &now.memory, false, |ui, memory| {
            let used: f64 = ["active", "wired", "compressed"]
                .iter()
                .filter_map(|name| value(memory, name))
                .sum();
            big(ui, bytes(used));
            if let Some(total) = value(memory, "total") {
                note(ui, t_with("memory-of", [("total", bytes(total).into())]));
            }
            if let Some(swap) = value(memory, "swapUsed") {
                note(ui, t_with("memory-swap", [("swap", bytes(swap).into())]));
            }
        });
        let pressure_old = old.contains(&"pressure");
        card(
            ui,
            t("card-pressure"),
            &now.pressure,
            pressure_old,
            |ui, levels| match value(levels, "level") {
                Some(level) => {
                    let (word, color) = pressure(level);
                    ui.label(RichText::new(word).size(22.0).strong().color(color));
                }
                None => {
                    note(ui, t("no-value"));
                }
            },
        );
        card(
            ui,
            t("card-temperature"),
            &now.temperature,
            false,
            |ui, sensors| match value(sensors, "max") {
                Some(max) => big(ui, celsius(max)),
                None => {
                    note(ui, t("no-value"));
                }
            },
        );
        card(ui, t("card-network"), &now.network, false, |ui, network| {
            let receive = value(network, "receive").unwrap_or_default();
            let transmit = value(network, "transmit").unwrap_or_default();
            big(ui, rate(receive));
            note(
                ui,
                t_with(
                    "network-values",
                    [
                        ("receive", rate(receive).into()),
                        ("transmit", rate(transmit).into()),
                    ],
                ),
            );
        });
        card(ui, t("card-disk"), &now.disk, false, |ui, disk| {
            let read = value(disk, "read").unwrap_or_default();
            let written = value(disk, "written").unwrap_or_default();
            big(ui, rate(read + written));
            note(
                ui,
                t_with(
                    "disk-values",
                    [
                        ("read", rate(read).into()),
                        ("written", rate(written).into()),
                    ],
                ),
            );
        });
    });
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

/// 窓の札（1 時間・24 時間）。押した窓を返す。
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
