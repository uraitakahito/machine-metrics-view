//! machine-metrics-view の画面（egui）。WebAssembly にして、server が配る。
//!
//! machine-metrics の値（host と container・process の負荷）を、光の計器盤として見せる画面。光のグラフィック（WGSL）と、2D の計器盤（パネル・表・線の図）。
//! - [`App`]: 画面の状態。HTTP と時計を持たない（ブラウザの言葉・URL・今の時刻も外から渡し、読みは [`Effect`] で頼む）。だから
//!   native の試験が、画面を見られる。
//! - `dashboard`: 計器盤（今の値のパネルと表・窓の線の図・古さ）。`chart`（線の図）・`parts`（小さい部品）・`format`（値の字）を使う。
//! - `glow`: 光のグラフィック（コアの柱と尾・container の粒の環・memory pressure の地と脈）の並びと、移る物。`gpu`（wasm の時だけ）が
//!   `glow.wgsl` で描く。
//! - `remote`: server から読む物 1 つの、頼みと答え。
//! - [`theme`] は、色と、egui の見た目の決まり（暗い地だけ）。[`i18n`] は、字の言葉（日本語と英語。`locales/*/main.ftl`）。
//! - `web`（wasm の時だけ）: ブラウザの入口。JavaScript（`boot.js`）が呼ぶ `WebHandle`。描き手は WebGL2 だけ。
mod app;
mod chart;
mod dashboard;
mod format;
mod glow;
#[cfg(target_arch = "wasm32")]
mod gpu;
pub mod i18n;
mod parts;
mod remote;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect, REFRESH, Status};
pub use dashboard::STALE;
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
