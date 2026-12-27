//! 値の字（割合・byte・byte 毎秒・温度・load）。数と単位の記号だけで、言葉に依らない。
//!
//! byte は 1024 ごとの IEC の記号（KiB・MiB・GiB・TiB）。10 より小さければ小数を 1 桁出す。

/// 割合（0〜1）を百分率の字に（`42%`）。
pub fn percent(ratio: f64) -> String {
    format!("{:.0}%", (ratio * 100.0).max(0.0))
}

/// byte の数（`1.5 GiB`）。
pub fn bytes(count: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = count.max(0.0);
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 || value >= 10.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// 1 秒あたりの byte の数（`3.0 MiB/s`）。
pub fn rate(per_second: f64) -> String {
    format!("{}/s", bytes(per_second))
}

/// 温度（`48 °C`）。
pub fn celsius(degrees: f64) -> String {
    format!("{degrees:.0} °C")
}

/// load（`1.25`）。
pub fn load(value: f64) -> String {
    format!("{value:.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 値の字() {
        assert_eq!(percent(0.424), "42%");
        assert_eq!(percent(-0.1), "0%");
        assert_eq!(bytes(512.0), "512 B");
        assert_eq!(bytes(1536.0), "1.5 KiB");
        assert_eq!(bytes(12.0 * 1024.0 * 1024.0), "12 MiB");
        assert_eq!(bytes(64.0 * 1024.0_f64.powi(4) * 1024.0), "65536 TiB");
        assert_eq!(rate(3.0 * 1024.0 * 1024.0), "3.0 MiB/s");
        assert_eq!(celsius(47.6), "48 °C");
        assert_eq!(load(1.254), "1.25");
    }
}
