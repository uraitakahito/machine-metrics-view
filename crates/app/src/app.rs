//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザには触れない。今は骨で、上の帯に名と版を、盤の所に、値の読みがまだ無いことを出す。
use egui::{CentralPanel, Panel, RichText, Ui};
use machine_metrics_view_core::{NAME, VERSION};

use crate::i18n::{self, Lang, t, t_with};
use crate::theme;

/// 画面の今の状態（`document.body` の `data-` の欄に書く。ブラウザの試験が読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `ready`（描けた）。
    pub state: &'static str,
    /// 今の言葉（`ja`・`en`）。
    pub lang: &'static str,
}

/// 画面。
#[derive(Debug)]
pub struct App {
    lang: Lang,
}

impl App {
    /// 言葉を決めて作る。
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }

    /// 今の状態。
    pub fn status(&self) -> Status {
        Status {
            state: "ready",
            lang: self.lang.id(),
        }
    }

    /// 描く。
    pub fn ui(&mut self, ui: &mut Ui) {
        i18n::set(self.lang);
        Panel::top("bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(NAME).size(17.0));
                let version = t_with("version", [("version", VERSION.into())]);
                ui.label(RichText::new(version).small().color(theme::MUTE));
            });
        });
        CentralPanel::default().show(ui, |ui| {
            ui.label(RichText::new(t("not-yet")).color(theme::MUTE));
        });
    }
}
