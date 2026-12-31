// 画面に値を返すエンドポイント（/api/now・/api/range）を、Prometheus の代わり（e2e/stub.mjs）に向けた server で読む。
import { expect, test } from '@playwright/test';

/** 節が読めていれば、その中身。 */
const ready = (section: { state: string; data: unknown }) => {
  expect(section.state).toBe('ready');
  return section.data as { name: string }[];
};

test('今の値: どの節も読め、container は 12 個・process は 10 個', async ({ request }) => {
  const answer = await request.get('/api/now');
  expect(answer.status()).toBe(200);
  expect(answer.headers()['cache-control']).toBe('no-store');
  const now = await answer.json();
  expect(ready(now.cpu).map((s) => s.name)).toEqual(['0', '1', '2', '3', '4', '5', '6', '7']);
  for (const name of ['load', 'memory', 'pressure', 'temperature', 'network', 'disk', 'fresh']) ready(now[name]);
  const containers = ready(now.containers).map((s) => s.name);
  expect(containers).toHaveLength(12);
  expect(ready(now.containerMemory).map((s) => s.name)).toEqual(containers);
  expect(ready(now.processes)).toHaveLength(10);
});

test('点の並び: 24 時間の窓は 5 分ごと 288 点で、container は今の組だけ', async ({ request }) => {
  const now = await (await request.get('/api/now')).json();
  const range = await (await request.get('/api/range?window=24h')).json();
  expect(range.window).toBe('24h');
  expect(range.step).toBe(300);
  expect((range.end - range.start) / 300 + 1).toBe(288);
  const load = ready(range.load) as unknown as { points: [number, number][] }[];
  expect(load[0].points).toHaveLength(288);
  expect(ready(range.containers).map((s) => s.name)).toEqual(ready(now.containers).map((s) => s.name));
});

test('知らない窓は 400', async ({ request }) => {
  const answer = await request.get('/api/range?window=7d');
  expect(answer.status()).toBe(400);
  expect(answer.headers()['x-amzn-errortype']).toBe('ValidationException');
});
