//! 線の図: 系列いくつかを、窓の初めから終わりまでの同じ時間の軸に重ねて引く。
//!
//! - 系列の見分けは、色（[`theme::SERIES`] の 6 色）と線の形（実線・破線・点線）の組（[`pen`]）。18 本まで、同じ組が 2 度
//!   出ない（コアの多い host と、container の 12 個のため）。図の下の凡例に、同じ組の印と名を、線の順に並べる（印と名は
//!   1 つの項として分けない。図の幅に入らない長い名だけを、図の幅で折り返す）。
//! - 隣の点が点の間の 2 倍より離れた所（値を読めなかった間）で線を切る（点が 1 つ抜けただけの間は結ぶ）。前後が切れて
//!   1 つだけ残った点は、小さな丸で描く。
//! - 点が 1 つも無い時だけ「値はありません」を出す。値がみな 0 なら、0 の平らな線を引く。
use egui::{
    Align, Align2, Color32, FontId, Label, Layout, Painter, Pos2, Rect, RichText, Sense, Shape,
    Stroke, TextStyle, TextWrapMode, Ui, WidgetText, pos2, vec2,
};
use machine_metrics_view_core::clock;
use machine_metrics_view_core::metrics::Series;

use crate::i18n::t;
use crate::theme;

/// 縦の軸の上の値。
#[derive(Clone, Copy, Debug)]
pub enum Top {
    /// 決めた値（割合の 1 など）。
    Fixed(f64),
    /// 系列の最も大きい値（みな 0 なら 1）。
    Most,
}

/// 線の形。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dash {
    Solid,
    Dashed,
    Dotted,
}

/// `n` 本目の系列の色と線の形。色の数 × 3（18）本までは、同じ組が 2 度出ない。
pub fn pen(n: usize) -> (Color32, Dash) {
    let colors = theme::SERIES.len();
    let dash = match (n / colors) % 3 {
        0 => Dash::Solid,
        1 => Dash::Dashed,
        _ => Dash::Dotted,
    };
    (theme::SERIES[n % colors], dash)
}

/// 線 `points` を、形 `dash` で引く。
fn stroke(painter: &Painter, points: Vec<Pos2>, color: Color32, dash: Dash) {
    match dash {
        Dash::Solid => {
            painter.add(Shape::line(points, Stroke::new(1.5, color)));
        }
        Dash::Dashed => {
            painter.extend(Shape::dashed_line(
                &points,
                Stroke::new(1.5, color),
                6.0,
                4.0,
            ));
        }
        Dash::Dotted => {
            painter.extend(Shape::dotted_line(&points, color, 4.0, 1.2));
        }
    }
}

/// 凡例の印の幅。
const MARK: f32 = 18.0;

/// 線の図 1 つ。
pub struct Chart<'a> {
    /// 窓の初めと終わり（秒）。
    pub span: (i64, i64),
    /// 点の間（秒）。これの 2 倍より離れた隣の点の間は、線を切る。
    pub step: i64,
    /// 系列と、凡例に出す名。
    pub series: Vec<(&'a Series, String)>,
    pub top: Top,
    /// 縦の目盛りの字。
    pub label: fn(f64) -> String,
}

