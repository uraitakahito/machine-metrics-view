# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。バージョンは `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、そのバージョンと、画面を WebAssembly にする時の target（`wasm32-unknown-unknown`）が入って使われる。

Rust のバージョンを上げる時は、`Containerfile` の build の段の image（`rust:<バージョン>-alpine`）の tag と digest も一緒に替える。この image は、Docker Hub でなく ECR Public（`public.ecr.aws/docker/library/rust`。Docker の公式の image の写し）から取る。digest は `docker buildx imagetools inspect public.ecr.aws/docker/library/rust:<バージョン>-alpine` の `Digest`。CI と release は、ECR Public が送り元の IP の月の上限（login 無しで 500 GB。GitHub の runner は IP を共用する）で断った時と、取り直しを使い切った時に、同じ digest を予備の `mirror.gcr.io/library/rust`（Google の、Docker Hub の公式の image の写し）から取って build する（`ci/pull-image.sh --build-args`）。予備は写し（cache）で、古い digest やまだ写していない digest を持たないことがあるので、替えたら `docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest>` が同じ digest を返すかも見る。

CI の job `advisories` の cargo-deny は、release の binary をバージョンと checksum で固定して置く。上げる時は `.github/workflows/ci.yml` の `CARGO_DENY_VERSION` と `CARGO_DENY_SHA256` を一緒に替える（checksum は、[cargo-deny の release](https://github.com/EmbarkStudios/cargo-deny/releases) に付いている `…-x86_64-unknown-linux-musl.tar.gz.sha256` の値）。

依存の crate は、公開から 2 日たっていないバージョンを新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にあるバージョンは、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -p machine-metrics-view-app -- -D warnings   # wasm の時だけ build する code（ブラウザの入口）
cargo test --locked              # 画面（wasm）は build せず、代わりの物を埋め込んだ server で流す
ci/check-wording.sh              # repo の字に、1 台の環境や人の手元を指す言い方と、ほかの道具の名が無いか
ci/test-check-wording.sh         # 上の見張りが、悪い例を当てるか
ci/test-docs-only.sh             # PR が文書だけを変えたかの判じ（ci/docs-only.sh。CI の job changes が使う）の試験
ci/test-docs-build.sh --with-mdbook   # 本の作りの検査（ci/docs-build.sh）の試験（偽の mdbook と、本物の mdbook で欠けた本の写し）
ci/test-pull-image.sh            # image の取りのやり直し（ci/pull-image.sh）の試験（偽の docker で打つ）
ci/test-push-image.sh            # release の image の置きのやり直し（ci/push-image.sh）の試験（偽の docker で打つ）
cargo deny --workspace check advisories licenses   # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
ci/build-web.sh                  # 画面を WebAssembly にして、server が埋め込む置き場に置く
(cd e2e && pnpm install --frozen-lockfile && pnpm test)   # 画面のブラウザの試験（下の「ブラウザの試験」。先に ci/build-web.sh）
ci/docs-build.sh                 # この本を作る（mdbook build docs。ERROR・WARN の行が出たら落とす）
shellcheck ci/*.sh               # ci/ の script の書き方
```

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `machine-metrics-view`・binary `machine-metrics-view-server`）。`src/config.rs` 設定・`src/guard.rs` アクセス制御（時間切れも）・`src/errors.rs` 断る答えの形と字・`src/lib.rs` パス（`/healthz` と、層の重ね方）と設定の既定・`src/metrics.rs` 値を返すエンドポイント（`/api/now`・`/api/range`）と、送る PromQL の表（定数だけ）と 15 秒の控え・`src/prometheus.rs` Prometheus の `query`・`query_range` を呼ぶ所・`src/web.rs` 画面を配るパス・`src/licenses.rs` 許しの文のパス（`/licenses/<名>`）・`build.rs` build した画面（無ければ代わりの物）を埋め込む支度 |
| `crates/server/web-src/` | 画面の入口の HTML・style・画面を起動する script・tab の印（`index.html`・`app.css`・`boot.js`・`favicon.svg`）。inline の script・`<style>` は書かない（CSP が断る。要素の `style` 属性だけは、eframe 0.38 が文字の入力の要素などの位置を書くので許す。egui・eframe のバージョンを上げた時は、ブラウザの試験の「CSP の違反は 0」で、要る許しが増えていないかを見る） |
| `crates/server/web/` | build した画面（`screen.js`・`screen_bg.wasm`）。`ci/build-web.sh` が置く。**git には入れない** |
| `crates/app/` | 画面（package `machine-metrics-view-app`。egui）。`src/lib.rs` 入口・`src/app.rs` 画面の状態と頼み（読み直し・窓）・`src/dashboard.rs` 計器盤（パネル・表・古さ）・`src/chart.rs` 線の図・`src/glow.rs` 光のグラフィックの並びと移る物（補い・尾・脈）・`src/glow.wgsl` 光のグラフィックの shader・`src/gpu.rs` 光のグラフィックの描き手（wasm の時だけ。egui の paint callback）・`src/parts.rs` 小さい部品・`src/format.rs` 値の字・`src/remote.rs` server から読む物・`src/theme.rs` 色（暗い地だけ）・`src/i18n.rs` 字の言葉（`locales/ja/main.ftl`・`locales/en/main.ftl` を埋め込む。Fluent）・`src/web.rs` ブラウザの入口（wasm の時だけ。描き手を WebGL2 に限る・`data-` の欄）。native でも build・test でき（`tests/` は egui_kittest で部品を名で引く。`src/glow.rs` の試験は、wgpu と同じ naga で shader を確かめ、WebGL2 の GLSL ES 300 に変えられるかを見る）、eframe・wgpu・wasm-bindgen は wasm の時だけの依存 |
| `crates/core/` | server と画面で共用する crate（package `machine-metrics-view-core`）。画面の名とバージョン・節ごとの成否・訳の鍵と値・誤りの答えの本文と、時刻・URL の引数の字の書き方と、`/api/…` の答えの型と窓（`src/metrics.rs`）。画面を持たず、async でもない。server と画面の両方が使う（wasm でも build する） |
| `e2e/` | 画面のブラウザの試験（Playwright。下の「ブラウザの試験」）。`stub.mjs` 偽の Prometheus・`tests/` 試験 |
| `ci/` | CI と手元で流す script（下の表） |
| `docs/` | この本（mdBook）。`docs/figures/` は本の図の元と描いた物（下の「本の図」）、`docs/figures.css` は図の色を mdBook の色の型に結ぶ style |

## 本の図

「はじめに」のシステム構成の図は、[Archify](https://github.com/tt-a1i/archify) で描いた SVG（`docs/figures/<名>.svg`）を commit した物です（本を作る時も CI も、Archify を取りに行きません）。元は、同じ置き場の置き場所の図の下書き（`<名>.draft`。囲み・箱・線を 1 行ずつ書く）と、そこから作った Archify の JSON（`<名>.json`）で、SVG の頭の注に、元の file の名と hash が残ります。

- ページには `<figure>\{{#include ../figures/<名>.svg}}</figure>` を 1 行で書きます（SVG は 1 行で空の行が無いので、mdBook は 1 つの HTML の塊として埋めます）。すぐ下に、図の中身を言う段落「図: …」を書きます（SVG の読み上げは題だけなので、中身は段落で言う）。
- 図の色は、SVG が変数（`--fg`・`--bg`・`--mute`・`--line` など）で読み、`docs/figures.css`（`docs/book.toml` の `additional-css`）が mdBook の色の型（light・rust・coal・navy・ayu）の色に結びます。色の型を替えると、図も付いていきます。
- 図を変える時は、下書きを直し、JSON と SVG を描き直して、3 つを一緒に commit します。描き直したら、`ci/docs-build.sh` で作った本を、明るい色の型と暗い色の型の両方で開いて見ます。

## ブラウザの試験

`e2e/` は、画面を本物のブラウザ（Playwright の Chromium）で開く試験です。偽の Prometheus（`e2e/stub.mjs`）と、同じ commit の `machine-metrics-view-server` を、それぞれ `127.0.0.1:0` で起動し、起動した時の記録の行の `listen=` から port を読んで向けます（`e2e/playwright.config.ts`。server の `MACHINE_METRICS_VIEW_PROMETHEUS_URL` を偽の相手に向ける）。Node のバージョンは `e2e/.node-version`、依存は `e2e/pnpm-lock.yaml` のとおりで、公開から 2 日たっていないバージョンは入れません（`e2e/pnpm-workspace.yaml`）。

- 見る物: `/healthz` の `web` が `built`・開くと console の誤りと CSP の違反が無く、画面が起動し（`data-state` が `ready`）、題が `machine-metrics-view`・ブラウザの言葉が `data-lang` に出る。計器盤は、偽の相手に向けて、今の値と 1 時間の点を読む・古い job の部（偽の相手は process だけを 10 分前にしてある）が `data-stale` に出る・URL の窓（`?window=24h`）で 24 時間の点を読み、戻ると 1 時間に戻る・16 秒ごとに読み直す（間が 15 秒より長く 19 秒より短い）・光のグラフィックを WebGL2 で描く（`data-glow` に描いた数が出て、canvas の描き先が WebGL2。動きを減らす設定でも console の誤りが無い）を見ます。画面は canvas 1 枚なので、`document.body` の `data-` の欄を読みます。値を返すエンドポイント（`/api/now`・`/api/range`）は、偽の相手に向けた server から読み、どの節も読める・container は 12 個で CPU とメモリの組が揃う・24 時間の窓は 5 分ごと 288 点・知らない窓は 400 を見ます。
- `stub.mjs` は、machine-metrics-view が送る問い（`crates/server/src/metrics.rs` の表）だけに、時刻から決まる作り物の値で答えます（コア 8 つ・container 14 個・process 12 個。名はみな作り物。ほかの問いの字は 400）。公開する写しも、この相手に向けた画面から撮ります。
- 起動する server は、既定では `cargo build` してから `target/debug/machine-metrics-view-server` を使います。`MACHINE_METRICS_VIEW_E2E_SERVER` で binary を、`MACHINE_METRICS_VIEW_E2E_CHANNEL` で入っているブラウザ（`chrome` など）を指せます。Chromium は `pnpm exec playwright install --only-shell chromium` で入れます。

## ci/ の script

| file | 中身 |
|---|---|
| `build-web.sh` | 画面を WebAssembly にして `crates/server/web/` に置く。wasm-bindgen の CLI は、`Cargo.lock` のバージョンの release の binary を、表の digest と突き合わせて取る |
| `check-wording.sh`・`test-check-wording.sh` | 字の見張りと、その試験 |
| `docs-build.sh`・`test-docs-build.sh` | この本を `mdbook build docs` で作り、ERROR・WARN の行が出たら落とす（mdbook は `\{{#include …}}` の先が無くても exit 0 で終わる。SUMMARY.md の章の file が無い時は、`book.toml` の `create-missing = false` で mdbook が落ちる）と、その試験 |
| `docs-only.sh`・`test-docs-only.sh` | PR が文書（`README.md` と `docs/` の下）だけを変えたかの判じと、その試験 |
| `pull-image.sh`・`test-pull-image.sh` | `Containerfile` の元の image と、release で置いた image を、digest で取る（取り損ねたら、取りだけをやり直す。元の image は、ECR Public が断ったら予備から取る）と、その試験 |
| `check-image.sh`・`check-licenses.sh`・`scan-binary.sh`・`image-contents.txt`・`strings-deny.txt`・`strings-allow.txt` | 出す image に入ってよい物だけが入っているか（中身の一覧・設定・許しの文の一覧・秘密の走査） |
| `smoke-image.sh` | image が空の image の中で起動し、画面を配り、断るべき物を断り、止める合図で 0 で終わり、再起動できるか（手元で流す時は、ほかの試しと口が重ならないよう、空いている口を `SMOKE_PORT` で渡す） |
| `check-release-version.sh`・`test-check-release-version.sh` | tag のバージョンが、`Cargo.toml` のバージョンと `CHANGELOG.md` の節（`## <バージョン>`）と合うか（release の workflow が使う）と、その試験 |
| `is-newest-release.sh`・`test-is-newest-release.sh` | その tag が、rc でないバージョンのうちいちばん新しいか（`latest` を付けるかの判じ）と、その試験 |
| `check-image-absent.sh`・`test-check-image-absent.sh` | そのバージョンの image がまだ registry に無いか（同じバージョンを 2 度置かない）と、その試験 |
| `push-image.sh`・`test-push-image.sh` | release の image を registry に置く（ghcr.io が「unknown blob」などで断ったら、置くだけをやり直す）と、その試験 |

## CI が流す job

| job | 中身 |
|---|---|
| `changes` | PR が文書だけを変えたかを判じる。文書だけなら、`web`・`e2e`・`image`・`advisories` を飛ばす |
| `test` | fmt・clippy（native と wasm）・`cargo test`・字の見張り・ci の script の試験 |
| `web` | 画面を build し、それを埋め込んだ server の試験を流す（`/healthz` の `web` が `built`） |
| `e2e` | arm64 の runner で、画面を build し、それを埋め込んだ server（debug）を、偽の Prometheus（`e2e/stub.mjs`）に向けて起動し、Chromium で画面の試験を流す（落ちたら、報告と写しを残す） |
| `image` | arm64 の runner で `Containerfile` から image を作り、`ci/check-image.sh` と `ci/smoke-image.sh` で見る。元の image は `ci/pull-image.sh` で先に取る（ECR Public から。断られたら予備の `mirror.gcr.io` から。Docker Hub からは取らない） |
| `advisories` | cargo-deny で、依存の弱点と license を見る（PR ごとと、週に 1 度） |

release の tag（`v*`）では `release.yml` が image を置き、release を作る（手順は [release を出す](release.md)）。

この本は `docs.yml` が `ci/docs-build.sh` で作る（PR と main では作れるかと、欠けた本で落ちるかを見るだけ。release の tag と手動の起動で GitHub Pages に出す）。
