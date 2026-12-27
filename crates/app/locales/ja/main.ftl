# 画面の字（日本語）。英語の字は ../en/main.ftl に、同じ鍵で置く（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 引数（{ $名 }）は画面が埋める。鍵のうち、upstream- と prometheus-unset は、server が答えに書く訳の鍵。

# 画面の頭
version = 版 { $version }

# 盤
not-yet = 値の読みは、まだ作っていません。

# 並べる字の区切り
list-separator = ・

# 呼ぶ先を読めない（server が答えに書く訳）
prometheus-unset = Prometheus の聞く先が設定されていません（MACHINE_METRICS_VIEW_PROMETHEUS_URL）
upstream-slow = 時間内に答えがありません
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください
