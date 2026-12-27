#!/usr/bin/env node
/*
 * Reproducible browser acceptance for the AquaPilot V2 console.
 *
 * Usage:
 *   BASE=http://127.0.0.1:5173 node scripts/ui_acceptance_v2.js
 *   BASE=http://127.0.0.1:5173 EXPECT_LOCAL=1 node scripts/ui_acceptance_v2.js
 * Optional env:
 *   PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core
 *   CHROMIUM_PATH=/usr/local/bin/chromium
 *   REPORT=/tmp/ui-acceptance.json  SCREENSHOT_DIR=/tmp/ui-shots
 *
 * Requires playwright-core and a Chromium binary. No npm dependency is needed
 * at runtime; install playwright-core dev-only when running this check.
 */
const path = require('path');
const fs = require('fs');

const BASE = (process.env.BASE || 'http://127.0.0.1:5173').replace(/\/$/, '');
const EXPECT_LOCAL = process.env.EXPECT_LOCAL === '1';
const REPORT = process.env.REPORT || '';
const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR || '';
const playwright = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const chromium = playwright.chromium || playwright;
const TABS = ['run', 'results', 'topology', 'studies', 'ai', 'est', 'bench', 'industrial'];

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/local/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--disable-dev-shm-usage'],
  });
  const report = { base: BASE, expectLocal: EXPECT_LOCAL, desktop: { tabs: {}, errors: [] }, mobile: { tabs: {}, errors: [] }, passed: false };
  try {
    for (const mode of ['desktop', 'mobile']) {
      const context = await browser.newContext(
        mode === 'desktop'
          ? { viewport: { width: 1600, height: 950 } }
          : { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }
      );
      const page = await context.newPage();
      const errs = report[mode].errors;
      page.on('console', (m) => { if (m.type() === 'error') errs.push(`[console] ${m.text()}`); });
      page.on('pageerror', (e) => errs.push(`[pageerror] ${String(e)}`));
      page.on('response', (r) => { if (r.status() >= 500) errs.push(`[5xx] ${r.status()} ${r.url()}`); });
      await page.goto(BASE + '/', { waitUntil: 'networkidle' });
      await page.waitForTimeout(600);
      for (const tab of TABS) {
        await page.evaluate((t) => document.querySelector(`[data-tab="${t}"]`)?.click(), tab);
        await page.waitForTimeout(tab === 'ai' ? 1200 : 500);
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(100);
        report[mode].tabs[tab] = await page.evaluate(() => ({
          innerWidth: window.innerWidth,
          scrollWidth: document.documentElement.scrollWidth,
          bodyScrollWidth: document.body.scrollWidth,
          noOverflow: document.documentElement.scrollWidth <= window.innerWidth + 1 && document.body.scrollWidth <= window.innerWidth + 1,
        }));
      }
      await page.evaluate(() => document.querySelector('[data-tab="ai"]')?.click());
      await page.waitForTimeout(1200);
      report[mode].aiTabLabel = await page.evaluate(() => ({
        text: document.querySelector('#ai-loop-provider')?.textContent?.trim() || '',
        title: document.querySelector('#ai-loop-provider')?.title || '',
      }));
      await page.evaluate(() => document.querySelector('[data-tab="results"]')?.click());
      await page.waitForTimeout(700);
      const probe = page.locator('#ai-probe-model');
      await probe.scrollIntoViewIfNeeded();
      await page.waitForTimeout(200);
      await probe.click();
      if (EXPECT_LOCAL) {
        await page.waitForFunction(() => (document.querySelector('#ai-models-status')?.textContent || '').includes('本地模型可达'), { timeout: 10000 });
      } else {
        await page.waitForFunction(() => (document.querySelector('#ai-models-status')?.textContent || '').includes('未配置模型端点'), { timeout: 8000 });
      }
      await page.waitForTimeout(250);
      report[mode].probe = await page.evaluate(() => ({
        provider: document.querySelector('#ai-provider')?.textContent?.trim() || '',
        status: document.querySelector('#ai-models-status')?.textContent?.trim() || '',
        statusTitle: document.querySelector('#ai-models-status')?.title || '',
        noOverflow: document.documentElement.scrollWidth <= window.innerWidth + 1 && document.body.scrollWidth <= window.innerWidth + 1,
      }));
      if (SCREENSHOT_DIR) {
        fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
        const file = `ui-acceptance-${mode}${EXPECT_LOCAL ? '-local-model' : '-default-rules'}.png`;
        await page.screenshot({ path: path.join(SCREENSHOT_DIR, file) });
      }
      await context.close();
    }
    const modes = ['desktop', 'mobile'];
    report.passed = modes.every((mode) =>
      report[mode].errors.length === 0 &&
      Object.values(report[mode].tabs).every((t) => t.noOverflow) &&
      report[mode].probe.noOverflow &&
      (EXPECT_LOCAL
        ? report[mode].probe.provider.includes('本地模型') && report[mode].probe.status.includes('本地模型可达')
        : report[mode].probe.provider.includes('本地规则') && report[mode].probe.status.includes('未配置模型端点（当前本地规则）')));
  } finally {
    await browser.close();
  }
  if (REPORT) {
    fs.mkdirSync(path.dirname(REPORT), { recursive: true });
    fs.writeFileSync(REPORT, JSON.stringify(report, null, 2) + '\n');
  }
  console.log(JSON.stringify({ passed: report.passed, desktop: { errors: report.desktop.errors, probe: report.desktop.probe }, mobile: { errors: report.mobile.errors, probe: report.mobile.probe } }, null, 2));
  process.exit(report.passed ? 0 : 1);
})().catch((error) => { console.error(error); process.exit(1); });
