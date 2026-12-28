#!/usr/bin/env node
/*
 * Account registration/login/logout + guest read-only browser acceptance.
 * Usage (accounts mode service): BASE=http://127.0.0.1:5173  *   PLAYWRIGHT_CORE=... CHROMIUM_PATH=... REPORT=... SCREENSHOT_DIR=...  *   node scripts/ui_accounts_audit_v2.js
 */
const { chromium } = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const fs = require('fs'); const path = require('path');
(async()=>{
 const base=(process.env.BASE||'http://127.0.0.1:5173').replace(/\/$/,'');
 const REPORT=process.env.REPORT||''; const SHOTS=process.env.SCREENSHOT_DIR||'';
 const saveShot=async(name)=>{if(SHOTS){fs.mkdirSync(SHOTS,{recursive:true}); await p.screenshot({path:path.join(SHOTS,name)});}};
 const ts=Date.now().toString().slice(-8);
 const username='e2e_'+ts, email='e2e_'+ts+'@example.com', password='Testpass123!';
 const b=await chromium.launch({executablePath:process.env.CHROMIUM_PATH||'/usr/local/bin/chromium',headless:true,args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist','--disable-dev-shm-usage']});
 const ctx=await b.newContext({viewport:{width:1440,height:900}}); const p=await ctx.newPage();
 const errs=[]; const bad=[]; p.on('console',m=>{if(m.type()==='error')errs.push(m.text().slice(0,160))}); p.on('pageerror',e=>errs.push('pageerror:'+String(e).slice(0,160))); p.on('response',r=>{if(r.status()>=400) bad.push(`${r.status()} ${r.request().method()} ${r.url().replace(base,'')}`)});
 const out={username,passed:true}; const ok=(k,v,extra='')=>{out[k]=v?('ok'+(extra?' · '+extra:'')):('FAIL'+(extra?' · '+extra:'')); if(!v){out.passed=false; console.log('FAIL',k,extra);}};
 const waitReady=async()=>{ await p.waitForFunction(()=>document.querySelectorAll('#preset-grid [data-preset]').length>0, null, {timeout:30000}); await p.waitForTimeout(500); };
 await p.goto(base+'/',{waitUntil:'domcontentloaded',timeout:40000}); await waitReady();
 out.guestBanner=await p.$eval('#auth-banner-text',el=>el.textContent.trim()).catch(()=>'');
 out.guestRole=await p.evaluate(async()=>{const r=await fetch('/api/auth-required'); return r.json();});
 out.accountBtnGuest=await p.$eval('#account-btn',el=>({text:el.textContent.trim(),visible:!!el.offsetParent}));
 out.setTokenHidden=await p.$eval('#set-token',el=>!el.offsetParent);
 out.guestLaunchDisabled=await p.$eval('#launch',el=>el.disabled);
 out.guestLaunchState=await p.$eval('#launch-state',el=>el.textContent.trim());
 out.guestPresets=await p.$$eval('#preset-grid [data-preset]',els=>els.length);
 ok('guestReadOnlyUi', out.guestRole.role==='guest' && out.accountBtnGuest.visible && out.accountBtnGuest.text.includes('登录 / 注册') && out.setTokenHidden && out.guestLaunchDisabled && out.guestPresets===9);
 await saveShot('ui-accounts-desktop-guest.png');
 // open dialog from banner button
 await p.click('#auth-banner-btn'); await p.waitForTimeout(300);
 ok('bannerOpensAccountDialog', await p.evaluate(()=>document.querySelector('#account-dialog')?.open===true));
 // register tab
 await p.click('#account-tab-register'); await p.waitForTimeout(150); await saveShot('ui-accounts-desktop-register.png');
 ok('registerHintNoVerify', (await p.$eval('#account-register-form',el=>el.textContent)).includes('邮箱暂不发送验证码'));
 await p.fill('#register-username',username); await p.fill('#register-email',email); await p.fill('#register-password','short');
 await p.click('#register-submit'); await p.waitForTimeout(200);
 ok('registerClientValidation', (await p.$eval('#account-error',el=>el.textContent)).includes('8–128'), await p.$eval('#account-error',el=>el.textContent));
 await p.fill('#register-password',password);
 await Promise.all([p.waitForNavigation({timeout:30000}), p.click('#register-submit')]);
 await waitReady(); await p.waitForTimeout(400);
 out.accountBtnLogged=await p.$eval('#account-btn',el=>({text:el.textContent.trim(),visible:!!el.offsetParent}));
 out.bannerHiddenAfterLogin=await p.$eval('#auth-banner',el=>!el.offsetParent);
 out.launchEnabled=await p.$eval('#launch',el=>!el.disabled);
 ok('registerAutoLogin', out.accountBtnLogged.visible && out.accountBtnLogged.text.includes('账号 · '+username) && out.bannerHiddenAfterLogin && out.launchEnabled, out.accountBtnLogged.text);
 out.sessionStored=await p.evaluate(()=>{const t=localStorage.getItem('aquapilot-session-token')||''; return t.startsWith('aqs_') && t.length>40;});
 ok('sessionPersisted', out.sessionStored);
 // reload keeps login
 await p.reload({waitUntil:'domcontentloaded'}); await waitReady(); await p.waitForTimeout(400);
 ok('reloadKeepsLogin', (await p.$eval('#account-btn',el=>el.textContent.trim())).includes(username) && await p.$eval('#auth-banner',el=>!el.offsetParent));
 // run experiment as account
 await p.fill('#exp-name','账号注册验收'); await p.fill('#duration','10'); await p.fill('#sample-every','5'); await p.click('#launch');
 await p.waitForFunction(()=>document.querySelector('#ai-explain') && !document.querySelector('#ai-explain').disabled, null, {timeout:60000}); await p.waitForTimeout(300);
 out.runStatuses=await p.$$eval('.status-pill',els=>[...new Set(els.map(e=>e.textContent.trim()))].slice(0,2));
 ok('accountCanRunExperiment', out.runStatuses.some(x=>x.includes('已完成')), JSON.stringify(out.runStatuses));
 if(out.runStatuses.some(x=>x.includes('已完成'))) await saveShot('ui-accounts-desktop-results.png');
 // open account dialog -> signed in, logout
 await p.click('#account-btn'); await p.waitForTimeout(250);
 out.signedInBox=await p.evaluate(()=>({visible:!!document.querySelector('#account-signed-in')?.offsetParent, name:document.querySelector('#account-username')?.textContent, email:document.querySelector('#account-email')?.textContent, formsHidden:!document.querySelector('#account-forms')?.offsetParent}));
 ok('signedInDialog', out.signedInBox.visible && out.signedInBox.name===username && out.signedInBox.email===email && out.signedInBox.formsHidden, JSON.stringify(out.signedInBox));
 await Promise.all([p.waitForNavigation({timeout:30000}), p.click('#account-logout')]);
 await waitReady(); await p.waitForTimeout(500);
 out.afterLogout={banner:await p.$eval('#auth-banner-text',el=>el.textContent.trim()), btn:await p.$eval('#account-btn',el=>el.textContent.trim()), launchDisabled:await p.$eval('#launch',el=>el.disabled), tokenGone:await p.evaluate(()=>!localStorage.getItem('aquapilot-session-token'))};
 ok('logoutReturnsGuest', out.afterLogout.banner.includes('游客只读模式') && out.afterLogout.btn.includes('登录 / 注册') && out.afterLogout.launchDisabled && out.afterLogout.tokenGone, JSON.stringify(out.afterLogout));
 // login via email with wrong then right password
 await p.click('#account-btn'); await p.waitForTimeout(250);
 await p.fill('#login-identifier',email); await p.fill('#login-password','wrong-password'); await p.click('#login-submit'); await p.waitForTimeout(500);
 ok('loginWrongPasswordInline', (await p.$eval('#account-error',el=>el.textContent)).includes('密码不正确'), await p.$eval('#account-error',el=>el.textContent));
 await p.fill('#login-password',password);
 await Promise.all([p.waitForNavigation({timeout:30000}), p.click('#login-submit')]);
 await waitReady(); await p.waitForTimeout(400);
 ok('loginByEmailWorks', (await p.$eval('#account-btn',el=>el.textContent.trim())).includes(username) && await p.$eval('#launch',el=>!el.disabled));
 // mobile dialog fit (logged in dialog + logout then guest dialog)
 await p.setViewportSize({width:390,height:844}); await p.waitForTimeout(300);
 await p.click('#account-btn'); await p.waitForTimeout(250);
 out.mobile=await p.evaluate(()=>{const d=document.querySelector('#account-dialog'),r=d.getBoundingClientRect(); return {vw:innerWidth, sw:document.documentElement.scrollWidth, left:Math.round(r.left), right:Math.round(r.right), width:Math.round(r.width)};});
 ok('mobileDialogFits', out.mobile.sw===out.mobile.vw && out.mobile.left>=0 && out.mobile.right<=out.mobile.vw, JSON.stringify(out.mobile));
 await saveShot('ui-accounts-mobile-dialog.png');
 const expected401=errs.filter(x=>x.includes('401 (Unauthorized)')); const realErrs=errs.filter(x=>!x.includes('401 (Unauthorized)'));
 out.expectedWrongLogin401Count=expected401.length;
 out.consoleErrors=realErrs; out.badResponses=bad.filter(x=>!x.includes('/api/auth-required') && x!=='401 POST /api/v1/auth/login');
 ok('noConsoleErrors', realErrs.length===0 && expected401.length===1, JSON.stringify(realErrs));
 ok('noBadHttp', out.badResponses.length===0, JSON.stringify(out.badResponses));
 if(REPORT){fs.mkdirSync(path.dirname(REPORT),{recursive:true}); fs.writeFileSync(REPORT,JSON.stringify(out,null,2)+'\n');}
 console.log(JSON.stringify(out,null,1)); await b.close(); process.exit(out.passed?0:1);
})().catch(e=>{console.error('ERR',e); process.exit(1);});
