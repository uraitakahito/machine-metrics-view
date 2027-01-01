//! machine-metrics-view の、server と画面で共用する crate: 答えの型と、純な計算。server と画面（`crates/app`）の両方が使う。
//!
//! ここには、native でも WebAssembly でも build できる物だけを置く（HTTP・時計・file には触れない。今の時刻は、呼ぶ側が渡す）。
//!
//! - [`section`]・[`text`]・[`problem`]: 節ごとの成否・画面に出す字（訳の鍵と値）・誤りの答えの本文。
//! - [`clock`]・[`query`]: 時刻・URL の引数。
//! - [`metrics`] は、画面が読む値の答えの型（`/api/now`・`/api/range`）と窓。

pub mod clock;
pub mod metrics;
pub mod problem;
pub mod query;
pub mod section;
pub mod text;

/// 製品の名（画面の題・記録の行に出す字）。
pub const NAME: &str = "machine-metrics-view";

/// バージョン（workspace の `Cargo.toml` の `version`）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 名とバージョン() {
        assert_eq!(NAME, "machine-metrics-view");
        // バージョンは `<数>.<数>.<数>` の形。
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION}");
        assert!(
            parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
            "{VERSION}"
        );
    }
}
