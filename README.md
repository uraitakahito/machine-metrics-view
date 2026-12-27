# machine-metrics-view

machine-metrics（host の CPU・load・メモリ・memory pressure・disk・網・温度と、container・process ごとの負荷を Prometheus に集める物）の値を見せる画面。Rust の server が Prometheus を読み、WebAssembly と WebGL2 の画面が光の計器盤として描く。作りかけです。

A screen that shows the values collected by machine-metrics (host CPU, load, memory, memory pressure, disk, network, temperature, and per-container and per-process load, stored in Prometheus). A Rust server reads Prometheus, and a WebAssembly and WebGL2 screen draws them as a glowing dashboard. Work in progress.
