//! 光のグラフィック: 今の値を、光る物（[`Glow`]）の並びにする所。描くのはブラウザの時だけ（`gpu.rs` が `glow.wgsl` で描く）で、
//! ここは GPU に触れないので、native の試験が並びを見られる。
//!
//! - コアごとに光る柱（高さ = 使用率）。柱の上に、そのコアの 1 分ぶんの値を、古いほど薄い線で重ねる（尾）。
//! - container を光の粒の環にする（粒の大きさ = メモリ、明るさ = CPU）。
//! - 地の色を memory pressure で替え（ふつう・注意・危険）、注意より上では脈打たせる。
//!
//! 値が替わったら、前の値から [`TWEEN`] の間で補って移す。動きを減らす設定（`prefers-reduced-motion`）では、補いと脈を止める。
use std::collections::VecDeque;
use std::f32::consts::TAU;

use egui::{Color32, Rect, RichText, Sense, Ui, Vec2, vec2};
use machine_metrics_view_core::metrics::{Now, Sample};
use machine_metrics_view_core::section::Section;

use crate::i18n::t;
use crate::parts::heading;
use crate::theme;

/// 光る物 1 つ（GPU の instance。`glow.wgsl` の `vs` の入りと同じ並び）。
///
/// - `a`: 線なら両端 `(x0, y0, x1, y1)`。点・環・地なら中心と半径 `(cx, cy, rx, ry)`。
/// - `b`: `(太さの半分, 種類, 描く枠の幅, 描く枠の高さ)`。種類は 0 線・1 点・2 環・3 地。
/// - `color`: `(r, g, b, 強さ)`。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub color: [f32; 4],
}

/// [`Glow`] 1 つの bytes。
// 描き手（gpu.rs）は wasm の時だけなので、native では試験だけが使う。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const STRIDE: u64 = size_of::<Glow>() as u64;

/// 光のグラフィックの高さ。
pub const HEIGHT: f32 = 200.0;

/// 値の移りを補う長さ（ms）。
pub const TWEEN: i64 = 1_200;

/// 脈の間の描き直しの間（ms）。脈は 1〜2 秒で 1 度なので、毎フレームは要らない（15 fps ほど）。
pub const PULSE_FRAME: u64 = 66;

/// 尾に重ねる長さ（秒）。
const TAIL: i64 = 60;

/// コアの数の上限（多い時は、初めの物だけを柱にする）。
const CORES: usize = 64;

/// 粒の数の上限。
const PARTICLES: usize = 64;

/// 1 度に描く物の数の上限（地 1・環 1・柱と尾・粒）。
// 描き手（gpu.rs）は wasm の時だけなので、native では試験だけが使う。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const MOST: usize = 2 + CORES * (1 + TAIL as usize / 15 + 1) + PARTICLES;

const LINE: f32 = 0.0;
const DOT: f32 = 1.0;
const RING: f32 = 2.0;
const GROUND: f32 = 3.0;

/// 光のグラフィックの、時と共に移る物（前の値・1 分ぶんの値・補いの始め）。
#[derive(Debug, Default)]
pub struct Motion {
    /// コアの値を移し始めた時の、見せていた値。
    from: Vec<f32>,
    /// 移す先（最後に読めたコアの値）。
    to: Vec<f32>,
    /// 移し始めた時刻（ms）。
    since: i64,
    /// 1 分ぶんのコアの値（読めた時刻 s と、コアごとの値）。古い順。
    tail: VecDeque<(i64, Vec<f32>)>,
    /// 最後に受けた読みの時刻（s。`Now.at` は ms）。
    seen: Option<i64>,
}

impl Motion {
    /// 今の値を受ける（同じ読みなら何もしない）。`millis` は今の時刻、`calm` は動きを減らす設定。
    /// CPU の節を読めなかった読みでは、前の値も捨てる（読めていない値を、読めたように光らせない）。
    pub fn read(&mut self, now: &Now, millis: i64, calm: bool) {
        let at = now.at.div_euclid(1000);
        if self.seen == Some(at) {
            return;
        }
        self.seen = Some(at);
        let Section::Ready(cpu) = &now.cpu else {
            *self = Self {
                seen: Some(at),
                ..Self::default()
            };
            return;
        };
        let cores = cores(cpu);
        let shown = self.cores(millis, calm);
        self.from = if shown.len() == cores.len() && !calm {
            shown
        } else {
            cores.clone()
        };
        self.since = millis;
        self.tail.push_back((at, cores.clone()));
        while self.tail.front().is_some_and(|(then, _)| at - then > TAIL) {
            self.tail.pop_front();
        }
        self.to = cores;
    }

    /// 今見せるコアの値（補いの途中なら、その間の値）。
    pub fn cores(&self, millis: i64, calm: bool) -> Vec<f32> {
        let k = if calm { 1.0 } else { ease(millis - self.since) };
        self.to
            .iter()
            .zip(self.from.iter().chain(std::iter::repeat(&0.0)))
            .map(|(to, from)| from + (to - from) * k)
            .collect()
    }

    /// 補いの途中か（描き直し続ける要があるか）。
    pub fn moving(&self, millis: i64, calm: bool) -> bool {
        !calm && millis - self.since < TWEEN && self.from != self.to
    }
}

/// 補いの進み（0〜1。始めと終わりを緩める）。
fn ease(elapsed: i64) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let x = (elapsed as f32 / TWEEN as f32).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// コアの値を、コアの番号の順に（名が数でなければ名の順）。
#[allow(clippy::cast_possible_truncation)]
fn cores(cpu: &[Sample]) -> Vec<f32> {
    let mut cores: Vec<&Sample> = cpu.iter().collect();
    cores.sort_by(
        |a, b| match (a.name.parse::<u32>(), b.name.parse::<u32>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            _ => a.name.cmp(&b.name),
        },
    );
    cores
        .iter()
        .take(CORES)
        .map(|core| core.value.clamp(0.0, 1.0) as f32)
        .collect()
}

/// memory pressure の脈の強さ（0〜1）。注意（2）より下と、動きを減らす設定では脈打たない（0）。
pub fn pulse(level: f64, millis: i64, calm: bool) -> f32 {
    if calm || level < 2.0 {
        return 0.0;
    }
    // 危険は 1 秒、注意は 2 秒で 1 度。
    let period = if level >= 4.0 { 1_000 } else { 2_000 };
    #[allow(clippy::cast_precision_loss)]
    let phase = (millis.rem_euclid(period)) as f32 / period as f32;
    0.5 - 0.5 * (phase * TAU).cos()
}

/// 光のグラフィックを 1 度描くぶんの値。
pub struct Scene<'a> {
    /// 描く枠の大きさ。
    pub size: Vec2,
    /// 今見せるコアの値（0〜1）。
    pub cores: &'a [f32],
    /// 尾（1 分ぶんのコアの値。古い順）。
    pub tail: Vec<&'a [f32]>,
    /// container ごとの CPU（0〜1）とメモリ（byte）。
    pub containers: Vec<(f32, f32)>,
    /// memory pressure（1 ふつう・2 注意・4 危険。読めなければ無し）。
    pub level: Option<f64>,
    /// 脈の強さ（[`pulse`]）。
    pub pulse: f32,
}

impl<'a> Scene<'a> {
    /// 今の値 `now` と、移る物 `motion` から作る。
    #[allow(clippy::cast_possible_truncation)]
    pub fn new(size: Vec2, now: &Now, cores: &'a [f32], motion: &'a Motion, pulse: f32) -> Self {
        let memory = ready(&now.container_memory);
        let containers = ready(&now.containers)
            .iter()
            .take(PARTICLES)
            .map(|cpu| {
                let bytes = memory
                    .iter()
                    .find(|m| m.name == cpu.name)
                    .map_or(0.0, |m| m.value);
                (cpu.value.clamp(0.0, 1.0) as f32, bytes as f32)
            })
            .collect();
        let level = ready(&now.pressure)
            .iter()
            .find(|s| s.name == "level")
            .map(|s| s.value);
        Self {
            size,
            cores,
            tail: motion.tail.iter().map(|(_, c)| c.as_slice()).collect(),
            containers,
            level,
            pulse,
        }
    }

