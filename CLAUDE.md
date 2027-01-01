# machine-metrics-view

machine-metrics の値（host の CPU・load・メモリ・memory pressure・disk・ネットワーク・温度と、container・process ごとの負荷）を、光の計器盤として見せる画面。データは machine-metrics の Prometheus の HTTP API から server が読む。課題は MM-3（計画は MM-3 の plan-3）。構成は token-usage-view を雛形に写し、光の層は local-issues-view の `chart/gpu.rs`・`glow.wgsl` を雛形にする。

## システム構成

- `crates/server`: 画面を配る server（package `machine-metrics-view`・binary `machine-metrics-view-server`）。アクセス制御・`/healthz`・画面の file・`/licenses/`・値を返すエンドポイント（`src/metrics.rs` の PromQL の表と控え・`src/prometheus.rs` の呼び方）。data も鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（名とバージョン・訳の鍵と値・節ごとの成否・誤りの答えの本文・時刻と URL の引数の字・`/api/…` の答えの型と窓（`src/metrics.rs`））。HTTP・時計・file に触れない。wasm でも build する。
- `crates/app`: 画面（egui を WebAssembly にして server が配る）。描き手は wgpu の WebGL2 だけ（`src/web.rs` の `options()`。Cargo.toml も webgpu を入れない）。暗い地だけ。字は `locales/{ja,en}/main.ftl`。
- 設定は `MACHINE_METRICS_VIEW_LISTEN`（既定 `127.0.0.1:8824`）・`MACHINE_METRICS_VIEW_PROMETHEUS_URL`（既定は無し。動かす所の聞く先は `docs/src/run.md`）だけ。

## 段

骨 → 読み（server が決めた PromQL だけを投げ、`/api/now`・`/api/range` を返す）→ 2D の計器盤（egui のパネル・表・線の図。16 秒ごとに読み直し、90 秒より古い job の部を出す）→ 光の層（WGSL。`crates/app/src/glow.rs`・`glow.wgsl`・`gpu.rs`）→ v0.1.0 → v0.1.1 → v0.1.2 → v0.1.3（今）。段ごとに、要る物（エンドポイント・部品・試験・e2e の偽の Prometheus）をその段で足す。先の段の物を先に置かない。例外は server と画面で共用する crate（`crates/core`）の小さな道具（`clock`・`query`・`section`・`problem`）で、雛形のまま置く（読みの段から使う）。

## 決まり

- push は `roster push`。worktree は `../machine-metrics-view-worktrees/<branch の / を - に>` に置く。cargo の target を worktree の外の共有の置き場に置く時は、流す前に worktree の根で `git ls-files -z | xargs -0 touch -c` を打つ。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `machine-metrics-view` の container と、読む先の Prometheus の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。
- 手元で試す口は、TPM が分けた帯（MM-3 は `18910`〜`18919`）から取り、動かしている口（`8824`）と重ならない物にする。docs と `ci/smoke-image.sh` の `18910` は例。
- 本の図（`docs/figures/`）は、`docs/figures/` で `roster figure draft <名>.draft` を打ってから `roster figure svg <名>.draft --out <名>.svg` で描く（下書きの書き方は roster の `figures-place.md`）。docs には命令の名を書かない（下の決まり）。
- 公開する写し（本・README・PR）は、作り物の値に向けた画面から撮る（host の process や container の名を写さない）。
- repo の字に、ほかの道具の名と、1 台の環境やある人の手元を指す言い方を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。製品の動く所は「machine-metrics-view を動かす環境」、127.0.0.1 の内外と値を集める先は「host」と書く。
