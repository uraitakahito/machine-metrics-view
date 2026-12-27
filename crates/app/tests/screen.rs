//! 画面（[`App`]）の試験。egui_kittest で部品を名で引いて見る（絵の比べはしない）。
//!
//! 日本語の字は、試験の font に無いので、描けない字を許す（部品は名で引くので、字が描けなくても見られる）。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::harness;
use egui_kittest::kittest::Queryable as _;
use machine_metrics_view_app::{App, Lang, Status};
use machine_metrics_view_core::{NAME, VERSION};

#[test]
fn 上の帯に名と版を出し_盤には読みがまだ無いことを出す() {
    let harness = harness(App::new(Lang::Ja));
    harness.get_by_label(NAME);
    harness.get_by_label(&format!("版 {VERSION}"));
    harness.get_by_label("値の読みは、まだ作っていません。");
}

#[test]
fn 英語でも同じ物を出す() {
    let harness = harness(App::new(Lang::En));
    harness.get_by_label(&format!("Version {VERSION}"));
    harness.get_by_label("Reading the values is not built yet.");
}

#[test]
fn 状態は描けたことと言葉() {
    assert_eq!(
        App::new(Lang::En).status(),
        Status {
            state: "ready",
            lang: "en",
        }
    );
}
