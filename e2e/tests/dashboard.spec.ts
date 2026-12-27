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

test('15 秒ごとに読み直す', async ({ page }) => {
  // 時計は偽にしない（偽の時計は描く回も止め、画面が起きない）。本当に 15 秒待つ。
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-now', 'ready');
  await page.waitForRequest((request) => request.url().endsWith('/api/now'), { timeout: 25_000 });
});
