// 計器盤を、偽の Prometheus（e2e/stub.mjs）に向けた server を相手に、本物のブラウザで開く。画面は canvas 1 枚なので、見るのは
// `document.body` の `data-` の欄（crates/app/src/web.rs の write）と console。
import { expect, test } from '@playwright/test';
import { body, collectProblems, openReady } from './helpers';

test('開くと今の値と 1 時間の点を読み、古い job の部（stub の process）を出す', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-now', 'ready');
  await expect(body(page)).toHaveAttribute('data-range', 'ready');
  await expect(body(page)).toHaveAttribute('data-window', '1h');
  await expect(body(page)).toHaveAttribute('data-stale', 'process');
  expect(problems).toEqual([]);
});

test('URL の窓で 24 時間の点を読み、戻ると 1 時間に戻る', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-range', 'ready');
  await page.goto('/?window=24h');
  await expect(body(page)).toHaveAttribute('data-window', '24h');
  await expect(body(page)).toHaveAttribute('data-range', 'ready');
  // 同じ頁の中の移り（履歴に積んだ窓）から戻る。
  await page.evaluate(() => history.pushState(null, '', '/'));
  await page.evaluate(() => dispatchEvent(new PopStateEvent('popstate')));
  await expect(body(page)).toHaveAttribute('data-window', '1h');
  await expect(body(page)).toHaveAttribute('data-range', 'ready');
  expect(problems).toEqual([]);
});

test('16 秒ごとに読み直す（早すぎず、遅すぎず）', async ({ page }) => {
  // 時計は偽にしない（偽の時計は描く回も止め、画面が起きない）。本当に待つ。
  const asked: number[] = [];
  page.on('request', (request) => {
    if (request.url().endsWith('/api/now')) asked.push(Date.now());
  });
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-now', 'ready');
  await expect.poll(() => asked.length, { timeout: 25_000 }).toBeGreaterThanOrEqual(2);
  // 描くのは 1 秒ごとなので、間は 16〜17 秒。
  const gap = asked[1] - asked[0];
  expect(gap).toBeGreaterThan(15_000);
  expect(gap).toBeLessThan(19_000);
});

test('光のグラフィックを WebGL2 で描く（動きを減らす設定でも、console の誤りが無い）', async ({ page }) => {
  for (const reducedMotion of ['no-preference', 'reduce'] as const) {
    await page.emulateMedia({ reducedMotion });
    const problems = collectProblems(page);
    await openReady(page);
    await expect(body(page)).toHaveAttribute('data-now', 'ready');
    // 描いた光る物の数（地・コアの柱と尾・container の環と粒）。
    await expect.poll(async () => Number(await body(page).getAttribute('data-glow'))).toBeGreaterThan(14);
    // canvas の描き先は WebGL2（同じ種類で聞くと、eframe が作った物が返る。WebGL1 や WebGPU なら null）。
    const webgl2 = await page.evaluate(() => document.querySelector('canvas')?.getContext('webgl2') != null);
    expect(webgl2).toBe(true);
    expect(problems).toEqual([]);
  }
});
