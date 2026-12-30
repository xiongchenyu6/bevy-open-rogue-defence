#!/usr/bin/env node
// Real production startup UI and SW, with only the heavyweight Bevy engine stubbed.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const os = require('node:os');
const http = require('node:http');
const {spawnSync} = require('node:child_process');
const {gzipSync} = require('node:zlib');
const {chromium} = require('playwright');
const {until} = require('./test_pwa_cache.cjs');
const ROOT = path.resolve(__dirname, '..');
const OUTPUT = path.resolve(process.env.PWA_TEST_OUTPUT || 'target/pwa-update-ui-tests');
const results = [];
const pass = text => { results.push(text); console.log(`PASS ${text}`); };

async function main() {
  await fs.mkdir(OUTPUT, {recursive: true});
  const temporary = await fs.mkdtemp(path.join(os.tmpdir(), 'rogue-pwa-ui-'));
  const fixtures = {};
  for (const revision of ['v1', 'v2', 'v3']) {
    const directory = path.join(temporary, revision);
    await fs.cp(path.join(ROOT, 'web'), directory, {recursive: true});
    await fs.mkdir(path.join(directory, 'assets/fonts'), {recursive: true});
    await fs.mkdir(path.join(directory, 'assets/ui/places'), {recursive: true});
    for (const file of ['assets/fonts/text.ttf', 'assets/fonts/title.ttf', 'assets/ui/places/dawn_pass.mips.webp']) await fs.copyFile(path.join(ROOT, file), path.join(directory, file));
    await fs.writeFile(path.join(directory, 'changed.txt'), revision);
    await fs.mkdir(path.join(directory, 'assets/models'), {recursive: true});
    await fs.writeFile(path.join(directory, 'assets/models/test.glb'), 'shared-combat-fixture');
    for (const gate of ['dawn_pass', 'tidal_causeway', 'ember_foundry', 'frozen_bridge', 'green_cloister', 'rift_citadel']) {
      await fs.mkdir(path.join(directory, 'assets/places', gate), {recursive: true});
      await fs.writeFile(path.join(directory, 'assets/places', gate, 'plate.webp'), gate);
    }
    await fs.writeFile(path.join(directory, 'assets/fonts/OFL.txt'), 'optional-notice');
    await fs.writeFile(path.join(directory, 'rogue_commander.js'), `export default async function init(options) { if (!options?.module_or_path) throw Error('Missing prepared WASM'); window.fixtureEngineVersion = '${revision}'; }`);
    const wasm = Buffer.from([0,97,115,109,1,0,0,0]);
    await fs.writeFile(path.join(directory, 'rogue_commander_bg.wasm'), wasm);
    await fs.writeFile(path.join(directory, 'rogue_commander_bg.wasm.gz'), gzipSync(wasm));
    const generated = spawnSync('python3', ['tools/generate_web_manifest.py', directory, '--revision', revision, '--template', 'web/sw.js'], {cwd: ROOT, encoding: 'utf8'});
    assert.equal(generated.status, 0, generated.stderr);
    fixtures[revision] = {directory, manifest: JSON.parse(await fs.readFile(path.join(directory, 'asset-manifest.json'), 'utf8'))};
  }
  let current = 'v1', failResource = false, legacyMode = false;
  let holdCombat = false, combatHeld = false, releaseCombat;
  let combatGate;
  let releaseDownload;
  const downloadGate = new Promise(resolve => { releaseDownload = resolve; });
  const requests = [];
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, 'http://fixture');
    const transport = url.pathname === '/game/' ? 'index.html' : decodeURIComponent(url.pathname.slice('/game/'.length));
    const immutable = Object.values(fixtures).flatMap(f => f.manifest.files.map(file => ({file, directory: f.directory}))).find(item => item.file.url === transport);
    const relative = immutable?.file.path || transport;
    requests.push({revision: current, path: relative});
    response.setHeader('Cache-Control', 'no-store');
    response.setHeader('Service-Worker-Allowed', '/game/');
    if (!url.pathname.startsWith('/game/') || relative.includes('..')) { response.writeHead(404).end(); return; }
    if (failResource && relative === 'changed.txt') { response.writeHead(503).end(); return; }
    if (legacyMode && relative === 'sw.js') {
      response.setHeader('Content-Type', 'text/javascript');
      response.end("self.addEventListener('install',()=>self.skipWaiting()); self.addEventListener('activate',event=>event.waitUntil(self.clients.claim())); self.addEventListener('fetch',event=>{if(event.request.mode==='navigate')event.respondWith(fetch(event.request));});"); return;
    }
    if (legacyMode && relative === 'index.html') {
      response.setHeader('Content-Type', 'text/html');
      response.end('<!doctype html><h1>Legacy network-only game</h1>'); return;
    }
    if (relative === 'changed.txt' && current === 'v1') await downloadGate;
    if (relative === 'assets/models/test.glb' && holdCombat) { combatHeld = true; await combatGate; }
    try {
      const body = await fs.readFile(path.join(immutable?.directory || fixtures[current].directory, relative));
      const type = relative.endsWith('.js') ? 'text/javascript' : relative.endsWith('.html') ? 'text/html' : relative.endsWith('.css') ? 'text/css' : relative.endsWith('.png') ? 'image/png' : relative.endsWith('.ttf') ? 'font/ttf' : relative.endsWith('.webmanifest') ? 'application/manifest+json' : 'application/octet-stream';
      response.setHeader('Content-Type', type);
      response.writeHead(200).end(body);
    } catch { response.writeHead(404).end(); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const base = `http://127.0.0.1:${server.address().port}/game/?lang=en`;
  const launch = (profile = 'profile') => chromium.launchPersistentContext(path.join(temporary, profile), {
    headless: true, executablePath: process.env.CHROMIUM_EXECUTABLE_PATH || undefined,
    viewport: {width: 1280, height: 720}, serviceWorkers: 'allow',
  });
  let context;
  const errors = [];
  const observe = page => page.on('pageerror', error => errors.push(String(error)));
  try {
    context = await launch();
    let page = await context.newPage(); observe(page);
    await page.goto(base);
    await page.locator('#cache-status').filter({hasText: 'Each gate is downloaded'}).waitFor();
    await page.locator('[data-language="zh-CN"]').click();
    assert.equal(await page.locator('#start').innerText(), '开始游戏');
    await page.locator('[data-language="en"]').click();
    await page.locator('#start').click();
    await page.locator('[data-language="zh-CN"]').click();
    assert.equal(await page.locator('[data-language="zh-CN"]').getAttribute('aria-pressed'), 'true');
    assert.match(await page.locator('#status').innerText(), /[\u4e00-\u9fff]/);
    assert.notEqual(await page.locator('#start').innerText(), '开始游戏');
    await page.screenshot({path: path.join(OUTPUT, 'language-during-loading.png')});
    await page.locator('[data-language="en"]').click();
    assert.equal(await page.evaluate(() => localStorage.getItem('rogue-commander-language')), 'en');
    await page.setViewportSize({width: 844, height: 390});
    await page.locator('[data-language="zh-CN"]').click();
    assert.match(await page.locator('#status').innerText(), /正在/);
    assert.equal(await page.locator('#cache-card').isHidden(), true, 'one bar and one line tell of the download');
    await page.screenshot({path: path.join(OUTPUT, 'language-during-loading-mobile.png')});
    await page.locator('[data-language="en"]').click();
    await page.setViewportSize({width: 1280, height: 720});
    releaseDownload();
    pass('language switches before Start and during resource preparation without resetting loading state');
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    assert.equal(requests.filter(r => r.path === 'rogue_commander_bg.wasm.gz').length, 1);
    assert.equal(requests.filter(r => r.path === 'rogue_commander_bg.wasm').length, 0);
    pass('actual Start button prepares resources before engine initialization');

    assert.equal(await page.evaluate(() => new URL(location).searchParams.has('seed')), false, 'a reload is a new deal');

    requests.length = 0;
    await page.goto(base + '&seed=0x7');
    await page.locator('#cache-status').filter({hasText: 'Game files saved'}).waitFor();
    assert.equal(await page.evaluate(() => new URL(location).searchParams.get('seed')), '0x7');
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => location.search), '?lang=en', 'the seed of a shared address deals one expedition');
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    assert.equal(requests.filter(r => r.path !== 'sw.js').length, 0, JSON.stringify(requests));
    pass('actual second Start initializes from saved resources with zero asset downloads');

    requests.length = 0;
    await page.evaluate(() => window.roguePrepareChapter(0));
    await page.locator('#downloads-confirm').waitFor({state: 'visible'});
    await page.waitForFunction(() => !document.querySelector('#downloads-confirm').disabled);
    assert.equal(await page.evaluate(() => window.rogueChapterDownload.status), 'downloading');
    assert.equal(requests.filter(r => r.path.startsWith('assets/models/')).length, 0);
    await page.locator('#downloads-close').click();
    assert.equal(await page.evaluate(() => window.rogueChapterDownload.status), 'cancelled');
    pass('chapter preview reports required download without fetching combat and Back cancels before starting');

    await page.evaluate(() => window.roguePrepareChapter(0));
    await page.waitForFunction(() => !document.querySelector('#downloads-confirm').disabled);
    holdCombat = true;
    combatGate = new Promise(resolve => { releaseCombat = resolve; });
    await page.locator('#downloads-confirm').click();
    for (let attempt = 0; !combatHeld && attempt < 100; attempt++) await new Promise(resolve => setTimeout(resolve, 50));
    assert.ok(combatHeld);
    await page.locator('#downloads-close').click();
    await page.waitForFunction(() => window.rogueChapterDownload.status === 'cancelled');
    assert.equal(await page.locator('#downloads-dialog').evaluate(node => node.open), false);
    holdCombat = false; releaseCombat();
    pass('Back during a blocked chapter transfer cancels the download without entering a run');

    await page.evaluate(() => window.roguePrepareChapter(0));
    await page.waitForFunction(() => document.querySelector('#downloads-dialog').open && !document.querySelector('#downloads-confirm').disabled);
    assert.equal(await page.evaluate(() => document.activeElement.id), 'downloads-confirm', 'Enter goes on, not back');
    await page.setViewportSize({width: 844, height: 390});
    await page.evaluate(() => window.rogueCommanderLanguage('zh-CN'));
    assert.equal(await page.locator('#downloads-title').innerText(), '准备远征');
    const bounds = await page.locator('#downloads-dialog').boundingBox();
    assert.ok(bounds && bounds.x >= 0 && bounds.y >= 0 && bounds.x + bounds.width <= 845 && bounds.y + bounds.height <= 391, JSON.stringify(bounds));
    await page.screenshot({path: path.join(OUTPUT, 'chapter-download-mobile.png')});
    await page.evaluate(() => window.rogueCommanderLanguage('en'));
    await page.locator('#downloads-confirm').click();
    await page.waitForFunction(() => window.rogueChapterDownload.status === 'ready');
    assert.equal(await page.locator('#downloads-dialog').evaluate(node => node.open), false);
    pass('chapter confirmation saves combat before signaling ready; mobile localized modal fits viewport');

    requests.length = 0;
    await page.evaluate(() => window.roguePrepareChapter(1));
    await page.waitForFunction(() => document.querySelector('#downloads-dialog').open && !document.querySelector('#downloads-confirm').disabled);
    await page.locator('#downloads-confirm').click();
    await page.waitForFunction(() => window.rogueChapterDownload.stage === 1 && window.rogueChapterDownload.status === 'ready');
    assert.deepEqual(requests.map(r => r.path).filter(file => file !== 'sw.js'), ['assets/places/tidal_causeway/plate.webp']);
    pass('another gate downloads its own battlefield and nothing else');

    // Delay only the release transport to reproduce an in-flight return-to-menu
    // request crossing an immediate new chapter entry. The worker/RPC stay real.
    await page.evaluate(() => {
      const original = ServiceWorker.prototype.postMessage;
      ServiceWorker.prototype.postMessage = function(data, ...args) {
        if (data.type === 'PIN_GROUPS' && data.groups?.length === 0) {
          setTimeout(() => original.call(this, data, ...args), 150);
        } else original.call(this, data, ...args);
      };
      window.restoreFixturePostMessage = () => { ServiceWorker.prototype.postMessage = original; };
      window.rogueReleaseChapter();
      window.roguePrepareChapter(0);
    });
    await page.waitForFunction(() => window.rogueChapterDownload.stage === 0 && window.rogueChapterDownload.status === 'ready');
    await page.evaluate(() => window.restoreFixturePostMessage());
    await page.evaluate(() => window.rogueOpenDownloads());
    await page.waitForFunction(() => !document.querySelector('#downloads-remove').disabled);
    await page.locator('#downloads-remove').click();
    await page.locator('#downloads-summary').filter({hasText: 'Resources in an open expedition cannot be removed'}).waitFor();
    await page.locator('#downloads-close').click();
    pass('delayed unawaited chapter release cannot clear the next chapter resource protection');


    await page.evaluate(() => { localStorage.setItem('fixture-progress', 'preserve-me'); window.rogueOpenDownloads(); });
    await page.waitForFunction(() => !document.querySelector('#downloads-confirm').disabled);
    await page.locator('#downloads-confirm').click();
    await page.waitForFunction(() => document.querySelector('#downloads-confirm').hidden);
    assert.equal(requests.filter(r => r.path === 'assets/fonts/OFL.txt').length, 1);
    assert.deepEqual((await page.locator('#downloads-groups p').allInnerTexts()).map(row => row.split(' · ')[0]), ['Launcher & shared interface',
      'Commanders, enemies and skills', 'The Dawn Pass', 'The Tidal Causeway', 'The Ember Foundry', 'The Frozen Bridge', 'The Green Cloister',
      'The Rift Citadel', 'Credits & supporting files'], 'the packs lie in the order of the campaign');
    await page.screenshot({path: path.join(OUTPUT, 'offline-manager-mobile.png')});
    await page.locator('#downloads-remove').click();
    await page.locator('#downloads-summary').filter({hasText: 'Resources in an open expedition cannot be removed'}).waitFor();
    await page.evaluate(() => window.rogueReleaseChapter());
    await page.locator('#downloads-remove').click();
    await page.locator('#downloads-summary').filter({hasText: 'Extra downloads removed'}).waitFor();
    assert.equal(await page.evaluate(() => localStorage.getItem('fixture-progress')), 'preserve-me');
    const storage = await page.evaluate(async () => {
      const worker = navigator.serviceWorker.controller;
      return new Promise(resolve => { const channel = new MessageChannel(); channel.port1.onmessage = event => resolve(event.data); worker.postMessage({type: 'STATUS', target: 'client', wasmEncoding: 'gzip', groups: ['all']}, [channel.port2]); });
    });
    assert.ok(storage.groups.find(group => group.id === 'core').ready);
    assert.equal(storage.groups.find(group => group.id === 'combat').ready, false);
    assert.equal(storage.groups.find(group => group.id === 'optional').ready, false);
    await page.locator('#downloads-close').click();
    await page.setViewportSize({width: 1280, height: 720});
    pass('offline manager downloads extras, protects live battle assets and removes extras without clearing launcher or progress');

    await page.evaluate(() => {
      const original = ServiceWorker.prototype.postMessage;
      window.fixtureCancelReleaseCount = 0;
      ServiceWorker.prototype.postMessage = function(data, ...args) {
        if (data.type === 'PIN_GROUPS' && data.groups?.length === 0) window.fixtureCancelReleaseCount++;
        if (data.type === 'PIN_GROUPS' && data.groups?.includes('combat')) {
          window.releaseFixtureCombatPin = () => new Promise(resolve => setTimeout(() => {
            original.call(this, data, ...args); resolve();
          }, 150));
        } else original.call(this, data, ...args);
      };
      window.restoreFixturePostMessage = () => { ServiceWorker.prototype.postMessage = original; };
      window.roguePrepareChapter(3);
    });
    await page.waitForFunction(() => document.querySelector('#downloads-dialog').open && !document.querySelector('#downloads-confirm').disabled);
    await page.locator('#downloads-confirm').click();
    await page.waitForFunction(() => typeof window.releaseFixtureCombatPin === 'function');
    await page.locator('#downloads-close').click();
    assert.equal(await page.evaluate(() => window.rogueChapterDownload.status), 'cancelled');
    await page.evaluate(async () => {
      await window.releaseFixtureCombatPin();
      await window.rogueReleaseChapter(); // Drain pin + cancellation release queue.
      window.restoreFixturePostMessage();
    });
    assert.equal(await page.evaluate(() => window.fixtureCancelReleaseCount), 2, 'Back itself must enqueue a release before the explicit drain release');
    assert.equal(await page.evaluate(() => window.rogueChapterDownload.status), 'cancelled');
    assert.equal(await page.locator('#downloads-dialog').evaluate(node => node.open), false);
    await page.evaluate(() => window.rogueOpenDownloads());
    await page.waitForFunction(() => !document.querySelector('#downloads-remove').disabled);
    await page.locator('#downloads-remove').click();
    await page.locator('#downloads-summary').filter({hasText: 'Extra downloads removed'}).waitFor();
    await page.locator('#downloads-close').click();
    pass('Back while final combat pin is in flight never signals ready afterward and releases the canceled expedition lease');



    current = 'v2';
    await page.reload();
    await page.evaluate(async () => (await navigator.serviceWorker.getRegistration()).update());
    await page.locator('#cache-update').waitFor({state: 'visible'});
    for (const [width, height] of [[1280,720], [844,390], [393,852]]) {
      await page.setViewportSize({width, height});
      for (const selector of ['#start', '#cache-update']) {
        const box = await page.locator(selector).boundingBox();
        assert.ok(box && box.x >= 0 && box.y >= 0 && box.x + box.width <= width + 1 && box.y + box.height <= height + 1, `${selector} clipped at ${width}x${height}: ${JSON.stringify(box)}`);
      }
      await page.screenshot({path: path.join(OUTPUT, `update-offer-${width}x${height}.png`)});
    }
    pass('update offer and Start fit desktop, landscape phone and portrait viewports');
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    await page.evaluate(() => window.rogueOpenDownloads());
    await page.locator('#downloads-update-apply').waitFor({state: 'visible'});
    pass('Start plays the version that is there while an update is offered, and the settings go on offering it');

    await context.close();
    context = await launch();
    page = await context.newPage(); observe(page);
    await page.goto(base);
    await page.locator('#cache-update').waitFor({state: 'visible'});
    assert.match(await page.locator('#cache-status').textContent(), /new version/);
    pass('update offer survives a full browser restart and natural worker activation');
    await page.locator('#cache-update').click();
    await page.waitForFunction(() => document.querySelector('#cache-status').textContent.includes('Game files saved'));
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v2');
    pass('Download & update commits, reloads and starts the new engine');

    current = 'v3'; failResource = true;
    await page.reload();
    await page.evaluate(async () => (await navigator.serviceWorker.getRegistration()).update());
    await page.locator('#cache-update').waitFor({state: 'visible'});
    await page.locator('#cache-update').click();
    await page.locator('#cache-status').filter({hasText: 'Update failed'}).waitFor();
    assert.equal(await page.locator('#start').isEnabled(), true);
    assert.match(await page.locator('#cache-update').textContent(), /Retry update/);
    await page.screenshot({path: path.join(OUTPUT, 'failed-update-old-version-available.png')});
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v2');
    pass('failed update shows retry while keeping Start available for previous engine');

    await context.close();
    current = 'v1'; failResource = false; legacyMode = true;
    context = await launch('legacy-profile');
    page = await context.newPage(); observe(page);
    await page.goto(base);
    await page.evaluate(async () => {
      await navigator.serviceWorker.register('./sw.js', {scope: './', updateViaCache: 'none'});
      await navigator.serviceWorker.ready;
    });
    await page.waitForFunction(() => Boolean(navigator.serviceWorker.controller));
    const legacyTab = await context.newPage(); observe(legacyTab);
    await legacyTab.goto(base);
    await legacyTab.waitForFunction(() => Boolean(navigator.serviceWorker.controller));
    legacyMode = false;
    await page.reload();
    await page.locator('#start').waitFor();
    await until(page, async () => Boolean((await navigator.serviceWorker.getRegistration()).waiting));
    let migrations = 0;
    page.on('request', request => { if (request.isNavigationRequest() && request.frame() === page.mainFrame()) migrations++; });
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'), null, {timeout: 45000});
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    assert.equal(migrations, 1, `Unexpected migration reload count: ${migrations}`);
    assert.equal(await page.evaluate(() => sessionStorage.getItem('rogue-cache-resume-start')), null);
    pass('legacy network-only worker migrates through waiting worker and resumes Start after one reload');
    await context.close();
    context = await launch('activation-race-profile');
    page = await context.newPage(); observe(page);
    await page.addInitScript(() => {
      const register = navigator.serviceWorker.register.bind(navigator.serviceWorker);
      navigator.serviceWorker.register = async (...args) => {
        const actual = await register(...args);
        let activeRead = false, waitingRead = false;
        return new Proxy(actual, {get(target, property) {
          if (window.forceActivationRace && property === 'active' && !activeRead) {
            activeRead = true; return null;
          }
          if (window.forceActivationRace && property === 'waiting') {
            if (!waitingRead) { waitingRead = true; return target.active; }
            return null;
          }
          const value = Reflect.get(target, property, target);
          return typeof value === 'function' ? value.bind(target) : value;
        }});
      };
    });
    await page.goto(base);
    await page.locator('#cache-status').filter({hasText:'Each gate is downloaded'}).waitFor();
    requests.length = 0;
    await page.evaluate(async () => { await navigator.serviceWorker.ready; });
    await page.waitForTimeout(100);
    await page.evaluate(() => { window.forceActivationRace = true; });
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.ok(requests.some(r => r.path === 'changed.txt'), 'Activation must not skip core preparation');
    pass('worker activating during its STATUS reply retains the inspected reference and prepares core');
    await context.close();
    current = 'v1';
    context = await launch('live-update-profile');
    page = await context.newPage(); observe(page);
    await page.goto(base);
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    await page.evaluate(() => window.roguePrepareChapter(0));
    await page.waitForFunction(() => !document.querySelector('#downloads-confirm').disabled);
    await page.locator('#downloads-confirm').click();
    await page.waitForFunction(() => window.rogueChapterDownload.status === 'ready');
    assert.equal(await page.evaluate(() => window.rogueExpeditionActive), true);
    current = 'v2';
    requests.length = 0;
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await page.locator('#update-notice').waitFor({state:'visible'});
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    assert.equal(requests.filter(r => r.path !== 'sw.js').length, 0, 'checking must not download new engine/assets');
    await page.evaluate(() => window.rogueOpenDownloads());
    await page.locator('#downloads-update-apply').waitFor({state:'visible'});
    assert.equal(await page.locator('#downloads-update-apply').isDisabled(), true);
    assert.match(await page.locator('#downloads-version').textContent(), /Installed v1.*Available v2/);
    await page.setViewportSize({width:844,height:390});
    await page.screenshot({path:path.join(OUTPUT,'live-update-expedition-protected.png')});
    await page.evaluate(() => document.querySelector('#downloads-update-apply').dispatchEvent(new Event('click')));
    await page.waitForTimeout(100);
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v1');
    pass('running client discovers new release without downloads or reload, and update activation is blocked during an expedition');
    await page.evaluate(() => window.rogueReleaseChapter());
    assert.equal(await page.locator('#downloads-update-apply').isEnabled(), true);
    await page.screenshot({path:path.join(OUTPUT,'live-update-ready-after-expedition.png')});
    await page.locator('#downloads-update-apply').click();
    await page.locator('#start').waitFor({state:'visible'});
    await page.locator('#cache-status').filter({hasText:'Game files saved'}).waitFor();
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v2');
    assert.equal(requests.filter(r => r.path === 'rogue_commander_bg.wasm.gz').length, 0, 'unchanged WASM must be reused');
    pass('settings update after returning to chapters activates new engine and reuses unchanged WASM');
    current = 'v3';
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await page.locator('#update-notice').waitFor({state:'visible'});
    await page.addInitScript(() => {
      const original = ServiceWorker.prototype.postMessage;
      let first = true;
      ServiceWorker.prototype.postMessage = function(data, ...args) {
        if (first && data.type === 'STATUS') {
          first = false; setTimeout(() => original.call(this, data, ...args), 1000);
        } else original.call(this, data, ...args);
      };
    });
    await page.reload();
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
    assert.equal(await page.evaluate(() => window.fixtureEngineVersion), 'v2');
    pass('a quick Start before the first STATUS has answered plays the installed version too');

    // What src/game/run_record.rs writes: a sum, the head, and the parts that only the engine reads.
    const record = 'ROGUE-RUN-1 0123456789abcdef\n' + JSON.stringify({stage: 0, wave: 7, hero: 'StoneWarden', level: 12,
      told: {en: 'The Dawn Pass · wave 7 · Stone Warden', 'zh-CN': '曙光山口 · 第 7 波 · 山铠守卫'}}) + '\nsession\t{}\n';
    const reopen = async text => {
      await page.evaluate(text => localStorage.setItem('rogue_commander_run_v1', text), text);
      await page.reload();
      await page.locator('#start').waitFor({state: 'visible'});
    };
    const goesOn = async button => {
      await page.locator(button).click();
      await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'));
      return page.evaluate(() => window.rogueContinue);
    };
    await reopen(record);
    assert.equal(await page.locator('#start').innerText(), 'Continue\nThe Dawn Pass · wave 7 · Stone Warden');
    await page.screenshot({path: path.join(OUTPUT, 'continue.png')});
    await page.locator('[data-language="zh-CN"]').click();
    assert.equal(await page.locator('#start').innerText(), '继续\n曙光山口 · 第 7 波 · 山铠守卫');
    await page.setViewportSize({width: 390, height: 844});
    await page.screenshot({path: path.join(OUTPUT, 'continue-upright.png')});
    await page.setViewportSize({width: 844, height: 390});
    await page.screenshot({path: path.join(OUTPUT, 'continue-low.png')});
    for (const button of ['#start', '#start-road']) {
      const box = await page.locator(button).boundingBox();
      assert(box.y >= 0 && box.y + box.height <= 390, `${button} is in the window: ${JSON.stringify(box)}`);
    }
    await page.setViewportSize({width: 1280, height: 720});
    await page.locator('[data-language="en"]').click();
    assert.equal(await goesOn('#start'), true);
    await reopen(record);
    assert.equal(await goesOn('#start-road'), false);
    await page.evaluate(() => document.querySelector('#bevy-canvas').dispatchEvent(new Event('webglcontextlost')));
    assert.match(await page.locator('#lost-copy').innerText(), /the battle goes on at the start of this wave/);
    pass('a battle that was broken off goes on from the start page, and the other gates stay open');
    for (const broken of ['', 'ROGUE-RUN-1 0123456789abcdef', 'ROGUE-RUN-1 0\n{"stage":']) {
      await reopen(broken);
      assert.equal(await page.locator('#start').innerText(), 'Play');
      assert.equal(await page.locator('#start-road').isHidden(), true);
    }
    assert.equal(await goesOn('#start'), false);
    await page.evaluate(() => document.querySelector('#bevy-canvas').dispatchEvent(new Event('webglcontextlost')));
    assert.match(await page.locator('#lost-copy').innerText(), /the gates you have won are kept/);
    pass('without a battle that can be read the start page offers a new game');
    assert.deepEqual(errors, []);
    await fs.writeFile(path.join(OUTPUT, 'results.json'), JSON.stringify({passed: results, pageErrors: errors, engine: 'stub only; production HTML/CSS/PWA/SW and real CacheStorage'}, null, 2));
    console.log(`\n${results.length} real startup-UI scenarios passed; evidence: ${OUTPUT}`);
  } finally {
    releaseCombat?.(); releaseDownload();
    await context?.close();
    await new Promise(resolve => server.close(resolve));
    await fs.rm(temporary, {recursive: true, force: true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
