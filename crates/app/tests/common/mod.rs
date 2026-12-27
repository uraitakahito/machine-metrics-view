//! 画面の試験に共通の道具。
// 試験の file ごとに、使う物が違う。
#![allow(dead_code)]

use egui_kittest::Harness;
use machine_metrics_view_app::App;

/// 画面を、試験の枠に載せる。日本語の字は試験の font に無いので、幅は見ない。
pub fn harness(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    harness.run();
    harness
}