impl Chart<'_> {
    /// 縦の軸の上の値（点が無ければ無し）。
    fn top(&self) -> Option<f64> {
        let mut values = self
            .series
            .iter()
            .flat_map(|(series, _)| series.points.iter().map(|(_, value)| *value))
            .peekable();
        values.peek()?;
        Some(match self.top {
            Top::Fixed(top) => top,
            Top::Most => Some(values.fold(0.0_f64, f64::max))
                .filter(|most| *most > 0.0)
                .unwrap_or(1.0),
        })
    }

    /// 描く（幅は今の幅いっぱい、高さ `height`）。
    pub fn show(&self, ui: &mut Ui, height: f32) {
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let plot = Rect::from_min_max(rect.min + vec2(64.0, 8.0), rect.max - vec2(8.0, 20.0));
        let painter = ui.painter_at(rect);
        painter.line_segment(
            [plot.left_bottom(), plot.right_bottom()],
            Stroke::new(1.0, theme::LINE),
        );
        let Some(top) = self.top() else {
            painter.text(
                plot.center(),
                Align2::CENTER_CENTER,
                t("chart-empty"),
                FontId::proportional(13.0),
                theme::MUTE,
            );
            return;
        };
        let (start, end) = self.span;
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let at = |time: i64, value: f64| {
            let x = (time - start) as f64 / (end - start).max(1) as f64;
            let y = (value / top).clamp(0.0, 1.0);
            pos2(
                plot.left() + plot.width() * x as f32,
                plot.bottom() - plot.height() * y as f32,
            )
        };
        for (n, (series, _)) in self.series.iter().enumerate() {
            let (color, dash) = pen(n);
            for run in runs(&series.points, self.step) {
                let points: Vec<Pos2> = run.iter().map(|&(time, value)| at(time, value)).collect();
                if let [only] = points.as_slice() {
                    painter.circle_filled(*only, 2.0, color);
                } else {
                    stroke(&painter, points, color, dash);
                }
            }
        }
        for fraction in [1.0, 0.5] {
            painter.text(
                at(start, top * fraction) - vec2(6.0, 0.0),
                Align2::RIGHT_CENTER,
                (self.label)(top * fraction),
                FontId::proportional(11.0),
                theme::MUTE,
            );
        }
        for (time, align) in [(start, Align2::LEFT_TOP), (end, Align2::RIGHT_TOP)] {
            painter.text(
                pos2(at(time, 0.0).x, plot.bottom() + 4.0),
                align,
                clock::short(time * 1000),
                FontId::proportional(11.0),
                theme::MUTE,
            );
        }
        ui.horizontal_wrapped(|ui| {
            let gap = ui.spacing().item_spacing.x;
            // 名に使える幅の上限（図の幅から印と間を引いた物）。これより長い名だけを折り返す。
            let most = (ui.available_width() - MARK - gap).max(1.0);
            for (n, (_, name)) in self.series.iter().enumerate() {
                let (color, dash) = pen(n);
                // 印と名を 1 つの区画に置く（行の終わりで印と名が分かれない）。行の残りに入らなければ、区画ごと次の
                // 行へ。図の幅に入らない長い名は、図の幅で折り返す（区画も図からはみ出さない）。
                let galley = WidgetText::from(RichText::new(name).small().color(color))
                    .into_galley(ui, Some(TextWrapMode::Wrap), most, TextStyle::Small);
                let size = vec2(MARK + gap + galley.size().x, galley.size().y.max(10.0));
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(MARK, 10.0), Sense::hover());
                    let y = mark.center().y;
                    stroke(
                        ui.painter(),
                        vec![pos2(mark.left(), y), pos2(mark.right(), y)],
                        color,
                        dash,
                    );
                    ui.add(Label::new(galley));
                });
            }
        });
    }
}