    /// 光る物の並び（地・柱と尾・環と粒の順。後の物が上に重なる）。数は [`MOST`] を越えない。
    pub fn glows(&self) -> Vec<Glow> {
        let mut out = Vec::new();
        self.ground(&mut out);
        self.pillars(&mut out);
        self.ring(&mut out);
        out
    }

    fn view(&self) -> [f32; 2] {
        [self.size.x.max(1.0), self.size.y.max(1.0)]
    }

    fn glow(&self, a: [f32; 4], half: f32, kind: f32, color: Color32, strength: f32) -> Glow {
        let [w, h] = self.view();
        Glow {
            a,
            b: [half, kind, w, h],
            color: rgb(color, strength),
        }
    }

    /// 地: 下の真ん中から広がる淡い光。色は memory pressure、注意より上では脈で明るさが揺れる。
    fn ground(&self, out: &mut Vec<Glow>) {
        let [w, h] = self.view();
        let color = match self.level {
            Some(level) if level >= 4.0 => theme::BAD,
            Some(level) if level >= 2.0 => theme::WARN,
            Some(_) => theme::GOOD,
            None => theme::MUTE,
        };
        let a = [w * 0.5, h, w * 0.6, h * 0.9];
        out.push(self.glow(a, 0.0, GROUND, color, 0.16 + 0.14 * self.pulse));
    }

    /// コアごとの柱と、その上の尾。柱は左の 6 割に並べる。
    fn pillars(&self, out: &mut Vec<Glow>) {
        let [w, h] = self.view();
        let n = self.cores.len();
        if n == 0 {
            return;
        }
        let (pad, area) = (16.0, w * 0.6 - 16.0);
        #[allow(clippy::cast_precision_loss)]
        let slot = area / n as f32;
        let half = (slot * 0.18).clamp(1.5, 9.0);
        let (bottom, tall) = (h - pad, h - pad * 2.0);
        let x = |i: usize| {
            #[allow(clippy::cast_precision_loss)]
            let i = i as f32;
            pad + slot * (i + 0.5)
        };
        for (i, value) in self.cores.iter().enumerate() {
            let top = bottom - tall * value.max(0.02);
            let a = [x(i), bottom, x(i), top];
            out.push(self.glow(a, half, LINE, load_color(*value), 0.9));
        }
        // 尾: 柱の幅を横に、1 分ぶんの値を順に結ぶ。古いほど薄い。
        let ages = self.tail.len();
        for (age, cores) in self.tail.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let fresh = (age + 1) as f32 / ages as f32;
            for (i, value) in cores.iter().take(n).enumerate() {
                let y = bottom - tall * value;
                let a = [x(i) - slot * 0.42, y, x(i) + slot * 0.42, y];
                out.push(self.glow(a, 1.2, LINE, theme::FG, 0.15 + 0.45 * fresh));
            }
        }
    }

    /// container の環: 右の 4 割の真ん中に、淡い環と、container ごとの粒。
    fn ring(&self, out: &mut Vec<Glow>) {
        let [w, h] = self.view();
        let n = self.containers.len();
        if n == 0 {
            return;
        }
        let (cx, cy) = (w * 0.8, h * 0.5);
        let radius = (w * 0.4).min(h) * 0.34;
        out.push(self.glow([cx, cy, radius, radius], 1.0, RING, theme::LINE, 0.8));
        let most = self
            .containers
            .iter()
            .map(|(_, bytes)| *bytes)
            .fold(1.0_f32, f32::max);
        for (i, (cpu, bytes)) in self.containers.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let angle = TAU * i as f32 / n as f32 - TAU / 4.0;
            let size = 5.0 + 11.0 * (bytes / most).sqrt();
            let (x, y) = (cx + radius * angle.cos(), cy + radius * angle.sin());
            let a = [x, y, size, size];
            out.push(self.glow(a, size * 0.6, DOT, theme::SERIES[0], 0.55 + 0.45 * cpu));
        }
    }
}

