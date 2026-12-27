//! 画面が読む値の道: `GET /api/now`（今の値）と `GET /api/range?window=1h|24h`（点の並び）。
//!
//! - Prometheus に送る問い（PromQL）は、下の表の定数だけ。窓ごとに別の定数を持つ（`/api/now` と 1h は `[1m]`、24h は 5 分の
//!   点の間に合わせて `[5m]`。窓を点の間より短くすると、点の間の山を落とすため）。画面の引数から組まない。
//! - 答えは [`KEEP`] の間控え、その間の問い合わせには Prometheus に聞き直さない（値を集める job が 15 秒ごとなので、
//!   それより早く聞いても値は変わらない）。聞けなかった答えも同じ長さ控える（止まった Prometheus を責め続けない）。
//! - container は数が多いので、`/api/now` の CPU の多い [`CONTAINERS`] 個だけを出す。`/api/range` の container の CPU と
//!   メモリは、その組の系列だけを残す（点ごとに上位が入れ替わって線の数が揺れるのと、CPU とメモリで組が揃わないのを防ぐ）。
use std::sync::Arc;
use std::time::{Duration, Instant};

use machine_metrics_view_core::metrics::{Now, Range, Sample, Series, Window};
use machine_metrics_view_core::section::Section;
use machine_metrics_view_core::text::Text;
use tokio::sync::Mutex;

use crate::prometheus::{Labels, Prometheus};

/// 答えを控える長さ。
pub const KEEP: Duration = Duration::from_secs(15);

/// 出す container の数（`/api/now` の CPU の多い順）。
pub const CONTAINERS: usize = 12;

/// 出す process の数（CPU の多い順）。
pub const PROCESSES: usize = 10;

/// 値の名の付け方。
#[derive(Clone, Copy, Debug)]
pub enum Name {
    /// 決めた語。
    Fixed(&'static str),
    /// 系列の label の値（label の無い系列は除く）。
    Label(&'static str),
}

impl Name {
    fn of(self, labels: &Labels) -> Option<String> {
        match self {
            Self::Fixed(name) => Some(name.to_owned()),
            Self::Label(label) => labels.get(label).cloned(),
        }
    }
}

/// 1 つの問い。窓ごとの PromQL（無い窓では聞かない）。
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub name: Name,
    pub now: Option<&'static str>,
    pub hour: Option<&'static str>,
    pub day: Option<&'static str>,
}

impl Ask {
    /// 窓 `window` の PromQL。
    pub const fn range(&self, window: Window) -> Option<&'static str> {
        match window {
            Window::Hour => self.hour,
            Window::Day => self.day,
        }
    }
}

/// どの窓でも同じ問い（率でない値）。
const fn every(name: Name, promql: &'static str) -> Ask {
    Ask {
        name,
        now: Some(promql),
        hour: Some(promql),
        day: Some(promql),
    }
}

/// 率の問い（`/api/now` と 1h は `short`、24h は `long`）。
const fn rated(name: Name, short: &'static str, long: &'static str) -> Ask {
    Ask {
        name,
        now: Some(short),
        hour: Some(short),
        day: Some(long),
    }
}

/// `/api/now` だけで聞く問い。
const fn now_only(name: Name, promql: &'static str) -> Ask {
    Ask {
        name,
        now: Some(promql),
        hour: None,
        day: None,
    }
}

use Name::{Fixed, Label};

