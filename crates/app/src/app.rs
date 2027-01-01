//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザ・時計には触れない。頼みたいことは [`Effect`] で出し、外（ブラウザの入口 `web.rs` か、試験）が行う。
//! 今の時刻も外から [`App::tick`] で渡す。開いた時と、その後 [`REFRESH`] ごとに `GET /api/now` と `GET /api/range` を読み直す
//! （server は答えを 15 秒控えるので、それより少し長くして、控えの切れる境で前と同じ答えを受けないようにする）。窓は URL の引数 `window`（`1h`・`24h`。無ければ `1h`）で
//! 決め、期間の切り替えボタンを押すと引数を替えて履歴に積む。
use egui::{CentralPanel, Panel, RichText, ScrollArea, Ui};
use machine_metrics_view_core::metrics::{Now, Range, Window};
use machine_metrics_view_core::query;
use machine_metrics_view_core::section::Section;
use machine_metrics_view_core::{NAME, VERSION, clock};

use crate::dashboard;
use crate::glow::{self, Motion};
use crate::i18n::{self, Lang, t_with};
use crate::parts::remote;
use crate::remote::{Failure, Fetch, Remote};
use crate::theme;

/// 読み直す長さ（ms）。server の控え（15 秒）より 1 秒長い。
pub const REFRESH: i64 = 16_000;

/// 画面の外に頼むこと。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// server から読む。答えは [`App::answered`] に渡す。
    Fetch(Fetch),
    /// 今の URL をこの path と引数に替え、履歴に 1 つ積む。
    Push(String),
}

/// 画面の今の状態（ブラウザでは `document.body` の `data-` の欄に書く。ブラウザの試験が読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `ready`（描けた）。
    pub state: &'static str,
    /// 今の言葉（`ja`・`en`）。
    pub lang: &'static str,
    /// 窓（`1h`・`24h`）。
    pub window: &'static str,
    /// `/api/now` の読み（`loading`・`ready`・`failed`）。
    pub now: &'static str,
    /// `/api/range` の読み（同じ）。
    pub range: &'static str,
    /// 古い job の部（`container,process` のように `,` でつなぐ。無ければ空）。
    pub stale: String,
    /// 光のグラフィックに最後に描いた物の数（まだ描いていなければ 0）。
    pub glow: usize,
}

/// 画面の全部。
pub struct App {
    lang: Lang,
    window: Window,
    now: Remote<Now>,
    range: Remote<Range>,
    effects: Vec<Effect>,
    /// 次の読みの頼みの番号。
    next_id: u64,
    /// 最後に読み直した時刻（ms）。まだ時刻を渡されていなければ無し。
    read_at: Option<i64>,
    /// 今の時刻（ms。[`App::tick`] で受けた物）。
    millis: i64,
    /// 動きを減らす設定（`prefers-reduced-motion`）。補いと脈を止める。
    calm: bool,
    /// 光のグラフィックの、時と共に移る物。
    motion: Motion,
    /// 光のグラフィックに最後に描いた物の数。
    glow: usize,
}

impl App {
    /// 言語 `lang` で、URL の path と引数 `location`（`/?window=24h`）の画面を開く。
    pub fn new(lang: Lang, location: &str) -> Self {
        let mut app = Self {
            lang,
            window: Window::Hour,
            now: Remote::default(),
            range: Remote::default(),
            effects: Vec::new(),
            next_id: 0,
            read_at: None,
            millis: 0,
            calm: false,
            motion: Motion::default(),
            glow: 0,
        };
        app.window = window_of(location);
        app.reload();
        app
    }

    /// 頼みたいことを取り出す。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// 読みの答えを受ける。
    pub fn answered(&mut self, id: u64, answer: Result<Vec<u8>, Failure>) {
        if !self.now.answered(id, &answer) {
            self.range.answered(id, &answer);
        }
    }

    /// 今の時刻（ms）を渡す。前の読み直しから [`REFRESH`] が過ぎていれば、読み直す。
    pub fn tick(&mut self, millis: i64) {
        self.millis = millis;
        match self.read_at {
            None => self.read_at = Some(millis),
            Some(at) if millis - at >= REFRESH => {
                self.read_at = Some(millis);
                self.reload();
            }
            Some(_) => {}
        }
    }

    /// 動きを減らす設定（`prefers-reduced-motion`）を渡す。開いている間に替わっても渡す。
    pub fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// 次に描き直すまでの間（ms）。値の補いの途中は 0（次のフレーム）、memory pressure の脈の間は
    /// [`glow::PULSE_FRAME`]。動いていなければ無し（外が決めた間で描き直す）。
    pub fn next_frame(&self) -> Option<u64> {
        if self.motion.moving(self.millis, self.calm) {
            Some(0)
        } else if !self.calm && self.level() >= 2.0 {
            Some(glow::PULSE_FRAME)
        } else {
            None
        }
    }