/// 光のグラフィックを描く（題と注と、高さ [`HEIGHT`] の枠）。描いた物の数を返す。
pub fn panel(ui: &mut Ui, now: &Now, cores: &[f32], motion: &Motion, pulse: f32) -> usize {
    heading(ui, t("glow"));
    ui.label(RichText::new(t("glow-note")).small().color(theme::MUTE));
    if matches!(now.cpu, Section::Failed(_)) {
        ui.label(RichText::new(t("glow-no-cpu")).small().color(theme::WARN));
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, theme::BOX);
    let glows = Scene::new(rect.size(), now, cores, motion, pulse).glows();
    let count = glows.len();
    let Some((seen, glows)) = fit(rect, ui.ctx().viewport_rect(), glows) else {
        return count;
    };
    #[cfg(target_arch = "wasm32")]
    ui.painter().add(crate::gpu::callback(seen, glows));
    #[cfg(not(target_arch = "wasm32"))]
    drop((seen, glows));
    count
}

/// 描く枠 `rect` のうち画面 `screen` に見えている所と、その所に合わせて写した光る物。見えていなければ無し。
///
/// GPU の描き手は、描く枠を画面の内に切り詰めた所を viewport にする。shader は描く枠の大きさで -1〜1 に写すので、
/// 枠が画面の端にかかった時に枠の全部を渡すと、見えている帯に縮んで描かれる。だから、見えている所を枠にし、
/// 位置をその所の左上から測り直す（半径・太さは替えない）。
pub fn fit(rect: Rect, screen: Rect, glows: Vec<Glow>) -> Option<(Rect, Vec<Glow>)> {
    let seen = rect.intersect(screen);
    if !seen.is_positive() {
        return None;
    }
    let shift = seen.min - rect.min;
    let glows = glows
        .into_iter()
        .map(|mut glow| {
            glow.a[0] -= shift.x;
            glow.a[1] -= shift.y;
            // 線は、両端とも位置。
            if glow.b[1] == LINE {
                glow.a[2] -= shift.x;
                glow.a[3] -= shift.y;
            }
            glow.b[2] = seen.width();
            glow.b[3] = seen.height();
            glow
        })
        .collect();
    Some((seen, glows))
}

/// 使用率の色（低いと青緑、7 割から黄、9 割から赤）。
fn load_color(value: f32) -> Color32 {
    if value >= 0.9 {
        theme::BAD
    } else if value >= 0.7 {
        theme::WARN
    } else {
        theme::SERIES[0]
    }
}

fn rgb(color: Color32, strength: f32) -> [f32; 4] {
    let [r, g, b, _] = color.to_array();
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        strength,
    ]
}