/// 芯ごとの使用率。
pub const CPU: &[Ask] = &[rated(
    Label("cpu"),
    r#"1 - avg by (cpu) (rate(node_cpu_seconds_total{mode="idle"}[1m]))"#,
    r#"1 - avg by (cpu) (rate(node_cpu_seconds_total{mode="idle"}[5m]))"#,
)];
/// load。
pub const LOAD: &[Ask] = &[
    every(Fixed("1m"), "node_load1"),
    every(Fixed("5m"), "node_load5"),
    every(Fixed("15m"), "node_load15"),
];
/// メモリ（purgeable は足さない）。
pub const MEMORY: &[Ask] = &[
    every(Fixed("active"), "node_memory_active_bytes"),
    every(Fixed("wired"), "node_memory_wired_bytes"),
    every(Fixed("compressed"), "node_memory_compressed_bytes"),
    every(Fixed("total"), "node_memory_total_bytes"),
    every(Fixed("swapUsed"), "node_memory_swap_used_bytes"),
];
/// memory pressure（窓の中の最大。1・2・4 の山を残す）。
pub const PRESSURE: &[Ask] = &[rated(
    Fixed("level"),
    "max_over_time(machine_metrics_memory_pressure_level[1m])",
    "max_over_time(machine_metrics_memory_pressure_level[5m])",
)];
/// 温度（sensor が多いので最大だけ）。
pub const TEMPERATURE: &[Ask] = &[every(Fixed("max"), "max(node_thermal_temperature_celsius)")];
/// 網の出入り（`en<数>` の口だけ。lo0・utun などを除く）。
pub const NETWORK: &[Ask] = &[
    rated(
        Fixed("receive"),
        r#"sum(rate(node_network_receive_bytes_total{device=~"en[0-9]+"}[1m]))"#,
        r#"sum(rate(node_network_receive_bytes_total{device=~"en[0-9]+"}[5m]))"#,
    ),
    rated(
        Fixed("transmit"),
        r#"sum(rate(node_network_transmit_bytes_total{device=~"en[0-9]+"}[1m]))"#,
        r#"sum(rate(node_network_transmit_bytes_total{device=~"en[0-9]+"}[5m]))"#,
    ),
];
/// disk の読み書き。
pub const DISK: &[Ask] = &[
    rated(
        Fixed("read"),
        "sum(rate(node_disk_read_bytes_total[1m]))",
        "sum(rate(node_disk_read_bytes_total[5m]))",
    ),
    rated(
        Fixed("written"),
        "sum(rate(node_disk_written_bytes_total[1m]))",
        "sum(rate(node_disk_written_bytes_total[5m]))",
    ),
];
/// container の CPU（`/api/now` は上位だけ、図はみなを読んで server が組を残す）。
pub const CONTAINER_CPU: &[Ask] = &[Ask {
    name: Label("id"),
    now: Some("topk(12, rate(machine_metrics_container_cpu_seconds_total[1m]))"),
    hour: Some("rate(machine_metrics_container_cpu_seconds_total[1m])"),
    day: Some("rate(machine_metrics_container_cpu_seconds_total[5m])"),
}];
/// container のメモリ。
pub const CONTAINER_MEMORY: &[Ask] = &[every(
    Label("id"),
    "machine_metrics_container_memory_usage_bytes",
)];
/// process の CPU（5 分の平均の上位。札の表だけ）。
pub const PROCESSES_CPU: &[Ask] = &[now_only(
    Label("name"),
    "topk(10, rate(machine_metrics_process_cpu_seconds_total[5m]))",
)];
/// 値を集める job が最後に読めた時刻。
pub const FRESH: &[Ask] = &[now_only(
    Label("part"),
    "machine_metrics_job_last_success_timestamp_seconds",
)];

/// 表のみな（試験が、決めた字だけを送るかを見る）。
pub const ALL: [&[Ask]; 11] = [
    CPU,
    LOAD,
    MEMORY,
    PRESSURE,
    TEMPERATURE,
    NETWORK,
    DISK,
    CONTAINER_CPU,
    CONTAINER_MEMORY,
    PROCESSES_CPU,
    FRESH,
];

type Slot<T> = Mutex<Option<(Instant, Arc<T>)>>;

/// 値を読み、控える所。
#[derive(Debug)]
pub struct Metrics {
    prometheus: Option<Prometheus>,
    keep: Duration,
    now: Slot<Now>,
    hour: Slot<Range>,
    day: Slot<Range>,
}

impl Metrics {
    /// `prometheus` は聞く先（無ければ、どの節も「設定されていません」）。`keep` は控える長さ。
    pub fn new(prometheus: Option<&str>, keep: Duration) -> Self {
        Self {
            prometheus: prometheus.map(Prometheus::new),
            keep,
            now: Mutex::new(None),
            hour: Mutex::new(None),
            day: Mutex::new(None),
        }
    }