/// 点を、隣の点の間が `step` の 2 倍より離れていない続きに分ける（読めなかった間の前後を線で結ばない）。
fn runs(points: &[(i64, f64)], step: i64) -> Vec<&[(i64, f64)]> {
    let mut runs = Vec::new();
    let mut from = 0;
    for i in 1..=points.len() {
        if i == points.len() || points[i].0 - points[i - 1].0 > 2 * step {
            runs.push(&points[from..i]);
            from = i;
        }
    }
    runs.retain(|run| !run.is_empty());
    runs
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use egui_kittest::kittest::Queryable as _;

    use super::*;

    /// 見分けられる系列の数（色 × 線の形）。
    const PENS: usize = theme::SERIES.len() * 3;

    fn chart<'a>(series: &[&'a Series], top: Top) -> Chart<'a> {
        Chart {
            span: (0, 15),
            step: 15,
            series: series.iter().map(|s| (*s, s.name.clone())).collect(),
            top,
            label: |_| String::new(),
        }
    }

    /// 幅 `width` の枠に、`names` の系列の図を描く。
    fn shown(width: f32, names: &[&str]) -> egui_kittest::Harness<'static> {
        let series: Vec<Series> = names
            .iter()
            .map(|name| Series {
                name: (*name).to_owned(),
                points: vec![(0, 0.5), (15, 0.5)],
            })
            .collect();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(width, 400.0))
            .build_ui(move |ui| {
                let refs: Vec<&Series> = series.iter().collect();
                chart(&refs, Top::Fixed(1.0)).show(ui, 100.0);
            });
        harness.run();
        harness
    }

    #[test]
    fn 凡例の名は図の幅に収め_長い名だけを折り返す() {
        let long = "a-very-long-container-name-that-does-not-fit-in-one-narrow-column.box";
        let harness = shown(240.0, &["short", long]);
        let name = harness.get_by_label(long).rect();
        // 枠の中の幅（240px から、まわりの余白を引いた物）を越えない。
        assert!(name.right() <= 240.0, "{name:?}");
        // 1 行に入らないので、折り返して 2 行以上になる。
        let short = harness.get_by_label("short").rect();
        assert!(name.height() > short.height() * 1.5, "{name:?} {short:?}");
    }

    #[test]
    fn 凡例の印と名は同じ行に置き_入らなければ区画ごと次の行へ送る() {
        // 1 行に 2 つだけ入る幅に、3 つの名を並べる。
        let harness = shown(200.0, &["alpha-01", "bravo-02", "charlie-03"]);
        let rows: Vec<egui::Rect> = ["alpha-01", "bravo-02", "charlie-03"]
            .iter()
            .map(|name| harness.get_by_label(name).rect())
            .collect();
        // どの名も、左に印（18px と間）が入る所にある（行の頭でも、印が名の前に在る）。
        for rect in &rows {
            assert!(rect.left() >= MARK, "{rect:?}");
        }
        // 3 つめは次の行で、その名の左には印が入る（印だけが前の行に残らない）。
        assert!(rows[2].top() > rows[0].bottom() - 1.0, "{rows:?}");
        assert!(rows[2].left() < rows[1].left(), "{rows:?}");
    }

    #[test]
    fn 点の無い間で線を切る() {
        let points = [
            (0, 1.0),
            (15, 1.0),
            (30, 1.0),
            (90, 1.0),
            (105, 1.0),
            (300, 1.0),
        ];
        let lengths: Vec<usize> = runs(&points, 15).iter().map(|run| run.len()).collect();
        assert_eq!(lengths, [3, 2, 1]);
        // 点が 1 つ抜けただけの間は結ぶ。
        assert_eq!(runs(&[(0, 1.0), (30, 1.0)], 15).len(), 1);
        assert!(runs(&[], 15).is_empty());
    }

    #[test]
    fn 決めた本数までは_色と線の形の組が重ならない() {
        let pens: BTreeSet<_> = (0..PENS)
            .map(|n| {
                let (color, dash) = pen(n);
                (color.to_array(), dash as u8)
            })
            .collect();
        assert_eq!(pens.len(), PENS);
        // コアの多い host（16 コア）と、container の 12 個が収まる。
        const { assert!(PENS >= 16) };
    }

    #[test]
    fn 縦の軸は_点が無ければ無く_みな_0_なら_1() {
        let zero = Series {
            name: "a".into(),
            points: vec![(0, 0.0), (15, 0.0)],
        };
        let none = Series {
            name: "b".into(),
            points: vec![],
        };
        assert_eq!(chart(&[&none], Top::Most).top(), None);
        assert_eq!(chart(&[&zero, &none], Top::Most).top(), Some(1.0));
        assert_eq!(chart(&[&zero], Top::Fixed(1.0)).top(), Some(1.0));
    }
}
