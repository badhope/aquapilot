#!/usr/bin/env node
/*
 * v0.2.35 real physics engine (cannon-es) + advanced cinematic FX acceptance.
 *
 * Verifies on the real console:
 *   - cannon-es 0.20.0 loaded offline; tracer rigid bodies in every plant pool
 *   - buoyancy settles bodies exactly at each water surface; collisions counted
 *   - dialog physics panel, drop/impulse/reset buttons, double-click pool drop
 *   - impulse produces splashes/ripples and camera kick; body count scales with tier
 *   - high/ultra enable cinematic post pass + volumetric beams + Fresnel water
 *   - manual cinematic override off/on works; ultra bodies = 24; topology tab has physics
 *   - reset auto restores low (12 bodies, cinematic off); mobile 390x844 fits.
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
    page.on('pageerror', (err) => bucket.errors.push(String(err).slice(0, 280)));
    page.on('response', (res) => { if (res.status() >= 400) bucket.badHttp.push(`${res.status()} ${new URL(res.url()).pathname}`); });
  };
  const waitReady = async (page, minBodies = 1) => {
    await page.waitForFunction(() => window.AquaRender?.getState?.().ready && window.__aquapilot3d?.scenes?.hero?.physics, null, { timeout: 30000 });
    await page.waitForFunction((n) => (window.AquaPhysics?.getState?.('hero')?.bodies || 0) >= n, minBodies, { timeout: 20000 });
  };
  const snap = async (page, sceneId = 'hero') => page.evaluate((id) => {
    const p = window.AquaPhysics.getState(id);
    const S = window.__aquapilot3d.scenes[id];
    const ph = S && S.physics;
    const heights = ph ? ph.buoys.map(({ body, pool }) => ({ key: pool.key, dy: body.position.y - (pool.waterY + 0.02), x: body.position.x, z: body.position.z })) : [];
    const maxDy = heights.length ? Math.max(...heights.map((h) => Math.abs(h.dy))) : null;
    const st = window.AquaRender.getState();
    const passes = window.__aquapilot3d.passes || {};
    return {
      physics: p,
      maxDy,
      waterMats: [...window.__aquapilot3d.fx.waterMats].filter((m) => m.uniforms?.uFx).length,
      waterFxOn: [...window.__aquapilot3d.fx.waterMats].filter((m) => m.uniforms?.uFx?.value > 0.5).length,
      beams: window.__aquapilot3d.fx.beams.size,
      beamsOn: [...window.__aquapilot3d.fx.beams].filter((m) => m.uniforms?.uFx?.value > 0.5).length,
      passes: { cinematic: Boolean(passes.cinematic?.enabled), ssao: Boolean(passes.ssao?.enabled), gtao: Boolean(passes.gtao?.enabled), fxaa: Boolean(passes.fxaa?.enabled), smaa: Boolean(passes.smaa?.enabled) },
      render: { mode: st.mode, resolved: st.resolved, effective: st.effective, fx: st.fx, values: st.values },
      camKick: S ? (S.camKick || 0) : 0,
    };
  }, sceneId);

  try {
    // ================= Desktop =================
    const dctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
    const page = await dctx.newPage();
    attach(page, report.desktop);
    await page.goto(BASE + '/', { waitUntil: 'domcontentloaded', timeout: 60000 });
    await waitReady(page, 12);
    await sleep(500);

    // Let the 12 seeded tracers fall, splash and settle deterministically.
    const settled = await page.evaluate(() => window.AquaPhysics.simulate(2.5, 'hero'));
    report.desktop.checks.settled = { steps: settled.steps, collisions: settled.collisions, splashes: settled.splashes };
    const low = await snap(page);
    report.desktop.checks.low = {
      loaded: low.physics.loaded, engine: low.physics.engine, version: low.physics.version, scene: low.physics.scene,
      bodies: low.physics.bodies, target: low.physics.targetBodies, pools: low.physics.pools, maxDy: low.maxDy,
      collisions: low.physics.collisions, gravity: low.physics.gravity,
      fx: { cinematic: low.render.fx.cinematic, auto: low.render.fx.auto, waterFxOn: low.waterFxOn, beams: low.beams, beamsOn: low.beamsOn },
      passes: low.passes, resolved: low.render.resolved,
    };
    await sleep(900);
    if (SCREENSHOT_DIR) {
      fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'physics-low.png') });
    }

    // Open dialog; check physics/fx panel.
    await page.click('#render-open');
    await page.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(400);
    const dialog = await page.evaluate(() => {
      const d = document.querySelector('#render-dialog');
      const r = d.getBoundingClientRect();
      const panel = document.querySelector('#render-fx');
      const pr = panel ? panel.getBoundingClientRect() : null;
      return {
        open: d.open, inViewport: r.left >= -1 && r.right <= window.innerWidth + 1, docOverflow: document.documentElement.scrollWidth > window.innerWidth + 1,
        engine: document.querySelector('#physics-engine')?.textContent?.trim() || '',
        stats: document.querySelector('#physics-stats')?.textContent?.trim() || '',
        summary: document.querySelector('#render-fx-summary')?.textContent?.trim() || '',
        chip: document.querySelector('#render-fx-chip')?.textContent?.trim() || '',
        buttons: ['physics-drop', 'physics-impulse', 'physics-reset'].every((id) => { const b = document.getElementById(id); return Boolean(b) && !b.disabled; }),
        checkbox: Boolean(document.getElementById('render-fx-cinematic')),
        panelVisible: Boolean(pr && pr.width > 100 && pr.height > 30),
      };
    });
    report.desktop.checks.dialog = dialog;
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'physics-dialog.png') });

    // Dialog buttons: drop +3 -> 15 bodies; impulse -> splashes/ripples/camKick.
    await page.click('#physics-drop');
    await sleep(250);
    const afterDrop = await snap(page);
    await page.click('#physics-impulse');
    await sleep(180);
    const afterImpulse = await snap(page);
    report.desktop.checks.buttons = {
      bodiesAfterDrop: afterDrop.physics.bodies, dropsAfterDrop: afterDrop.physics.drops,
      impulses: afterImpulse.physics.impulses, splashes: afterImpulse.physics.splashes, ripples: afterImpulse.physics.ripples,
      camKick: afterImpulse.camKick,
    };
    await page.click('#render-done');
    await sleep(140);
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'physics-impulse.png') });

    // Double-click a reactor pool in the 3D scene -> one more buoy.
    await sleep(600);
    const beforeDbl = await snap(page);
    const pt = await page.evaluate(() => {
      const S = window.__aquapilot3d.scenes.hero;
      const pool = S.physics.pools[0];
      const v = new window.THREE.Vector3(pool.cx, pool.waterY, pool.cz).project(S.camera);
      const r = S.slot.getBoundingClientRect();
      return { x: r.left + (v.x * 0.5 + 0.5) * r.width, y: r.top + (-v.y * 0.5 + 0.5) * r.height };
    });
    await page.mouse.dblclick(pt.x, pt.y);
    await sleep(500);
    const afterDbl = await snap(page);
    report.desktop.checks.dblclick = { before: beforeDbl.physics.bodies, after: afterDbl.physics.bodies, drops: afterDbl.physics.drops, point: { x: Math.round(pt.x), y: Math.round(pt.y) } };

    // High preset: cinematic pass + water fx + beams + SSAO/FXAA + 18 bodies.
    await page.evaluate(() => window.AquaRender.setMode('high'));
    await page.waitForFunction(() => window.AquaRender.getState().resolved === 'high' && (window.AquaPhysics?.getState?.('hero')?.bodies || 0) === 18, null, { timeout: 30000 });
    await page.evaluate(() => window.AquaPhysics.simulate(0.8, 'hero'));
    await sleep(1200);
    const high = await snap(page);
    report.desktop.checks.high = {
      resolved: high.render.resolved, bodies: high.physics.bodies, target: high.physics.targetBodies,
      fx: high.render.fx, passes: high.passes, waterMats: high.waterMats, waterFxOn: high.waterFxOn, beams: high.beams, beamsOn: high.beamsOn,
    };
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'fx-high.png') });

    // Manual cinematic override off -> on through the dialog checkbox.
    await page.click('#render-open');
    await page.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(300);
    await page.click('#render-fx-cinematic');
    await sleep(500);
    const fxOff = await snap(page);
    await page.click('#render-fx-cinematic');
    await sleep(500);
    const fxOn = await snap(page);
    report.desktop.checks.toggle = {
      off: { cinematic: fxOff.render.fx.cinematic, override: fxOff.render.fx.override, pass: fxOff.passes.cinematic, waterFxOn: fxOff.waterFxOn, beamsOn: fxOff.beamsOn },
      on: { cinematic: fxOn.render.fx.cinematic, override: fxOn.render.fx.override, pass: fxOn.passes.cinematic, waterFxOn: fxOn.waterFxOn, beamsOn: fxOn.beamsOn },
    };
    await page.click('#render-done');
    await sleep(350);

    // Ultra preset: 24 bodies, GTAO + SMAA + cinematic + Fresnel water.
    await page.evaluate(() => window.AquaRender.setMode('ultra'));
    await page.waitForFunction(() => window.AquaRender.getState().resolved === 'ultra' && (window.AquaPhysics?.getState?.('hero')?.bodies || 0) === 24, null, { timeout: 35000 });
    await page.evaluate(() => { window.AquaPhysics.impulse(1.0, 'hero'); window.AquaPhysics.simulate(0.5, 'hero'); });
    await sleep(1700);
    const ultra = await snap(page);
    report.desktop.checks.ultra = {
      resolved: ultra.render.resolved, bodies: ultra.physics.bodies, target: ultra.physics.targetBodies,
      effective: { pixelRatio: ultra.render.effective.pixelRatio, shadowSize: ultra.render.effective.shadowSize, detail: ultra.render.effective.detail },
      fx: ultra.render.fx, passes: ultra.passes, waterMats: ultra.waterMats, waterFxOn: ultra.waterFxOn, beams: ultra.beams, beamsOn: ultra.beamsOn,
    };
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'fx-ultra.png') });

    // Topology tab must also get its own physics world and pools.
    await page.evaluate(() => document.querySelector('[data-tab="topology"]')?.click());
    await page.waitForFunction(() => (window.__aquapilot3d?.scenes?.topo?.physics?.buoys?.length || 0) >= 18, null, { timeout: 25000 }).catch(() => {});
    await sleep(700);
    const topo = await snap(page, 'topo');
    report.desktop.checks.topology = { scene: topo.physics.scene, bodies: topo.physics.bodies, pools: topo.physics.pools, enabled: topo.physics.enabled };
    if (SCREENSHOT_DIR) await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'physics-topology.png') });

    // Back to run, reset auto -> low, 12 bodies, cinematic off.
    await page.evaluate(() => document.querySelector('[data-tab="run"]')?.click());
    await page.waitForFunction(() => (window.__aquapilot3d?.scenes?.hero?.physics?.buoys?.length || 0) > 0, null, { timeout: 15000 });
    await page.evaluate(() => window.AquaRender.reset());
    await page.waitForFunction(() => window.AquaRender.getState().resolved === (window.AquaRender.getState().gpu.software ? 'low' : window.AquaRender.getState().gpu.autoName) && (window.AquaPhysics?.getState?.('hero')?.bodies || 0) === 12, null, { timeout: 30000 });
    await sleep(700);
    const reset = await snap(page);
    report.desktop.checks.reset = {
      resolved: reset.render.resolved, mode: reset.render.mode, bodies: reset.physics.bodies, cinematic: reset.render.fx.cinematic,
      override: reset.render.fx.override, pass: reset.passes.cinematic, waterFxOn: reset.waterFxOn,
    };
    await dctx.close();

    // ================= Mobile 390x844 =================
    const mctx = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
    const mp = await mctx.newPage();
    attach(mp, report.mobile);
    await mp.goto(BASE + '/', { waitUntil: 'domcontentloaded', timeout: 60000 });
    await waitReady(mp, 12);
    await sleep(600);
    await mp.evaluate(() => window.AquaPhysics.simulate(2.0, 'hero'));
    await mp.tap('#render-open');
    await mp.waitForFunction(() => document.querySelector('#render-dialog')?.open === true, null, { timeout: 5000 });
    await sleep(400);
    const mobileDialog = await mp.evaluate(() => {
      const d = document.querySelector('#render-dialog');
      const r = d.getBoundingClientRect();
      const panel = document.querySelector('#render-fx');
      const pr = panel ? panel.getBoundingClientRect() : null;
      return {
        open: d.open, width: Math.round(r.width), left: Math.round(r.left), right: Math.round(r.right), vw: window.innerWidth,
        inViewport: r.left >= -1 && r.right <= window.innerWidth + 1, docOverflow: document.documentElement.scrollWidth > window.innerWidth + 1,
        scrollable: d.scrollHeight > d.clientHeight, panelVisible: Boolean(pr && pr.width > 100 && pr.height > 30),
        engine: document.querySelector('#physics-engine')?.textContent?.trim() || '',
      };
    });
    await mp.evaluate(() => { document.querySelector('#render-fx')?.scrollIntoView({ block: 'center' }); });
    await sleep(260);
    if (SCREENSHOT_DIR) await mp.screenshot({ path: path.join(SCREENSHOT_DIR, 'physics-mobile-dialog.png') });
    await mp.tap('#physics-impulse');
    await sleep(350);
    const mobileAfter = await mp.evaluate(() => window.AquaPhysics.getState('hero'));
    report.mobile.checks.dialog = mobileDialog;
    report.mobile.checks.impulse = { impulses: mobileAfter.impulses, splashes: mobileAfter.splashes, ripples: mobileAfter.ripples };
    await mp.tap('#render-done');
    await mctx.close();

    const dc = report.desktop.checks;
    const mc = report.mobile.checks;
    const checks = {
      loadedOk: dc.low.loaded && dc.low.engine === 'cannon-es' && dc.low.version === '0.20.0' && dc.low.scene === 'hero' && dc.low.pools === 6,
      lowOk: dc.low.bodies === 12 && dc.low.target === 12 && dc.low.maxDy !== null && dc.low.maxDy < 0.25 && dc.low.collisions >= 0 && dc.low.fx.cinematic === false && dc.low.fx.waterFxOn === 0 && dc.low.passes.cinematic === false,
      dialogOk: dc.dialog.open && dc.dialog.inViewport && !dc.dialog.docOverflow && dc.dialog.engine.includes('cannon-es 0.20.0') && dc.dialog.stats.includes('刚体 12/12') && dc.dialog.stats.includes('池 6') && dc.dialog.buttons && dc.dialog.checkbox && dc.dialog.panelVisible,
      buttonsOk: dc.buttons.bodiesAfterDrop === 15 && dc.buttons.impulses === 1 && dc.buttons.splashes >= 12 && dc.buttons.ripples >= 1 && dc.buttons.camKick > 0.1,
      dblclickOk: dc.dblclick.after === dc.dblclick.before + 1 && dc.dblclick.drops >= dc.dblclick.before,
      highOk: dc.high.resolved === 'high' && dc.high.bodies === 18 && dc.high.target === 18 && dc.high.fx.cinematic === true && dc.high.waterFxOn > 0 && dc.high.beamsOn > 0 && dc.high.passes.cinematic && dc.high.passes.ssao && dc.high.passes.fxaa,
      toggleOk: dc.toggle.off.cinematic === false && dc.toggle.off.override === false && dc.toggle.off.pass === false && dc.toggle.off.waterFxOn === 0 && dc.toggle.off.beamsOn === 0 && dc.toggle.on.cinematic === true && dc.toggle.on.pass === true && dc.toggle.on.waterFxOn > 0 && dc.toggle.on.beamsOn > 0,
      ultraOk: dc.ultra.resolved === 'ultra' && dc.ultra.bodies === 24 && dc.ultra.target === 24 && dc.ultra.effective.shadowSize === 4096 && dc.ultra.effective.detail === 1.8 && dc.ultra.fx.cinematic === true && dc.ultra.passes.cinematic && dc.ultra.passes.gtao && dc.ultra.passes.smaa && dc.ultra.waterFxOn > 0,
      topologyOk: dc.topology.scene === 'topo' && dc.topology.enabled && dc.topology.bodies >= 18 && dc.topology.pools >= 5,
      resetOk: dc.reset.mode === 'auto' && dc.reset.bodies === 12 && dc.reset.cinematic === false && dc.reset.override === null && dc.reset.pass === false && dc.reset.waterFxOn === 0,
      mobileOk: mc.dialog.open && mc.dialog.inViewport && !mc.dialog.docOverflow && mc.dialog.width <= 380 && mc.dialog.panelVisible && mc.impulse.impulses >= 1 && mc.impulse.splashes >= 1,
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
  console.log(JSON.stringify({ passed: report.passed, checks: report.checks, desktopErrors: report.desktop.errors, badHttp: report.desktop.badHttp, mobileErrors: report.mobile.errors, desktop: report.desktop.checks, mobile: report.mobile.checks }, null, 2));
})();
