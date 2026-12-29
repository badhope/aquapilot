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
  const report = { base: BASE, expectLocal: EXPECT_LOCAL, desktop: { tabs: {}, errors: [], features: {} }, mobile: { tabs: {}, errors: [], features: {} }, passed: false };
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

      // v0.2.33: light-theme sub-navigation, Cytoscape graph, command palette, compact mode, quick tools.
      const f = report[mode].features;
      const noDocumentOverflow = () => page.evaluate(() =>
        document.documentElement.scrollWidth <= window.innerWidth + 1 && document.body.scrollWidth <= window.innerWidth + 1);
      await page.evaluate(() => document.querySelector('[data-tab="ai"]')?.click());
      await page.waitForTimeout(500);
      await page.waitForFunction(() => !!(window.__aquapilotBridge && window.__aquapilotBridge.state && window.__aquapilotBridge.state.graphCy), { timeout: 15000 });
      await page.waitForTimeout(250);
      f.graphLoaded = await page.evaluate(() => {
        const cy = window.__aquapilotBridge.state.graphCy;
        return Boolean(cy) && cy.nodes().length >= 20 && cy.edges().length >= 20 && document.querySelectorAll('#knowledge-graph canvas').length >= 1;
      });
      f.lightTheme = await page.evaluate(() => {
        const cs = getComputedStyle(document.body);
        const m = cs.backgroundColor.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
        if (!m) return false;
        const sum = Number(m[1]) + Number(m[2]) + Number(m[3]);
        const card = getComputedStyle(document.querySelector('.card')).backgroundColor.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
        const cardSum = card ? Number(card[1]) + Number(card[2]) + Number(card[3]) : 0;
        return sum > 600 && cardSum > 700;
      });
      f.subnavs = { ai: {}, ind: {}, bench: {} };
      for (const sub of ['plan', 'lab', 'replay', 'graph']) {
        await page.evaluate((x) => document.querySelector(`[data-ai-sub="${x}"]`)?.click(), sub);
        await page.waitForTimeout(220);
        f.subnavs.ai[sub] = await page.evaluate((x) => {
          const active = document.querySelector('[data-ai-sub].active')?.dataset.aiSub === x;
          const groups = [...document.querySelectorAll('[data-ai-group]:not(.hidden)')].map((g) => g.dataset.aiGroup);
          return active && groups.length === 1 && groups[0] === x;
        }, sub) && await noDocumentOverflow();
      }
      await page.evaluate(() => document.querySelector('[data-ai-sub="graph"]')?.click());
      await page.waitForTimeout(250);
      f.graphInteractions = await page.evaluate(() => {
        const cy = window.__aquapilotBridge.state.graphCy;
        const before = cy.nodes('.dimmed').length;
        document.querySelector('[data-graph-filter="ai"]')?.click();
        const dimmedAi = cy.nodes('.dimmed').length;
        document.querySelector('[data-graph-filter="all"]')?.click();
        const search = document.querySelector('#graph-search');
        if (search) { search.value = '曝气'; search.dispatchEvent(new Event('input', { bubbles: true })); }
        const dimmedSearch = cy.nodes('.dimmed').length;
        if (search) { search.value = ''; search.dispatchEvent(new Event('input', { bubbles: true })); }
        const select = document.querySelector('#graph-node-select');
        const opts = select ? select.querySelectorAll('option').length : 0;
        const node = cy.nodes().filter((n) => n.id() === 'ctl-aeration')[0] || cy.nodes()[0];
        node.emit('tap');
        const detailText = document.querySelector('#graph-detail')?.textContent || '';
        return before === 0 && dimmedAi > 0 && dimmedSearch > 0 && opts >= 20 && detailText.includes('曝气') && detailText.includes('好氧');
      });
      await page.evaluate(() => document.querySelector('[data-tab="industrial"]')?.click());
      await page.waitForTimeout(600);
      for (const sub of ['safety', 'assets', 'gateway']) {
        await page.evaluate((x) => document.querySelector(`[data-ind-sub="${x}"]`)?.click(), sub);
        await page.waitForTimeout(220);
        f.subnavs.ind[sub] = await page.evaluate((x) => {
          const active = document.querySelector('[data-ind-sub].active')?.dataset.indSub === x;
          const groups = [...document.querySelectorAll('[data-ind-group]:not(.hidden)')].map((g) => g.dataset.indGroup);
          return active && groups.length === 1 && groups[0] === x;
        }, sub) && await noDocumentOverflow();
      }
      await page.evaluate(() => document.querySelector('[data-tab="bench"]')?.click());
      await page.waitForTimeout(500);
      for (const sub of ['bench', 'data', 'calib']) {
        await page.evaluate((x) => document.querySelector(`[data-bench-sub="${x}"]`)?.click(), sub);
        await page.waitForTimeout(220);
        f.subnavs.bench[sub] = await page.evaluate((x) => {
          const active = document.querySelector('[data-bench-sub].active')?.dataset.benchSub === x;
          const groups = [...document.querySelectorAll('[data-bench-group]:not(.hidden)')].map((g) => g.dataset.benchGroup);
          return active && groups.length === 1 && groups[0] === x;
        }, sub) && await noDocumentOverflow();
      }
      // Command palette + compact mode round-trip
      await page.evaluate(() => document.querySelector('#quick-open')?.click());
      await page.waitForTimeout(200);
      const paletteOpen = await page.evaluate(() => document.querySelector('#command-dialog')?.open === true);
      await page.fill('#command-input', '紧凑模式');
      await page.waitForTimeout(150);
      await page.keyboard.press('Enter');
      await page.waitForTimeout(250);
      const compactOn = await page.evaluate(() => document.documentElement.classList.contains('compact') && localStorage.getItem('aquapilot-compact') === '1');
      const paletteClosed = await page.evaluate(() => document.querySelector('#command-dialog')?.open === false);
      await page.evaluate(() => document.querySelector('#quick-open')?.click());
      await page.waitForTimeout(200);
      await page.fill('#command-input', '舒适模式');
      await page.waitForTimeout(150);
      await page.keyboard.press('Enter');
      await page.waitForTimeout(200);
      const compactOff = await page.evaluate(() => !document.documentElement.classList.contains('compact'));
      f.commandPalette = paletteOpen && compactOn && paletteClosed && compactOff && await noDocumentOverflow();
      // Advanced AI fields folded by default, inputs still present when expanded.
      await page.evaluate(() => document.querySelector('[data-tab="ai"]')?.click());
      await page.waitForTimeout(300);
      await page.evaluate(() => document.querySelector('[data-ai-sub="plan"]')?.click());
      await page.waitForTimeout(220);
      f.advancedFold = await page.evaluate(() => {
        const box = document.querySelector('.advanced-box');
        const closedByDefault = box && !box.open;
        if (box) box.querySelector('summary')?.click();
        const opened = box && box.open;
        const inputsPresent = ['ai-aeration-cap', 'ai-faults', 'ai-scenario', 'ai-mpc', 'ai-field-policy', 'ai-field-fault'].every((id) => !!document.getElementById(id));
        if (box) box.querySelector('summary')?.click();
        return Boolean(closedByDefault && opened && inputsPresent);
      });
      // Copy summary control exists and is disabled without an experiment in this anonymous pass.
      f.quickTools = await page.evaluate(() =>
        Boolean(document.querySelector('#copy-exp-summary') && document.querySelector('#copy-exp-id') && document.querySelector('#back-to-top') && document.querySelector('#graph-export') && document.querySelector('#graph-layout')));
      // v0.2.34: GPU adaptive render quality FAB + dialog (open, inspect, close without document overflow).
      const rq = await page.evaluate(() => {
        const fab = document.querySelector('#render-open');
        if (!fab) return { ok: false, reason: 'no-fab' };
        fab.click();
        const dialog = document.querySelector('#render-dialog');
        const open = Boolean(dialog && dialog.open);
        const box = dialog ? dialog.getBoundingClientRect() : null;
        const inViewport = Boolean(box && box.left >= -1 && box.right <= window.innerWidth + 1);
        const presets = document.querySelectorAll('[data-render-mode]').length;
        const controls = ['render-scale', 'render-cap', 'render-adaptive', 'render-detail', 'render-particles', 'render-aniso', 'render-shadow-size', 'render-shadow-refresh', 'render-ao', 'render-aa', 'render-bloom-strength', 'render-env', 'render-exposure'].every((id) => Boolean(document.getElementById(id)));
        const gpu = (document.querySelector('#render-gpu-name')?.textContent || '').length > 3;
        document.querySelector('#render-done')?.click();
        const closed = Boolean(dialog && !dialog.open);
        return { ok: open && inViewport && presets === 5 && controls && gpu && closed, open, inViewport, presets, controls, gpu, closed };
      });
      f.renderQuality = Boolean(rq.ok);
      f.renderQualityDetail = rq;
      if (SCREENSHOT_DIR) {
        fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
        if (mode === 'desktop') {
          await page.evaluate(() => document.querySelector('[data-tab="ai"]')?.click());
          await page.waitForTimeout(800);
          await page.evaluate(() => document.querySelector('#knowledge-graph-card')?.scrollIntoView({ block: 'start' }));
          await page.waitForTimeout(300);
          await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'ui-acceptance-desktop-graph.png') });
        }
      }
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
    report.passed = modes.every((mode) => {
      const f = report[mode].features;
      const featuresOk = f.graphLoaded && f.lightTheme && f.graphInteractions && f.commandPalette && f.advancedFold && f.quickTools && f.renderQuality
        && ['ai', 'ind', 'bench'].every((group) => Object.values(f.subnavs[group]).every(Boolean));
      return report[mode].errors.length === 0 &&
        Object.values(report[mode].tabs).every((t) => t.noOverflow) &&
        report[mode].probe.noOverflow && featuresOk &&
        (EXPECT_LOCAL
          ? report[mode].probe.provider.includes('本地模型') && report[mode].probe.status.includes('本地模型可达')
          : report[mode].probe.provider.includes('本地规则') && report[mode].probe.status.includes('未配置模型端点（当前本地规则）'));
    });
  } finally {
    await browser.close();
  }
  if (REPORT) {
    fs.mkdirSync(path.dirname(REPORT), { recursive: true });
    fs.writeFileSync(REPORT, JSON.stringify(report, null, 2) + '\n');
  }
  console.log(JSON.stringify({ passed: report.passed, desktop: { errors: report.desktop.errors, probe: report.desktop.probe, features: report.desktop.features }, mobile: { errors: report.mobile.errors, probe: report.mobile.probe, features: report.mobile.features } }, null, 2));
  process.exit(report.passed ? 0 : 1);
})().catch((error) => { console.error(error); process.exit(1); });
