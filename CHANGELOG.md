# 変えたこと

版ごとに、画面と、読む先（machine-metrics の Prometheus）に要る事と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- 骨: server（アクセス制御・`/healthz`・画面の file・`/licenses/`）と、WebGL2 で描く画面の枠（題と版）。
- 読み: server が Prometheus に決めた問いだけを送り、今の値（`/api/now`）と 1 時間・24 時間の点の並び（`/api/range`）を返す（15 秒控える）。