fn ready(section: &Section<Vec<Sample>>) -> &[Sample] {
    match section {
        Section::Ready(samples) => samples,
        Section::Failed(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use machine_metrics_view_core::text::Text;

    use super::*;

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

    /// `at` 秒の読み（`Now.at` は本物と同じく ms で持つ）。
    fn now(at: i64, cores: &[f64]) -> Now {
        let failed = || Section::Failed(Text::new("upstream-slow"));
        let names: Vec<String> = (0..cores.len()).map(|i| i.to_string()).collect();
        let cpu: Vec<(&str, f64)> = names
            .iter()
            .map(String::as_str)
            .zip(cores.iter().copied())
            .collect();
        Now {
            at: at * 1000,
            cpu: samples(&cpu),
            load: failed(),
            memory: failed(),
            pressure: samples(&[("level", 2.0)]),
            temperature: failed(),
            network: failed(),
            disk: failed(),
            containers: samples(&[("a", 0.5), ("b", 0.1)]),
            container_memory: samples(&[("a", 4e8), ("b", 1e8)]),
            processes: failed(),
            fresh: failed(),
        }
    }

    fn scene<'a>(cores: &'a [f32], motion: &'a Motion, now: &Now) -> Vec<Glow> {
        Scene::new(Vec2::new(1200.0, HEIGHT), now, cores, motion, 0.0).glows()
    }

    #[test]
    fn 柱はコアの数だけ並び_尾は読めた回の数だけ重なる() {
        for count in [1, 8, 24] {
            let mut motion = Motion::default();
            let mut at = 0;
            for _ in 0..3 {
                motion.read(&now(at, &vec![0.5; count]), at * 1000, true);
                at += 16;
            }
            let read = now(at - 16, &vec![0.5; count]);
            let cores = motion.cores(at * 1000, true);
            let glows = scene(&cores, &motion, &read);
            let lines = glows.iter().filter(|g| g.b[1] == LINE).count();
            // 柱 count 本と、3 回ぶんの尾。
            assert_eq!(lines, count * 4, "コア {count}");
            assert_eq!(glows.iter().filter(|g| g.b[1] == DOT).count(), 2);
            assert_eq!(glows.iter().filter(|g| g.b[1] == GROUND).count(), 1);
        }
    }

    #[test]
    fn cpu_を読めない読みの後は_前の値を描かない() {
        let mut motion = Motion::default();
        motion.read(&now(0, &[0.9, 0.9]), 0, true);
        let mut failed = now(16, &[]);
        failed.cpu = Section::Failed(Text::new("upstream-slow"));
        motion.read(&failed, 16_000, true);
        let cores = motion.cores(16_000, true);
        assert!(cores.is_empty());
        let lines = scene(&cores, &motion, &failed)
            .iter()
            .filter(|g| g.b[1] == LINE)
            .count();
        assert_eq!(lines, 0);
    }

    #[test]
    fn 枠が画面の上の端にかかれば_見えている所に写し直す() {
        let glow = |kind| Glow {
            a: [100.0, 50.0, 200.0, 150.0],
            b: [2.0, kind, 1000.0, 200.0],
            color: [1.0; 4],
        };
        let rect = Rect::from_min_size(egui::pos2(0.0, -80.0), vec2(1000.0, 200.0));
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1280.0, 800.0));
        let (seen, glows) = fit(rect, screen, vec![glow(LINE), glow(DOT)]).expect("見えている");
        assert_eq!(seen.height(), 120.0);
        // 線は両端を、点は中心だけを動かす（半径は替えない）。
        assert_eq!(glows[0].a, [100.0, -30.0, 200.0, 70.0]);
        assert_eq!(glows[1].a, [100.0, -30.0, 200.0, 150.0]);
        assert_eq!(glows[0].b[2..], [1000.0, 120.0]);
        // 画面の外なら描かない。
        let below = rect.translate(vec2(0.0, 2000.0));
        assert!(fit(below, screen, vec![glow(LINE)]).is_none());
    }

    #[test]
    fn 尾は_1_分より古い値を捨てる() {
        let mut motion = Motion::default();
        for at in (0..=160).step_by(16) {
            motion.read(&now(at, &[0.5]), at * 1000, true);
        }
        let oldest = motion.tail.front().map(|(at, _)| *at);
        assert_eq!(oldest, Some(112));
        assert_eq!(motion.tail.len(), 4);
    }

    #[test]
    fn 物の数は上限を越えない() {
        let mut motion = Motion::default();
        let many = vec![0.9; 200];
        for at in (0..=60).step_by(15) {
            motion.read(&now(at, &many), at * 1000, true);
        }
        let mut read = now(60, &many);
        let containers: Vec<(String, f64)> = (0..200).map(|i| (format!("c{i}"), 0.5)).collect();
        let pairs: Vec<(&str, f64)> = containers.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        read.containers = samples(&pairs);
        let cores = motion.cores(60_000, true);
        assert_eq!(cores.len(), CORES);
        assert!(scene(&cores, &motion, &read).len() <= MOST);
    }

    #[test]
    fn 値が替わると補って移し_動きを減らす設定ではすぐ移す() {
        let mut motion = Motion::default();
        motion.read(&now(0, &[0.0]), 0, false);
        motion.read(&now(16, &[1.0]), 10_000, false);
        assert!(motion.moving(10_000 + TWEEN / 2, false));
        let half = motion.cores(10_000 + TWEEN / 2, false)[0];
        assert!(half > 0.0 && half < 1.0, "{half}");
        assert_eq!(motion.cores(10_000 + TWEEN, false), [1.0]);
        assert!(!motion.moving(10_000 + TWEEN, false));
        // 動きを減らす設定では、補わない。
        let mut calm = Motion::default();
        calm.read(&now(0, &[0.0]), 0, true);
        calm.read(&now(16, &[1.0]), 10_000, true);
        assert_eq!(calm.cores(10_000, true), [1.0]);
        assert!(!calm.moving(10_000, true));
    }

    #[test]
    fn 脈は注意より上だけで_動きを減らす設定では止める() {
        assert_eq!(pulse(1.0, 500, false), 0.0);
        assert!(pulse(2.0, 1_000, false) > 0.9);
        assert!(pulse(4.0, 500, false) > 0.9);
        assert_eq!(pulse(4.0, 500, true), 0.0);
    }

    #[test]
    fn コアは番号の順に並べる() {
        let cpu = [("10", 0.3), ("2", 0.2), ("0", 0.0)].map(|(name, value)| Sample {
            name: name.to_owned(),
            value,
        });
        assert_eq!(cores(&cpu), [0.0, 0.2, 0.3]);
    }

    mod shader {
        use naga::back::glsl;
        use naga::proc::BoundsCheckPolicies;
        use naga::valid::{Capabilities, ValidationFlags, Validator};
        use naga::{Binding, ShaderStage, TypeInner, VectorSize};

        use super::super::*;

        const CODE: &str = include_str!("glow.wgsl");

        fn read() -> (naga::Module, naga::valid::ModuleInfo) {
            let module = naga::front::wgsl::parse_str(CODE)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(CODE)));
            let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(CODE)));
            (module, info)
        }

        #[test]
        fn wgsl_は正しく_webgl2_の_glsl_にも変えられる() {
            let (module, info) = read();
            for (stage, name) in [(ShaderStage::Vertex, "vs"), (ShaderStage::Fragment, "fs")] {
                let options = glsl::Options {
                    version: glsl::Version::Embedded {
                        version: 300,
                        is_webgl: true,
                    },
                    ..Default::default()
                };
                let pipeline = glsl::PipelineOptions {
                    shader_stage: stage,
                    entry_point: name.to_owned(),
                    multiview: None,
                };
                let mut out = String::new();
                glsl::Writer::new(
                    &mut out,
                    &module,
                    &info,
                    &options,
                    &pipeline,
                    BoundsCheckPolicies::default(),
                )
                .and_then(|mut w| w.write())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(out.contains("void main()"), "{name}");
            }
        }

        /// `vs` の入り（instance の値）が、Glow の並び（vec4 が 3 つ・場所 0〜2）と同じ。
        #[test]
        fn 頂点の入りが_glow_の並びとそろっている() {
            let (module, _) = read();
            let vs = module
                .entry_points
                .iter()
                .find(|e| e.name == "vs")
                .expect("vs");
            let mut locations: Vec<u32> = vs
                .function
                .arguments
                .iter()
                .filter_map(|argument| match &argument.binding {
                    Some(Binding::Location { location, .. }) => {
                        let inner = &module.types[argument.ty].inner;
                        assert!(
                            matches!(
                                inner,
                                TypeInner::Vector {
                                    size: VectorSize::Quad,
                                    ..
                                }
                            ),
                            "場所 {location}: {inner:?}"
                        );
                        Some(*location)
                    }
                    _ => None,
                })
                .collect();
            locations.sort_unstable();
            assert_eq!(locations, [0, 1, 2]);
            assert_eq!(STRIDE, 3 * 16);
        }
    }
}
