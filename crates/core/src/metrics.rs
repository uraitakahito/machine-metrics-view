//! 画面が読む値の答えの型（`GET /api/now`・`GET /api/range`）。server が組み、画面が読む。
//!
//! 値はパネル・図ごとの節（[`Section`]）に分ける。Prometheus に聞けなかった節だけが訳を持ち、ほかの節は出せる。
//! 節の中は、名の付いた値（[`Sample`]）か、名の付いた点の並び（[`Series`]）。名は、節ごとに決まった語
//! （メモリの `active` など）か、Prometheus の label の値（コアの番号・container の名・process の名・job の部分）。
use serde::{Deserialize, Serialize};

use crate::section::Section;

/// 図の窓。受けるのは 2 つだけ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Window {
    /// 1 時間（15 秒ごと・240 点）。
    #[serde(rename = "1h")]
    Hour,
    /// 24 時間（5 分ごと・288 点）。
    #[serde(rename = "24h")]
    Day,
}

impl Window {
    /// 2 つの窓。
    pub const ALL: [Self; 2] = [Self::Hour, Self::Day];

    /// URL の引数 `window` の字。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "1h",
            Self::Day => "24h",
        }
    }

    /// URL の引数 `window` の字から読む。ほかの字は無い。
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|window| window.as_str() == text)
    }

    /// 点の間（秒）。
    pub const fn step(self) -> i64 {
        match self {
            Self::Hour => 15,
            Self::Day => 300,
        }
    }

    /// 点の数。
    pub const fn points(self) -> i64 {
        match self {
            Self::Hour => 240,
            Self::Day => 288,
        }
    }

    /// 今 `now`（秒）の時の、初めと終わりの点の時刻（秒）。終わりは今を点の間に切り下げた時刻。
    pub const fn span(self, now: i64) -> (i64, i64) {
        let end = now - now.rem_euclid(self.step());
        (end - self.step() * (self.points() - 1), end)
    }
}

/// 名の付いた今の値。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub name: String,
    pub value: f64,
}

/// 名の付いた点の並び（時刻は秒、古い順）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub name: String,
    pub points: Vec<(i64, f64)>,
}

/// `GET /api/now` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    /// server が読んだ時刻（ms）。
    pub at: i64,
    /// コアごとの使用率（0〜1）。名はコアの番号で、番号の順。
    pub cpu: Section<Vec<Sample>>,
    /// load。名は `1m`・`5m`・`15m`。
    pub load: Section<Vec<Sample>>,
    /// メモリ（byte）。名は `active`・`wired`・`compressed`・`total`・`swapUsed`。
    pub memory: Section<Vec<Sample>>,
    /// memory pressure（1・2・4）。名は `level`。値の無い時は空。
    pub pressure: Section<Vec<Sample>>,
    /// 温度（℃。sensor の最大）。名は `max`。値の無い時は空。
    pub temperature: Section<Vec<Sample>>,
    /// ネットワークの出入り（byte/s）。名は `receive`・`transmit`。
    pub network: Section<Vec<Sample>>,
    /// disk の読み書き（byte/s）。名は `read`・`written`。
    pub disk: Section<Vec<Sample>>,
    /// CPU の多い container（CPU の秒/s）。名は container の名で、多い順に 12 まで。
    pub containers: Section<Vec<Sample>>,
    /// 上の container のメモリ（byte）。名は container の名で、上と同じ順。
    pub container_memory: Section<Vec<Sample>>,
    /// CPU の多い process（CPU の秒/s。5 分の平均）。名は process の名で、多い順に 10 まで。
    pub processes: Section<Vec<Sample>>,
    /// 値を集める job が最後に読めた時刻（秒）。名は job の部分（`container`・`pressure`・`process`）。
    pub fresh: Section<Vec<Sample>>,
}

/// `GET /api/range` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Range {
    pub window: Window,
    /// 初めと終わりの点の時刻（秒）と、点の間（秒）。
    pub start: i64,
    pub end: i64,
    pub step: i64,
    /// 節と名は [`Now`] と同じ。container は `/api/now` の組だけ。
    pub cpu: Section<Vec<Series>>,
    pub load: Section<Vec<Series>>,
    pub memory: Section<Vec<Series>>,
    pub pressure: Section<Vec<Series>>,
    pub temperature: Section<Vec<Series>>,
    pub network: Section<Vec<Series>>,
    pub disk: Section<Vec<Series>>,
    pub containers: Section<Vec<Series>>,
    pub container_memory: Section<Vec<Series>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 窓は_2_つだけ読む() {
        assert_eq!(Window::parse("1h"), Some(Window::Hour));
        assert_eq!(Window::parse("24h"), Some(Window::Day));
        for odd in ["", "1H", "2h", "7d", "24h "] {
            assert_eq!(Window::parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn 窓の初めと終わりは点の間に揃う() {
        assert_eq!(
            Window::Hour.span(1_000_007),
            (1_000_005 - 15 * 239, 1_000_005)
        );
        assert_eq!(Window::Day.span(1_000_007), (999_900 - 300 * 287, 999_900));
        let (start, end) = Window::Hour.span(3600);
        assert_eq!((end - start) / Window::Hour.step() + 1, 240);
    }
}