    /// memory pressure（読めなければ 0）。
    fn level(&self) -> f64 {
        let Some(Section::Ready(levels)) = self.now.data().map(|now| &now.pressure) else {
            return 0.0;
        };
        levels
            .iter()
            .find(|s| s.name == "level")
            .map_or(0.0, |s| s.value)
    }

    /// URL が替わった（ブラウザの戻ると進む）。
    pub fn moved(&mut self, location: &str) {
        let window = window_of(location);
        if window != self.window {
            self.window = window;
            self.read_range();
        }
    }

    /// みな読み直す。
    pub fn reload(&mut self) {
        let id = self.id();
        self.effects
            .push(Effect::Fetch(self.now.fetch(id, "/api/now")));
        self.read_range();
    }

    fn read_range(&mut self) {
        let id = self.id();
        let url = format!("/api/range?window={}", self.window.as_str());
        self.effects.push(Effect::Fetch(self.range.fetch(id, &url)));
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// 窓を替える（引数を替えて履歴に積み、点の並びを読む）。
    fn choose(&mut self, window: Window) {
        self.window = window;
        let url = match window {
            Window::Hour => "/".to_owned(),
            Window::Day => format!("/?window={}", window.as_str()),
        };
        self.effects.push(Effect::Push(url));
        self.read_range();
    }

    /// 画面の今の状態。
    pub fn status(&self) -> Status {
        Status {
            state: "ready",
            lang: self.lang.id(),
            window: self.window.as_str(),
            now: self.now.state(),
            range: self.range.state(),
            stale: self
                .now
                .data()
                .map(|now| dashboard::stale(now).join(","))
                .unwrap_or_default(),
            glow: self.glow,
        }
    }

    /// 描く: 上の帯に名とバージョンと読んだ時刻、その下に光のグラフィック・今の値・期間の切り替えボタン・線の図。
    pub fn ui(&mut self, ui: &mut Ui) {
        i18n::set(self.lang);
        Panel::top("bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(NAME).size(17.0));
                let version = t_with("version", [("version", VERSION.into())]);
                ui.label(RichText::new(version).small().color(theme::MUTE));
                if let Some(now) = self.now.data() {
                    let at = t_with("read-at", [("at", clock::local(now.at).into())]);
                    ui.label(RichText::new(at).small().color(theme::MUTE));
                }
            });
        });
        if let Some(now) = self.now.data() {
            self.motion.read(now, self.millis, self.calm);
        }
        let cores = self.motion.cores(self.millis, self.calm);
        let pulse = glow::pulse(self.level(), self.millis, self.calm);
        let mut reload = false;
        let mut picked = None;
        let mut glows = None;
        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if let Some(now) = self.now.data() {
                    glows = Some(glow::panel(ui, now, &cores, &self.motion, pulse));
                    ui.add_space(12.0);
                }
                reload |= remote(ui, &self.now, dashboard::now);
                ui.add_space(16.0);
                picked = dashboard::windows(ui, self.window);
                reload |= remote(ui, &self.range, dashboard::range);
            });
        });
        if let Some(count) = glows {
            self.glow = count;
        }
        if reload {
            self.reload();
        }
        if let Some(window) = picked {
            self.choose(window);
        }
    }
}

/// URL の引数 `window` の窓（無い・知らない字なら 1 時間）。
fn window_of(location: &str) -> Window {
    let search = location.find('?').map_or("", |at| &location[at..]);
    query::one(&query::parse(search), "window")
        .and_then(Window::parse)
        .unwrap_or(Window::Hour)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(effects: &[Effect]) -> Vec<String> {
        effects
            .iter()
            .map(|effect| match effect {
                Effect::Fetch(fetch) => fetch.url.clone(),
                Effect::Push(url) => format!("push {url}"),
            })
            .collect()
    }

    #[test]
    fn 開くと読み_決めた長さごとに読み直す() {
        let mut app = App::new(Lang::Ja, "/?window=24h");
        assert_eq!(
            urls(&app.take_effects()),
            ["/api/now", "/api/range?window=24h"]
        );
        app.tick(1_000);
        app.tick(1_000 + REFRESH - 1);
        assert!(app.take_effects().is_empty());
        app.tick(1_000 + REFRESH);
        assert_eq!(app.take_effects().len(), 2);
    }

    #[test]
    fn 知らない窓は_1_時間() {
        assert_eq!(window_of("/?window=7d"), Window::Hour);
        assert_eq!(window_of("/"), Window::Hour);
        assert_eq!(window_of("?window=24h"), Window::Day);
    }

    #[test]
    fn 窓を替えると履歴に積み_点の並びだけを読む() {
        let mut app = App::new(Lang::Ja, "/");
        app.take_effects();
        app.choose(Window::Day);
        assert_eq!(
            urls(&app.take_effects()),
            ["push /?window=24h", "/api/range?window=24h"]
        );
        app.choose(Window::Hour);
        assert_eq!(urls(&app.take_effects())[0], "push /");
        // 戻ると、URL の窓を読む。
        app.moved("/?window=24h");
        assert_eq!(app.status().window, "24h");
        assert_eq!(urls(&app.take_effects()), ["/api/range?window=24h"]);
    }
}
