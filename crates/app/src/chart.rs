//! 線の図: 系列いくつかを、窓の初めから終わりまでの同じ時間の軸に重ねて引く（点の無い所は線を切る）。
//!
//! 系列の色は [`theme::SERIES`] を順に使い、図の下に名の札を並べる（色だけに頼らないよう、札の順は線の色の順）。
use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};
use machine_metrics_view_core::clock;
use machine_metrics_view_core::metrics::Series;

use crate::i18n::t;
use crate::theme;

/// 縦の軸の上の値。
#[derive(Clone, Copy, Debug)]
pub enum Top {
    /// 決めた値（割合の 1 など）。
    Fixed(f64),
    /// 系列の最も大きい値。
    Most,
}

/// 線の図 1 つ。
pub struct Chart<'a> {
    /// 窓の初めと終わり（秒）。
    pub span: (i64, i64),
    /// 点の間（秒）。これより離れた隣の点の間は、線を切る。
    pub step: i64,
    /// 系列と、札の名。
    pub series: Vec<(&'a Series, String)>,
    pub top: Top,
    /// 縦の目盛りの字。
    pub label: fn(f64) -> String,
}

impl Chart<'_> {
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
        let most = self
            .series
            .iter()
            .flat_map(|(series, _)| series.points.iter().map(|(_, value)| *value))
            .fold(0.0_f64, f64::max);
        let top = match self.top {
            Top::Fixed(top) => top,
            Top::Most => most,
        };
        let empty = self
            .series
            .iter()
            .all(|(series, _)| series.points.is_empty());
        if empty || top <= 0.0 {
            painter.text(
                plot.center(),
                Align2::CENTER_CENTER,
                t("chart-empty"),
                FontId::proportional(13.0),
                theme::MUTE,
            );
        } else {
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
                let stroke = Stroke::new(1.5, theme::SERIES[n % theme::SERIES.len()]);
                for run in runs(&series.points, self.step) {
                    let points: Vec<Pos2> =
                        run.iter().map(|&(time, value)| at(time, value)).collect();
                    painter.add(Shape::line(points, stroke));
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
        }
        ui.horizontal_wrapped(|ui| {
            for (n, (_, name)) in self.series.iter().enumerate() {
                let color = theme::SERIES[n % theme::SERIES.len()];
                ui.label(RichText::new(format!("■ {name}")).small().color(color));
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
    use super::*;

    #[test]
    fn 点の無い間で線を切る() {
        let points = [(0, 1.0), (15, 1.0), (30, 1.0), (90, 1.0), (105, 1.0)];
        let lengths: Vec<usize> = runs(&points, 15).iter().map(|run| run.len()).collect();
        assert_eq!(lengths, [3, 2]);
        assert!(runs(&[], 15).is_empty());
    }
}
