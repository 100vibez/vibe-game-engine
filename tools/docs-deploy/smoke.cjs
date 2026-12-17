const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');

async function checkPage(page, origin, path, status = 200) {
  const response = await page.request.get(origin + '/' + path);
  assert.equal(response.status(), status, path);
  assert.match(response.headers()['x-robots-tag'] || '', /noindex/);
  assert.equal(new URL(response.url()).origin, origin);
  return response.text();
}

async function checkSite(browser, group, origin, revision) {
  const page = await browser.newPage({ viewport: { width: 390, height: 840 } });
  page.setDefaultTimeout(15000);
  const manual = group === 'manual';
  const check = (path, status) => checkPage(page, origin, path, status);
  assert.equal((await check('revision.txt')).trim(), revision);
  await check('missing-' + revision, 404);
  await check('index.html');
  if (manual) {
    assert.match(await check('tasks/editor.play.md'), /Play in the viewport/i);
    assert.match(await check('api/vibe_engine/struct.Game.html'), /struct Game/);
  }
  const path = manual ? 'tasks/editor.play.html#play-in-the-viewport' : 'requirements/catalog.html';
  assert.equal((await page.goto(origin + '/' + path)).status(), 200);
  if (manual) assert.equal(await page.locator('#play-in-the-viewport').count(), 1);
  assert.match(await page.locator('.crumb').innerText(), /Development/);
  const other = manual ? 'dev-next' : 'docs-next';
  assert.equal(await page.locator('nav a').last().getAttribute('href'),
    'https://' + other + '.vibe-engine.com/');
  await page.keyboard.press('Control+k');
  await page.getByRole('searchbox').fill(manual ? 'camera' : 'REQ-EDITOR-262');
  await page.locator('#hits a').first().waitFor();
  const links = await page.locator('#hits a').evaluateAll(rows => rows.map(row => row.href));
  assert.ok(links.length && links.every(link => link.startsWith(origin + '/')));
  if (!manual) assert.ok(links[0].endsWith('REQ-EDITOR-262.html'));
  assert.equal((await page.goto(links[0])).status(), 200);
  console.log(group, 'verified', revision);
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    await checkSite(browser, ...process.argv.slice(2));
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error.message.slice(0, 350));
  process.exitCode = 1;
});
