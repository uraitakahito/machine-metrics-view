//! machine-metrics-view の画面（egui）。WebAssembly にして、server が配る。
//!
//! machine-metrics の値（host と container・process の負荷）を、光の計器盤として見せる画面。今は骨で、題と版と、
//! 値の読みがまだ無いことを出すだけ。
//! - [`App`]: 画面の状態。HTTP を持たない（ブラウザの言葉も外から渡す）。だから native の試験が、画面を見られる。
//! - [`theme`] は、色と、egui の見た目の決まり（暗い地だけ）。[`i18n`] は、字の言葉（日本語と英語。`locales/*/main.ftl`）。
//! - `web`（wasm の時だけ）: ブラウザの入口。JavaScript（`boot.js`）が呼ぶ `WebHandle`。描き手は WebGL2 だけ。
mod app;
pub mod i18n;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Status};
pub use i18n::Lang;
