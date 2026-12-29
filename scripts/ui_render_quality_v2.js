#!/usr/bin/env node
/*
 * v0.2.34 GPU adaptive render-quality browser acceptance.
 *
 * Verifies the full quality ladder on the real console:
 *   auto/low (legacy ceiling) -> dialog/GPU diagnostics -> custom detail rebuild
 *   -> high (SSAO+FXAA, upscaled pixel ratio, 2048 shadow) -> ultra (GTAO+SMAA,
 *   4096 shadow, 16x anisotropy, 1.8x geometry), all tabs rebuild safely,
 *   persistence across reload, reset to auto, and mobile 390x844 dialog fit.
 *
 * Optional env: PLAYWRIGHT_CORE, CHROMIUM_PATH, SCREENSHOT_DIR, REPORT, BASE.
 */
const path = require('path');
const fs = require('fs');

const BASE = (process.env.BASE || 'http://127.0.0.1:5173').replace(/\/$/, '');
const REPORT = process.env.REPORT || '';
const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR || '';
const playwright = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const chromium = playwright.chromium || playwright;
const TAB_SCENE = { run: 'hero', results: 'result', topology: 'topo', studies: 'studies', ai: 'ai', est: 'est', bench: 'bench', industrial: 'gw' };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/local/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--disable-dev-shm-usage'],
  });
  const report = { base: BASE, desktop: { checks: {}, errors: [], badHttp: [] }, mobile: { checks: {}, errors: [], badHttp: [] }, passed: false };
  const attach = (page, bucket) => {
    page.on('console', (msg) => { if (msg.type() === 'error') bucket.errors.push(msg.text().slice(0, 240)); });
    page.on('pageerror', (err) => bucket.errors.push(String(err).slice(0, 260)));
    page.on('response', (res) => { if (res.status() >= 400) bucket.badHttp.push(`${res.status()} ${new URL(res.url()).pathname}`); });
  };
  const waitReady = async (page) => {
    await page.waitForFunction(() => window.AquaRender?.getState?.().ready && window.__aquapilot3d?.scenes?.hero, null, { timeout: 30000 });
    await page.waitForFunction(() => (window.__aquapilot3d.scenes.hero?.units?.length || 0) > 0, null, { timeout: 20000 });
  };
  const heroStats = (page) => page.evaluate(() => {
    const S = window.__aquapilot3d.scenes.hero;
    let verts = 0;
    S.scene.traverse((o) => { if (o.geometry?.attributes?.position) verts += o.geometry.attributes.position.count; });
    const st = window.AquaRender.getState();
    const p = window.__aquapilot3d.passes || {};
    return {
      verts,
      mode: st.mode, resolved: st.resolved, values: st.values, effective: st.effective, gpu: st.gpu,
      passes: { ssao: Boolean(p.ssao?.enabled), gtao: Boolean(p.gtao?.enabled), fxaa: Boolean(p.fxaa?.enabled), smaa: Boolean(p.smaa?.enabled), bloom: Boolean(p.bloom?.enabled) },
    };
  });
  try {
    // ---------- Desktop ----------
    const dctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const page = await dctx.newPage();
    attach(page, report.desktop);
    await page.goto(BASE + '/', { waitUntil: 'domcontentloaded', timeout: 60000 });
    await waitReady(page);
    await sleep(700);
    const low = await heroStats(page);
    report.desktop.checks.low = {
      mode: low.mode, resolved: low.resolved, gpuTier: low.gpu.tier, software: low.gpu.software,
      pixelRatio: low.effective.pixelRatio, shadow: low.effective.shadowSize, aniso: low.effective.anisotropy,
      detail: low.effective.detail, verts: low.verts,
    };
    const lowOk = low.mode === 'auto' && (low.gpu.software ? low.resolved === 'low' && low.effective.pixelRatio <= 1.6 && low.effective.shadowSize === 1024 && low.effective.detail === 1 : ['medium', 'high', 'ultra'].includes(low.resolved));

    // Open dialog via FAB, check diagnostics/presets/live stats.
    await page.click('#render-open');
    await page.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(350);
    const dialog = await page.evaluate(() => {
      const d = document.querySelector('#render-dialog');
      const r = d.getBoundingClientRect();
      return {
        open: d.open, presets: document.querySelectorAll('[data-render-mode]').length,
        gpuName: document.querySelector('#render-gpu-name')?.textContent?.trim() || '',
        gpuMeta: document.querySelector('#render-gpu-meta')?.textContent?.trim() || '',
        liveMode: document.querySelector('#render-live-mode')?.textContent?.trim() || '',
        liveRes: document.querySelector('#render-live-res')?.textContent?.trim() || '',
        inViewport: r.left >= -1 && r.right <= window.innerWidth + 1,
        docOverflow: document.documentElement.scrollWidth > window.innerWidth + 1,
        fabBadge: document.querySelector('#render-badge')?.textContent?.trim() || '',
      };
    });
    report.desktop.checks.dialog = dialog;
    if (SCREENSHOT_DIR) {
      fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'render-quality-dialog-low.png') });
    }

    // Advanced custom: change detail to 1.5 -> custom mode + geometry rebuild (more vertices).
    await page.evaluate(() => { document.querySelector('#render-advanced').open = true; });
    await page.evaluate(() => {
      const el = document.querySelector('#render-detail');
      const cur = Number(el.value);
      const next = [...el.options].map((o) => Number(o.value)).find((v) => v !== cur);
      el.value = String(next);
      el.dispatchEvent(new Event('change', { bubbles: true }));
    });
    await page.waitForFunction(() => window.AquaRender.getState().mode === 'custom', null, { timeout: 5000 });
    await page.waitForFunction(() => (window.__aquapilot3d.scenes.hero?.units?.length || 0) > 0, null, { timeout: 20000 });
    await sleep(1200);
    const custom = await heroStats(page);
    report.desktop.checks.custom = { mode: custom.mode, resolved: custom.resolved, detail: custom.values.detail, verts: custom.verts, lowDetail: low.values.detail, lowVerts: low.verts, activePresets: await page.locator('.render-preset.active').count() };
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'render-quality-dialog-custom.png') });

    // Disable adaptive guard before high/ultra on slow software WebGL so the
    // pure high/ultra pixel ratios are measured deterministically.
    const adaptiveChecked = await page.evaluate(() => Boolean(document.querySelector('#render-adaptive')?.checked));
    if (adaptiveChecked) await page.click('#render-adaptive');
    await sleep(350);
    // High preset via UI.
    await page.click('[data-render-mode="high"]');
    await page.waitForFunction(() => window.AquaRender.getState().resolved === 'high', null, { timeout: 5000 });
    await page.waitForFunction(() => (window.__aquapilot3d.scenes.hero?.units?.length || 0) > 0, null, { timeout: 20000 });
    await page.waitForFunction(() => window.AquaRender.getState().effective.pixelRatio >= 1.25, null, { timeout: 15000 }).catch(() => {});
    await sleep(900);
    const high = await heroStats(page);
    report.desktop.checks.high = { mode: high.mode, resolved: high.resolved, effective: high.effective, values: high.values, passes: high.passes, verts: high.verts };
    await page.click('#render-done');
    await sleep(1200);
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'render-quality-high.png') });

    // Ultra preset via API (same path as dialog click) and verify GTAO + SMAA + 4096 shadow + 16x aniso + 1.8x geometry.
    await page.evaluate(() => window.AquaRender.setMode('ultra'));
    await page.waitForFunction(() => window.AquaRender.getState().resolved === 'ultra', null, { timeout: 5000 });
    await page.waitForFunction(() => (window.__aquapilot3d.scenes.hero?.units?.length || 0) > 0, null, { timeout: 20000 });
    await sleep(2200);
    const ultra = await heroStats(page);
    report.desktop.checks.ultra = { mode: ultra.mode, resolved: ultra.resolved, effective: ultra.effective, values: ultra.values, passes: ultra.passes, verts: ultra.verts, fabBadge: await page.evaluate(() => document.querySelector('#render-badge')?.textContent?.trim()) };
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'render-quality-ultra.png') });

    // Visit every tab: active ultra settings must rebuild each lazy scene cleanly.
    const tabs = {};
    for (const [tab, sid] of Object.entries(TAB_SCENE)) {
      await page.evaluate((t) => document.querySelector(`[data-tab="${t}"]`)?.click(), tab);
      await page.waitForFunction((id) => Boolean(window.__aquapilot3d?.scenes?.[id]), sid, { timeout: 15000 }).catch(() => {});
      await sleep(450);
      tabs[tab] = await page.evaluate(({ t, id }) => ({
        scene: Boolean(window.__aquapilot3d?.scenes?.[id]),
        canvas: Boolean(document.querySelector(`[data-tab-panel="${t}"] .t3d-gl`)),
        overflow: document.documentElement.scrollWidth > window.innerWidth + 1,
      }), { t: tab, id: sid });
    }
    report.desktop.checks.tabs = tabs;

    // Persistence: save medium, reload, verify state; reset back to auto via dialog.
    await page.evaluate(() => document.querySelector('[data-tab="run"]')?.click());
    await sleep(500);
    await page.evaluate(() => window.AquaRender.setMode('medium'));
    await sleep(600);
    await page.reload({ waitUntil: 'domcontentloaded', timeout: 60000 });
    await waitReady(page);
    await sleep(700);
    const persisted = await heroStats(page);
    await page.click('#render-open');
    await page.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(250);
    await page.click('#render-reset');
    await sleep(500);
    const reset = await page.evaluate(() => ({ mode: window.AquaRender.getState().mode, resolved: window.AquaRender.getState().resolved, stored: JSON.parse(localStorage.getItem('aquapilot-render-quality-v1') || '{}').mode }));
    await page.click('#render-done');
    report.desktop.checks.persist = { mode: persisted.mode, resolved: persisted.resolved, reset };
    await dctx.close();

    // ---------- Mobile 390x844 dialog fit ----------
    const mctx = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
    const mp = await mctx.newPage();
    attach(mp, report.mobile);
    await mp.goto(BASE + '/', { waitUntil: 'domcontentloaded', timeout: 60000 });
    await waitReady(mp);
    await sleep(600);
    await mp.tap('#render-open');
    await mp.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(350);
    report.mobile.checks.dialog = await mp.evaluate(() => {
      const d = document.querySelector('#render-dialog');
      const r = d.getBoundingClientRect();
      return { open: d.open, width: Math.round(r.width), left: Math.round(r.left), right: Math.round(r.right), vw: window.innerWidth, inViewport: r.left >= -1 && r.right <= window.innerWidth + 1, docOverflow: document.documentElement.scrollWidth > window.innerWidth + 1, scrollable: d.scrollHeight > d.clientHeight };
    });
    if (SCREENSHOT_DIR) await mp.screenshot({ path: path.join(SCREENSHOT_DIR, 'render-quality-mobile-dialog.png') });
    await mp.click('#render-done');
    await mctx.close();

    const dc = report.desktop.checks;
    const mc = report.mobile.checks;
    const checks = {
      lowOk,
      dialogOk: dialog.open && dialog.presets === 5 && dialog.gpuName.length > 3 && dialog.inViewport && !dialog.docOverflow && dialog.liveMode.length > 0,
      customOk: custom.mode === 'custom' && custom.values.detail !== low.values.detail && custom.verts !== low.verts,
      highOk: high.resolved === 'high' && high.values.ao === 'ssao' && high.values.aa === 'fxaa' && high.effective.shadowSize === 2048 && high.effective.pixelRatio >= 1.25 && high.passes.ssao && high.passes.fxaa && !high.passes.gtao && !high.passes.smaa,
      ultraOk: ultra.resolved === 'ultra' && ultra.values.ao === 'gtao' && ultra.values.aa === 'smaa' && ultra.effective.shadowSize === 4096 && ultra.effective.anisotropy === 16 && ultra.effective.detail === 1.8 && ultra.effective.pixelRatio > high.effective.pixelRatio && ultra.passes.gtao && ultra.passes.smaa && ultra.verts > high.verts,
      tabsOk: Object.values(tabs).every((t) => t.scene && t.canvas && !t.overflow),
      persistOk: persisted.mode === 'medium' && persisted.resolved === 'medium' && reset.mode === 'auto' && reset.stored === 'auto',
      mobileOk: mc.dialog.open && mc.dialog.inViewport && !mc.dialog.docOverflow,
    };
    report.checks = checks;
    report.passed = Object.values(checks).every(Boolean) && report.desktop.errors.length === 0 && report.desktop.badHttp.length === 0 && report.mobile.errors.length === 0 && report.mobile.badHttp.length === 0;
  } finally {
    await browser.close();
  }
  if (REPORT) {
    fs.mkdirSync(path.dirname(REPORT), { recursive: true });
    fs.writeFileSync(REPORT, JSON.stringify(report, null, 2) + '\n');
  }
  console.log(JSON.stringify({ passed: report.passed, checks: report.checks, desktopErrors: report.desktop.errors, badHttp: report.desktop.badHttp, desktop: report.desktop.checks, mobile: report.mobile.checks }, null, 2));
})();
