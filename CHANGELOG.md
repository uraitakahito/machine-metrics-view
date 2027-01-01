# 変えたこと

バージョンごとに、画面と、読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag のバージョンの節（`## <バージョン>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <バージョン>` にする。

## 0.1.3

画面の語の直し。読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・container の名・口）は 0.1.2 と変わらない。image は `ghcr.io/uraitakahito/machine-metrics-view:v0.1.3`（版の上げ方は [セットアップと起動](https://uraitakahito.github.io/machine-metrics-view/run.html#アップデート) の「アップデート」）。

- 画面: 画面を起動できない時に出す文の「画面を起こせません」を「画面を起動できません」に直した。
- 画面: ネットワークの値の題「網」を「ネットワーク」に直した（今の値のパネルと線の図の題）。本・README・code の注の同じ意味の所と、意味の違う所（container ネットワーク・CI の script の注）も「ネットワーク」に揃えた。

## 0.1.2

狭い窓の並べ方の直し。読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・container の名・口）は 0.1.1 と変わらない。image は `ghcr.io/uraitakahito/machine-metrics-view:v0.1.2`（版の上げ方は [セットアップと起動](https://uraitakahito.github.io/machine-metrics-view/run.html#アップデート) の「アップデート」）。

- 画面: 窓が今の値のパネル 7 枚の 1 行（窓でおよそ 1310px）より狭い時（1280px など）に、パネルの並びと、その下の表と線の図の右の列が画面の右で切れていたのを直した。パネルは幅に入る枚数で行を分け、行の枚数を揃えて並べる（6 枚しか入らなければ 4 枚と 3 枚、3 行なら 3・2・2）。

## 0.1.1

画面の語と凡例の並べ方の直し。読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・container の名・口）は 0.1.0 と変わらない。image は `ghcr.io/uraitakahito/machine-metrics-view:v0.1.1`（版の上げ方は [セットアップと起動](https://uraitakahito.github.io/machine-metrics-view/run.html#アップデート) の「アップデート」）。

- 画面: 日本語の見出し「光の盤」を「光のグラフィック」に直した。
- 画面: CPU を読めない時に光のグラフィックに出す文の「CPU の札」を「CPU のパネル」に直した。
- 画面: CPU の数え方の「芯」を「コア」に直した（パネルの「芯 N 本の平均」を「N コアの平均」に、線の図の「CPU（芯ごと）」と凡例の「芯 N」を「CPU（コアごと）」と「コア N」に、光のグラフィックの注も同じく）。本の画面の説明に、画面は値を読めた論理 CPU を 1 つずつ 1 コアと数える（SMT の host では物理のコアの数より多くなることがある）と書き足した。
- 画面: 線の図の凡例で、印と名を分けずに 1 つの項として並べ、図の幅に入らない長い名だけを図の幅で折り返す。

## 0.1.0

初めの版。

- 読む先: machine-metrics の Prometheus の HTTP API（`GET /api/v1/query`・`GET /api/v1/query_range` だけ。書き込まない）。聞く先は `MACHINE_METRICS_VIEW_PROMETHEUS_URL` で渡す。
- 動かし方: image `ghcr.io/uraitakahito/machine-metrics-view:v0.1.0`。待ち受けは `MACHINE_METRICS_VIEW_LISTEN`（image の中の既定は口 8824）。起こし方は [セットアップと起動](https://uraitakahito.github.io/machine-metrics-view/run.html)。
- 骨: server（アクセス制御・`/healthz`・画面の file・`/licenses/`）と、WebGL2 で描く画面の枠（題と版）。
- 読み: server が Prometheus に決めた問いだけを送り、今の値（`/api/now`）と 1 時間・24 時間の点の並び（`/api/range`）を返す（15 秒控える）。
- 計器盤: 画面が 16 秒ごとに読み直し、今の値の札・container と process の表・1 時間と 24 時間の線の図を 2D で描く。値を集める job が 90 秒より長く読めていない部の節には「古い値」を出す。
- 光の盤: 計器盤の上に、芯ごとの光る柱と 1 分の尾・container の光の粒の環・memory pressure の色の地を WebGL2 の shader で描く（注意より上で脈打つ。値の替わりは補って移す。動きを減らす設定では、補いと脈を止める）。
