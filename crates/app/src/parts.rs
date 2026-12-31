//! 画面の小さい部品: 読んだ物の出し方・節の枠・見出しと注・選ぶボタン・聞けなかった節の訳。
use egui::{CornerRadius, Frame, Label, Margin, Response, RichText, Stroke, Ui};
use machine_metrics_view_core::text::Text;
use serde::de::DeserializeOwned;

use crate::i18n::{t, text};
use crate::remote::Remote;
use crate::theme;

/// 読んだ物を出す。まだ無ければ「読み込み中」。読めなければ、訳と「読み直す」（前の答えが在れば、その上に添える）。
/// 読み直すを押したら `true`。
pub fn remote<T: DeserializeOwned>(
    ui: &mut Ui,
    remote: &Remote<T>,
    show: impl FnOnce(&mut Ui, &T),
) -> bool {
    let mut reload = false;
    if let Some(why) = remote.failed() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text(why)).color(theme::BAD));
            reload = ui.button(t("reload")).clicked();
        });
    }
    if let Some(data) = remote.data() {
        show(ui, data);
    } else if remote.failed().is_none() {
        ui.label(RichText::new(t("loading")).color(theme::MUTE));
    }
    reload
}

/// 節の枠（暗い地と細い線）。
pub fn frame() -> Frame {
    Frame::new()
        .fill(theme::BOX)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
}

/// 節の枠（[`frame`]）の中に描く。
pub fn boxed<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    frame().show(ui, add).inner
}

/// 節の見出し。
pub fn heading(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(15.0).strong());
}

/// 注（控えめな字。幅で折り返す）。
pub fn note(ui: &mut Ui, text: String) -> Response {
    let text = RichText::new(text).small().color(theme::MUTE);
    ui.add(Label::new(text).wrap())
}

/// 選ぶボタン（丸い枠の字。選んでいれば明るい枠）。押したら `true`。
pub fn chip(ui: &mut Ui, label: String, selected: bool) -> bool {
    let button = egui::Button::selectable(selected, label)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(
            1.0,
            if selected { theme::FG } else { theme::LINE },
        ));
    ui.add(button).clicked()
}

/// 聞けなかった節の訳（赤い字。幅で折り返す）。
pub fn failed(ui: &mut Ui, why: &Text) {
    ui.add(Label::new(RichText::new(text(why)).color(theme::BAD)).wrap());
}
