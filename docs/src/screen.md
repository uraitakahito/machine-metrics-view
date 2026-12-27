# 画面

画面は `/` の 1 枚。言葉はブラウザの言葉で決める（`ja` で始まれば日本語、ほかは英語）。地は暗い色だけ（OS の明暗の設定には合わせない）。描き手は WebGL2 だけ（WebGPU は使わない。ブラウザごとに描き方が分かれないように）。

今は 2D の計器盤で、上から次を出す:

- **上の帯**: 製品の名（`machine-metrics-view`）と版と、server が値を読んだ時刻（日本の時刻）。
- **今の値の札**: CPU（芯の平均と芯の数）・load（1 分・5 分・15 分）・メモリ（active・wired・compressed の和と、全部・swap）・memory pressure（ふつう・注意・危険）・温度（最も高い sensor）・網（受けと送り）・disk（読みと書き）。
- **表**: CPU の多い container 12 個（CPU とメモリ）と、CPU の多い process 10 個（`(other)` は、ほかをまとめた行）。CPU は 1 つの芯を 100% として数える。
- **移り**: 窓の札（1 時間・24 時間）と、線の図 7 つ（CPU は芯ごと・load・メモリ・網・disk・container の CPU とメモリ）。図の下の札の順が、線の色の順。点の無い間（値を読めなかった間）は線を切る。

開いた時と、その後 15 秒ごとに `GET /api/now` と `GET /api/range` を読み直す（server も 15 秒控えるので、それより早く読んでも値は変わらない）。節ごとに読めた・読めなかったを分けて出し、読めなかった節には訳を出す（ほかの節は出す）。画面の全部を読めなければ、訳と「読み直す」を出す。

値を集める job の部（`container`・`pressure`・`process`）の最後に読めた時刻が、server の読んだ時刻より 90 秒（15 秒の読みの 6 回）より古ければ、その部の節（container の表・memory pressure の札・process の表）に「古い値」を出す。host の値（CPU など）は Prometheus が自分で集めるので、古さを出さない。

窓は URL の引数 `window`（`1h`・`24h`。無ければ・知らない字なら 1 時間）で決める。窓の札を押すと、引数を替えて履歴に積む（戻る・進むで窓も戻る）。

画面は canvas 1 枚で、今の状態を `document.body` の `data-` の欄に書く。ブラウザの試験が読む。

| 欄 | 値 |
|---|---|
| `data-state` | 描けたら `ready` |
| `data-lang` | `ja` か `en` |
| `data-window` | `1h` か `24h` |
| `data-now`・`data-range` | `/api/now`・`/api/range` の読み（`loading`・`ready`・`failed`） |
| `data-stale` | 古い job の部（`container,process` のように `,` でつなぐ。無ければ空） |
