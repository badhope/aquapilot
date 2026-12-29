#!/usr/bin/env node
/*
 * v0.2.36 CSP-safe CSV regression: /samples.csv must parse and render the trend
 * chart under the strict console CSP (`script-src 'self' 'unsafe-inline'`, no
 * unsafe-eval). Optional env: PLAYWRIGHT_CORE, CHROMIUM_PATH, REPORT, BASE,
 * TOKEN (localStorage bearer for a seeded demo account), or USER/PASS (UI login).
 */
const fs = require('fs');
const BASE = (process.env.BASE || 'http://127.0.0.1:5173').replace(/\/$/, '');
const REPORT = process.env.REPORT || '';
const playwright = require(process.env.PLAYWRIGHT_CORE || '/home/user/Doubao/chats/38455916662454018/aquapilot/node_modules/playwright-core');
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await playwright.chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/local/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--disable-dev-shm-usage'],
  });
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 } });
  if (process.env.TOKEN) {
    await ctx.addInitScript((t) => { try { localStorage.setItem('aquapilot-session-token', t); } catch (_) {} }, process.env.TOKEN);
  }
  const page = await ctx.newPage();
  const state = { base: BASE, checks: {}, toasts: [], errors: [], badHttp: [], passed: false };
  page.on('console', (m) => { if (m.type() === 'error') state.errors.push(m.text().slice(0, 240)); });
  page.on('pageerror', (e) => state.errors.push(String(e).slice(0, 240)));
  page.on('response', (r) => { if (r.status() >= 400) state.badHttp.push(`${r.status()} ${new URL(r.url()).pathname}`); });
  await page.goto(BASE + '/', { waitUntil: 'domcontentloaded', timeout: 240000 });
  await page.waitForFunction(() => window.AquaRender?.getState?.().ready, null, { timeout: 90000 });
  if (process.env.USER && process.env.PASS) {
    await page.click('#account-btn');
    await sleep(300);
    await page.fill('#login-identifier', process.env.USER);
    await page.fill('#login-password', process.env.PASS);
    await page.click('#login-submit');
    await page.waitForFunction(() => /账号\s*·/.test(document.querySelector('#account-btn')?.textContent || ''), null, { timeout: 20000 });
    if (await page.locator('#account-close').isVisible().catch(() => false)) await page.click('#account-close');
    await sleep(6000);
  }
  await page.locator('.tabnav [data-tab="results"]').click();
  await sleep(3500);
  await page.waitForFunction(() => document.querySelector('[data-tab-panel="results"]:not(.hidden)'), null, { timeout: 20000 }).catch(() => {});
  // wait for the trend chart SVG to appear (samples.csv fetch + parse + d3 render)
  await page.waitForFunction(() => {
    const svg = [...document.querySelectorAll('svg')].find((s) => s.clientWidth > 300 && s.querySelectorAll('path').length >= 2);
    return Boolean(svg);
  }, null, { timeout: 60000 }).catch(() => {});
  await sleep(1200);
  const snap = await page.evaluate(() => {
    const toasts = [...document.querySelectorAll('.toast')].map((e) => e.textContent.trim()).filter(Boolean);
    const charts = [...document.querySelectorAll('svg')].filter((s) => s.clientWidth > 300).map((s) => ({ w: s.clientWidth, h: s.clientHeight, paths: s.querySelectorAll('path').length }));
    const body = document.body.innerText;
    const exp = /([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})/i.exec(body);
    return { toasts, charts, hasUnsafeEvalToast: body.includes('unsafe-eval'), hasLoadFailToast: body.includes('采样加载失败'), sampleCsvButtons: [...document.querySelectorAll('button,a')].filter((b) => /CSV|采样/.test(b.textContent || '')).length, experimentId: exp ? exp[0] : null };
  });
  state.toasts = snap.toasts;
  state.charts = snap.charts;
  state.experimentId = snap.experimentId;
  state.checks.chartSvgRendered = snap.charts.some((c) => c.paths >= 2);
  state.checks.noUnsafeEvalToast = !snap.hasUnsafeEvalToast;
  state.checks.noSampleLoadFailureToast = !snap.hasLoadFailToast;
  state.checks.noConsoleErrors = state.errors.length === 0;
  state.checks.noBadHttp = state.badHttp.length === 0;
  state.passed = Object.values(state.checks).every(Boolean);
  await browser.close();
  if (REPORT) fs.writeFileSync(REPORT, JSON.stringify(state, null, 2) + '\n');
  console.log(JSON.stringify(state));
  process.exit(state.passed ? 0 : 1);
})().catch((e) => { console.error(e); process.exit(1); });
