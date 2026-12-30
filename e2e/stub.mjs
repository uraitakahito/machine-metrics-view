// machine-metrics の Prometheus の代わり（ブラウザの試験と、公開する写しを撮る時だけが使う。作り物の値）。HTTP API の形で、
// machine-metrics-view が送る問い（crates/server/src/metrics.rs の表）だけに答える（ほかの問いの字は 400、ほかのパスは 404）:
//   GET /healthz                                       ok
//   GET /api/v1/query?query=                           今の値（resultType は vector）
//   GET /api/v1/query_range?query=&start=&end=&step=   点の並び（resultType は matrix）
// 値は時刻（秒）から決まる作り物で、同じ時刻なら、いつ聞いても同じ。コアは 8 つ、container は 14 個、process は 12 個（名はみな作り物）。
// job の最後に読めた時刻は、container と pressure は 10 秒前、process だけは 10 分前（画面の「古い値」を見るため）。
//   STUB_LISTEN  待ち受ける所（既定は 127.0.0.1:0。取れた port を、起きた行 `listen=127.0.0.1:<port>` に出す）
import { createServer } from 'node:http';

const CORES = 8;
const CONTAINERS = Array.from({ length: 14 }, (_, i) => `sample-${String(i + 1).padStart(2, '0')}.box`);
const PROCESSES = ['alpha', 'bravo', 'charlie', 'delta', 'echo', 'foxtrot', 'golf', 'hotel', 'india', 'juliett', 'kilo', '(other)'];
const GiB = 1024 ** 3;

/** 0〜1 を揺れる作り物の波（`seed` ごとに形が違う）。 */
const wave = (t, seed) => 0.5 + 0.45 * Math.sin(t / (600 + seed * 97) + seed);

/** 系列（label と、時刻 t の値）。 */
const one = (value, labels = {}) => [{ labels, value }];
const many = (label, names, value) => names.map((name, i) => ({ labels: { [label]: name }, value: (t) => value(t, i) }));

/** 問いの字（窓の字 [1m]・[5m] を除いた物）と、その系列。 */
const ANSWERS = [
  [/^1 - avg by \(cpu\) \(rate\(node_cpu_seconds_total\{mode="idle"\}\[\]\)\)$/, () =>
    many('cpu', Array.from({ length: CORES }, (_, i) => String(i)), (t, i) => wave(t, i) * (i < 4 ? 0.9 : 0.4))],
  [/^node_load1$/, () => one((t) => 2 + 6 * wave(t, 1))],
  [/^node_load5$/, () => one((t) => 2 + 5 * wave(t, 2))],
  [/^node_load15$/, () => one((t) => 2 + 4 * wave(t, 3))],
  [/^node_memory_active_bytes$/, () => one((t) => (6 + 3 * wave(t, 4)) * GiB)],
  [/^node_memory_wired_bytes$/, () => one(() => 3 * GiB)],
  [/^node_memory_compressed_bytes$/, () => one((t) => (1 + 2 * wave(t, 5)) * GiB)],
  [/^node_memory_total_bytes$/, () => one(() => 16 * GiB)],
  [/^node_memory_swap_used_bytes$/, () => one((t) => wave(t, 6) * GiB)],
  [/^max_over_time\(machine_metrics_memory_pressure_level\[\]\)$/, () => one((t) => (wave(t, 7) > 0.9 ? 2 : 1))],
  [/^max\(node_thermal_temperature_celsius\)$/, () => one((t) => 45 + 30 * wave(t, 8))],
  [/^sum\(rate\(node_network_receive_bytes_total\{device=~"en\[0-9\]\+"\}\[\]\)\)$/, () => one((t) => 2e6 * wave(t, 9))],
  [/^sum\(rate\(node_network_transmit_bytes_total\{device=~"en\[0-9\]\+"\}\[\]\)\)$/, () => one((t) => 5e5 * wave(t, 10))],
  [/^sum\(rate\(node_disk_read_bytes_total\[\]\)\)$/, () => one((t) => 8e6 * wave(t, 11))],
  [/^sum\(rate\(node_disk_written_bytes_total\[\]\)\)$/, () => one((t) => 4e6 * wave(t, 12))],
  [/^topk\(12, rate\(machine_metrics_container_cpu_seconds_total\[\]\)\)$/, () => top(containerCpu(), 12)],
  [/^rate\(machine_metrics_container_cpu_seconds_total\[\]\)$/, () => containerCpu()],
  [/^machine_metrics_container_memory_usage_bytes$/, () => many('id', CONTAINERS, (t, i) => (50 + 40 * i) * 1024 ** 2)],
  [/^topk\(10, rate\(machine_metrics_process_cpu_seconds_total\[\]\)\)$/, () =>
    top(many('name', PROCESSES, (t, i) => 0.05 + 0.6 * wave(t, 20 + i) / (i + 1)), 10)],
  [/^machine_metrics_job_last_success_timestamp_seconds$/, () =>
    many('part', ['container', 'pressure', 'process'], (t, i) => t - (i === 2 ? 600 : 10))],
];

function containerCpu() {
  return many('id', CONTAINERS, (t, i) => 0.02 + 0.8 * wave(t, 30 + i) / (i + 1));
}

/** 今の時刻の値で、多い順に n 個（Prometheus の topk）。 */
function top(list, n) {
  const now = Math.floor(Date.now() / 1000);
  return [...list].sort((a, b) => b.value(now) - a.value(now)).slice(0, n);
}

/** 問いの字に当たる系列。知らない字は無い。 */
function series(query) {
  const bare = (query ?? '').replace(/\[(1m|5m)\]/g, '[]');
  const found = ANSWERS.find(([pattern]) => pattern.test(bare));
  return found ? found[1]() : undefined;
}

const send = (response, status, body) => {
  response.writeHead(status, { 'content-type': 'application/json' });
  response.end(JSON.stringify(body));
};
const unknown = (response) =>
  send(response, 400, { status: 'error', errorType: 'bad_data', error: '作り物の Prometheus が知らない問い' });
const metric = (labels) => ({ instance: '127.0.0.1:9100', job: 'node', ...labels });

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  if (request.method !== 'GET') return send(response, 405, { status: 'error', errorType: 'bad_data', error: 'GET だけ' });
  if (url.pathname === '/healthz') return send(response, 200, { status: 'ok' });
  const found = series(url.searchParams.get('query'));
  if (url.pathname === '/api/v1/query') {
    if (!found) return unknown(response);
    const now = Date.now() / 1000;
    const result = found.map(({ labels, value }) => ({ metric: metric(labels), value: [now, String(value(Math.floor(now)))] }));
    return send(response, 200, { status: 'success', data: { resultType: 'vector', result } });
  }
  if (url.pathname === '/api/v1/query_range') {
    const [start, end, step] = ['start', 'end', 'step'].map((name) => Number(url.searchParams.get(name)));
    if (!found || !(step > 0) || !(start <= end)) return unknown(response);
    const result = found.map(({ labels, value }) => {
      const values = [];
      for (let t = start; t <= end; t += step) values.push([t, String(value(t))]);
      return { metric: metric(labels), values };
    });
    return send(response, 200, { status: 'success', data: { resultType: 'matrix', result } });
  }
  return send(response, 404, { status: 'error', errorType: 'not_found', error: '無いパス' });
});

const [host, port] = (process.env.STUB_LISTEN || '127.0.0.1:0').split(':');
server.listen(Number(port), host, () => {
  const address = server.address();
  // 起きた行（playwright.config.ts が port を読む）。port の後に空白を置く。
  console.log(`stub listen=${address.address}:${address.port} ready`);
});