    /// 今の値（控えが新しければ、控え）。
    pub async fn now(&self) -> Arc<Now> {
        // 鍵を持ったまま読む: 控えの切れた時に同時に来た問い合わせが、Prometheus に重ねて聞かないため。
        let mut slot = self.now.lock().await;
        if let Some((at, answer)) = &*slot
            && at.elapsed() < self.keep
        {
            return answer.clone();
        }
        let answer = Arc::new(self.read_now().await);
        *slot = Some((Instant::now(), answer.clone()));
        answer
    }

    /// 窓 `window` の点の並び（控えが新しければ、控え）。
    pub async fn range(&self, window: Window) -> Arc<Range> {
        let mut slot = match window {
            Window::Hour => self.hour.lock().await,
            Window::Day => self.day.lock().await,
        };
        if let Some((at, answer)) = &*slot
            && at.elapsed() < self.keep
        {
            return answer.clone();
        }
        // container の組は `/api/now` の物（now の鍵は、range の鍵を取らないので、重ねて持っても詰まらない）。
        let now = self.now().await;
        let answer = Arc::new(self.read_range(window, &now).await);
        *slot = Some((Instant::now(), answer.clone()));
        answer
    }

    async fn read_now(&self) -> Now {
        let at = now_millis();
        let p = self.prometheus.as_ref();
        let (
            cpu,
            load,
            memory,
            pressure,
            temperature,
            network,
            disk,
            containers,
            memory_of,
            processes,
            fresh,
        ) = tokio::join!(
            samples(p, CPU),
            samples(p, LOAD),
            samples(p, MEMORY),
            samples(p, PRESSURE),
            samples(p, TEMPERATURE),
            samples(p, NETWORK),
            samples(p, DISK),
            samples(p, CONTAINER_CPU),
            samples(p, CONTAINER_MEMORY),
            samples(p, PROCESSES_CPU),
            samples(p, FRESH),
        );
        let cpu = cpu.map(|mut cpu| {
            cpu.sort_by_key(|one| {
                (
                    one.name.parse::<u32>().unwrap_or(u32::MAX),
                    one.name.clone(),
                )
            });
            cpu
        });
        let containers = containers.map(|all| top(all, CONTAINERS));
        let container_memory = match (&containers, &memory_of) {
            (Section::Ready(top), Section::Ready(all)) => Section::Ready(
                top.iter()
                    .filter_map(|one| all.iter().find(|m| m.name == one.name).cloned())
                    .collect(),
            ),
            (Section::Failed(why), _) | (_, Section::Failed(why)) => Section::Failed(why.clone()),
        };
        let fresh = fresh.map(|mut fresh| {
            fresh.sort_by(|a, b| a.name.cmp(&b.name));
            fresh
        });
        Now {
            at,
            cpu,
            load,
            memory,
            pressure,
            temperature,
            network,
            disk,
            containers,
            container_memory,
            processes: processes.map(|all| top(all, PROCESSES)),
            fresh,
        }
    }

    async fn read_range(&self, window: Window, now: &Now) -> Range {
        let (start, end) = window.span(now_millis() / 1000);
        let p = self.prometheus.as_ref();
        let ask = |asks| series(p, asks, window, start, end);
        let (cpu, load, memory, pressure, temperature, network, disk, containers, container_memory) = tokio::join!(
            ask(CPU),
            ask(LOAD),
            ask(MEMORY),
            ask(PRESSURE),
            ask(TEMPERATURE),
            ask(NETWORK),
            ask(DISK),
            ask(CONTAINER_CPU),
            ask(CONTAINER_MEMORY),
        );
        let cpu = cpu.map(|mut cpu| {
            cpu.sort_by_key(|one| {
                (
                    one.name.parse::<u32>().unwrap_or(u32::MAX),
                    one.name.clone(),
                )
            });
            cpu
        });
        Range {
            window,
            start,
            end,
            step: window.step(),
            cpu,
            load,
            memory,
            pressure,
            temperature,
            network,
            disk,
            containers: only(containers, &now.containers),
            container_memory: only(container_memory, &now.containers),
        }
    }
}

/// 今の時刻（ms）。
fn now_millis() -> i64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

/// Prometheus の設定が無い節の訳。
fn unset() -> Text {
    Text::new("prometheus-unset")
}

/// 値の多い順に `n` 個（同じ値は名の順）。
fn top(mut all: Vec<Sample>, n: usize) -> Vec<Sample> {
    all.sort_by(|a, b| {
        b.value
            .total_cmp(&a.value)
            .then_with(|| a.name.cmp(&b.name))
    });
    all.truncate(n);
    all
}

/// 系列のうち、`/api/now` の container の組の物だけを、その順で残す。組が無ければ、その訳。
fn only(all: Section<Vec<Series>>, top: &Section<Vec<Sample>>) -> Section<Vec<Series>> {
    match (&all, top) {
        (Section::Ready(all), Section::Ready(top)) => Section::Ready(
            top.iter()
                .filter_map(|one| all.iter().find(|s| s.name == one.name).cloned())
                .collect(),
        ),
        (Section::Failed(why), _) | (_, Section::Failed(why)) => Section::Failed(why.clone()),
    }
}

/// 節の今の値（問いの順。1 つでも聞けなければ、その訳）。
async fn samples(prometheus: Option<&Prometheus>, asks: &[Ask]) -> Section<Vec<Sample>> {
    let Some(prometheus) = prometheus else {
        return Section::Failed(unset());
    };
    let mut out = Vec::new();
    for ask in asks {
        let Some(promql) = ask.now else { continue };
        match prometheus.instant(promql).await {
            Ok(found) => {
                let mut found: Vec<Sample> = found
                    .into_iter()
                    .filter_map(|(labels, value)| {
                        Some(Sample {
                            name: ask.name.of(&labels)?,
                            value,
                        })
                    })
                    .collect();
                found.sort_by(|a, b| a.name.cmp(&b.name));
                out.extend(found);
            }
            Err(why) => return Section::Failed(why),
        }
    }
    Section::Ready(out)
}

/// 節の点の並び（問いの順。1 つでも聞けなければ、その訳）。
async fn series(
    prometheus: Option<&Prometheus>,
    asks: &[Ask],
    window: Window,
    start: i64,
    end: i64,
) -> Section<Vec<Series>> {
    let Some(prometheus) = prometheus else {
        return Section::Failed(unset());
    };
    let mut out = Vec::new();
    for ask in asks {
        let Some(promql) = ask.range(window) else {
            continue;
        };
        match prometheus.range(promql, start, end, window.step()).await {
            Ok(found) => {
                let mut found: Vec<Series> = found
                    .into_iter()
                    .filter_map(|(labels, points)| {
                        Some(Series {
                            name: ask.name.of(&labels)?,
                            points,
                        })
                    })
                    .collect();
                found.sort_by(|a, b| a.name.cmp(&b.name));
                out.extend(found);
            }
            Err(why) => return Section::Failed(why),
        }
    }
    Section::Ready(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 窓ごとに別の定数を送る() {
        for asks in ALL {
            for ask in asks {
                let promql = ask.now.unwrap();
                if promql.contains("[1m]") && !promql.starts_with("topk") {
                    // 率の問い: 1h は now と同じ、24h は [5m]。
                    assert_eq!(ask.hour, ask.now, "{promql}");
                    let day = ask.day.unwrap();
                    assert!(day.contains("[5m]") && !day.contains("[1m]"), "{day}");
                }
                if let Some(day) = ask.day {
                    assert!(!day.contains("[1m]"), "{day}");
                }
            }
        }
        assert_eq!(
            CONTAINER_CPU[0].now.unwrap(),
            "topk(12, rate(machine_metrics_container_cpu_seconds_total[1m]))"
        );
        assert_eq!(CONTAINERS, 12);
        assert!(PROCESSES_CPU[0].now.unwrap().starts_with("topk(10, "));
        assert_eq!(PROCESSES, 10);
    }

    #[test]
    fn 上位は値の多い順に_n_個() {
        let one = |name: &str, value| Sample {
            name: name.to_owned(),
            value,
        };
        assert_eq!(
            top(
                vec![one("a", 1.0), one("c", 3.0), one("b", 3.0), one("d", 2.0)],
                3
            ),
            vec![one("b", 3.0), one("c", 3.0), one("d", 2.0)]
        );
    }
}
