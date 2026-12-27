// ほかの試験より先に 1 度だけ: 起こした machine-metrics-view-server が画面を埋め込んだ物か（/healthz）と、Prometheus の代わり
// （e2e/stub.mjs）が起きているかを確かめる。
import { expect, test as setup } from '@playwright/test';
import { SERVER, STUB } from './helpers';

setup('画面を埋め込んだ machine-metrics-view-server と、Prometheus の代わりが起きている', async ({ request }) => {
  const health = await request.get(`${SERVER}/healthz`);
  expect(health.status()).toBe(200);
  expect((await health.json()).web, 'machine-metrics-view-server が画面を埋め込んでいる（先に ci/build-web.sh を流す）').toBe('built');

  const stub = await request.get(`${STUB}/healthz`);
  expect(stub.status()).toBe(200);
});
