# 変えたこと

版ごとに、画面と、読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- 骨: server（アクセス制御・`/healthz`・画面の file・`/licenses/`）と、WebGL2 で描く画面の枠（題と版）。
- 読み: server が Prometheus に決めた問いだけを送り、今の値（`/api/now`）と 1 時間・24 時間の点の並び（`/api/range`）を返す（15 秒控える）。
- 計器盤: 画面が 16 秒ごとに読み直し、今の値の札・container と process の表・1 時間と 24 時間の線の図を 2D で描く。値を集める job が 90 秒より長く読めていない部の節には「古い値」を出す。
- 光の盤: 計器盤の上に、芯ごとの光る柱と 1 分の尾・container の光の粒の環・memory pressure の色の地を WebGL2 の shader で描く（注意より上で脈打つ。値の替わりは補って移す。動きを減らす設定では、補いと脈を止める）。
