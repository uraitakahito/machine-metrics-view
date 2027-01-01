# 画面の字（日本語）。英語の字は ../en/main.ftl に、同じ鍵で置く（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 引数（{ $名 }）は画面が埋める。鍵のうち、upstream- と prometheus-unset は、server が答えに書く訳の鍵。

# 画面の頭
version = バージョン { $version }
read-at = { $at } に読んだ値

# 読み
loading = 読み込み中
reload = 読み直す
server-unreachable = server に届きません
server-returned = server が { $status } を返しました
server-unreadable = server の答えを読めません
no-value = 値がありません
stale = 古い値（{ $seconds } 秒より長く読めていません）

# 今の値のパネル
card-cpu = CPU
cpu-cores = { $cores } コアの平均
card-load = load
card-memory = メモリ
memory-of = 全部で { $total }
memory-swap = swap { $swap }
card-pressure = memory pressure
pressure-normal = ふつう
pressure-warn = 注意
pressure-critical = 危険
card-temperature = 温度（最も高い sensor）
card-network = ネットワーク
network-values = 受け { $receive }・送り { $transmit }
card-disk = disk
disk-values = 読み { $read }・書き { $written }

# 表
glow = 光のグラフィック
glow-note = 左はコアごとの柱（高さが使用率。横の線は 1 分ぶんの値で、古いほど薄い）、右は container の粒の環（大きさがメモリ、明るさが CPU）。地の色は memory pressure で、注意より上では脈打つ。
glow-no-cpu = CPU を読めないので、柱を消しています（下の CPU のパネルに訳）。
containers = container（CPU の多い順）
processes = process（CPU の多い順）
column-name = 名
column-cpu = CPU
column-memory = メモリ

# 線の図
charts = 移り
window-hour = 1 時間
window-day = 24 時間
chart-empty = この窓に値はありません
chart-cpu = CPU（コアごと）
chart-load = load
chart-memory = メモリ
chart-network = ネットワーク
chart-disk = disk
chart-containers = container の CPU
chart-container-memory = container のメモリ
core = コア { $core }
memory-active = active
memory-wired = wired
memory-compressed = compressed
memory-total = 全部
memory-swap-used = swap
flow-receive = 受け
flow-transmit = 送り
flow-read = 読み
flow-written = 書き

# 並べる字の区切り
list-separator = ・

# 呼ぶ先を読めない（server が答えに書く訳）
prometheus-unset = Prometheus の聞く先が設定されていません（MACHINE_METRICS_VIEW_PROMETHEUS_URL）
upstream-slow = 時間内に答えがありません
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください
