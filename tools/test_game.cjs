#!/usr/bin/env node
// The built game in a real browser: from the start page into a battle, on with it after the browser was closed and
// without a network, and a new one with a finger on a phone as Chrome imitates it.
// PWA_GAME_URL is where dist/ is served, PWA_GAME_OUTPUT where the pictures go: look at them.
const {chromium} = require('playwright');
const fs = require('node:fs/promises');
const path = require('node:path');
const os = require('node:os');
const assert = require('node:assert/strict');

const base = process.env.PWA_GAME_URL || 'http://localhost:8767/';
const output = path.resolve(process.env.PWA_GAME_OUTPUT || 'target/pwa-game');
// Without a graphics card the browser draws in software, which is slow but right.
const drawing = (process.env.CHROMIUM_ARGS || '--use-gl=angle --use-angle=swiftshader --enable-unsafe-swiftshader').split(' ');

(async () => {
  await fs.mkdir(output, {recursive: true});
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'rogue-game-'));
  const manifest = await (await fetch(base + 'asset-manifest.json')).json();
  const files = new Map(manifest.files.flatMap(f => [[new URL(f.path, base).href, f], [new URL(f.url, base).href, f]]));
  const asked = [], errors = [], messages = [];
  let context, page;

  async function open(offline, screen = {viewport: {width: 1280, height: 720}}) {
    context = await chromium.launchPersistentContext(profile, {
      executablePath: process.env.CHROMIUM_EXECUTABLE_PATH, headless: true, ...screen,
      args: ['--no-sandbox', '--disable-dev-shm-usage', ...drawing],
    });
    await context.setOffline(offline);
    context.on('request', request => { const file = files.get(request.url()); if (file) asked.push(file); });
    page = await context.newPage();
    page.on('crash', () => errors.push('the page crashed'));
    page.on('pageerror', error => errors.push(String(error)));
    page.on('console', message => {
      messages.push(message.type() + ': ' + message.text());
      const bad = message.type() === 'error' || /(?:%c|\b)ERROR(?:%c|\b)/.test(message.text());
      if (bad && !message.text().includes('exceptions for control flow') && !message.text().includes('ERR_INTERNET_DISCONNECTED')) errors.push(message.text());
    });
    await page.goto(base + '?lang=en');
    await page.locator('#start').waitFor();
  }
  const picture = async name => {
    const file = path.join(output, name + '.png');
    await page.screenshot({path: file});
    return 'data:image/png;base64,' + (await fs.readFile(file)).toString('base64');
  };
  // How many pixels of a part of the picture are as told: [r, g, b] each at least or at most.
  const count = (data, [x, y, w, h], low, high) => page.evaluate(async ([data, x, y, w, h, low, high]) => {
    const bitmap = await createImageBitmap(await (await fetch(data)).blob());
    const canvas = new OffscreenCanvas(w, h), paint = canvas.getContext('2d');
    paint.drawImage(bitmap, x, y, w, h, 0, 0, w, h);
    const pixels = paint.getImageData(0, 0, w, h).data;
    let found = 0;
    for (let i = 0; i < pixels.length; i += 4)
      if ([0, 1, 2].every(c => pixels[i + c] >= low[c] && pixels[i + c] <= high[c])) found++;
    return found;
  }, [data, x, y, w, h, low, high]);
  async function until(name, what, seconds = 180) {
    const end = Date.now() + seconds * 1000;
    for (;;) {
      const data = await picture(name);
      if (await what(data)) return;
      if (Date.now() > end) throw Error(name + ' does not come: ' + path.join(output, name + '.png'));
      await page.waitForTimeout(1000);
    }
  }
  const groups = () => page.evaluate(async () => {
    const worker = (await navigator.serviceWorker.getRegistration()).active;
    return new Promise(resolve => {
      const channel = new MessageChannel();
      channel.port1.onmessage = event => { channel.port1.close(); resolve(event.data.groups); };
      worker.postMessage({type: 'STATUS', target: 'client', groups: ['all'], wasmEncoding: 'gzip'}, [channel.port2]);
    });
  });
  async function start(name) {
    await picture(name + '-start');
    await page.locator('#start').click();
    await page.waitForFunction(() => document.querySelector('#loading').classList.contains('hidden'), null, {timeout: 240000});
  }
  async function road(name) {
    await start(name);
    // the bronze button that marches out
    await until(name + '-road', data => count(data, [30, 380, 420, 220], [110, 55, 10], [215, 135, 70]).then(found => found > 3000));
  }
  // The red life of the commander at the lower edge: no page lies over the battle.
  const fights = name => until(name + '-battle', data => count(data, [448, 640, 168, 14], [105, 0, 0], [255, 80, 80]).then(found => found > 600));
  async function battle(name) {
    await page.waitForTimeout(4000);
    await picture(name + '-commanders');
    await page.keyboard.press('1');
    // After four seconds the first cards open by themselves: dark blue plates over the bright road. One is taken,
    // and the battle goes on until the next ones come after twenty seconds.
    await until(name + '-cards', data => count(data, [800, 440, 205, 28], [5, 10, 18], [45, 55, 75]).then(found => found > 3000));
    await page.keyboard.press('1');
    await fights(name);
    await page.waitForTimeout(8000);
    await picture(name + '-fight');
    return page.evaluate(() => new Promise(resolve => {
      let frames = 0; const start = performance.now();
      const next = now => { frames++; if (now - start < 5000) requestAnimationFrame(next); else resolve(frames * 1000 / (now - start)); };
      requestAnimationFrame(next);
    }));
  }

  try {
    await open(false);
    await road('1');
    assert.deepEqual([...new Set(asked.map(file => file.group))].filter(group => group !== 'core'), []);
    console.log('PASS the road needs the first pack only,', Math.round([...new Set(asked)].reduce((sum, file) => sum + file.bytes, 0) / 1e5) / 10, 'MB');
    await page.keyboard.press('Enter');
    await page.locator('#downloads-dialog').waitFor({state: 'visible', timeout: 30000});
    await picture('1-download');
    await page.locator('#downloads-confirm').click();
    await page.locator('#downloads-dialog').waitFor({state: 'hidden', timeout: 240000});
    const ready = (await groups()).filter(group => group.ready).map(group => group.id);
    for (const group of ['core', 'combat', 'gate-1']) assert.ok(ready.includes(group), group + ' is not there: ' + ready);
    assert.ok(!ready.includes('gate-2'));
    console.log('PASS the first gate is loaded when it is entered, the others are not');
    const online = await battle('1');
    console.log('PASS a battle,', online.toFixed(1), 'frames a second');
    await context.close();

    await open(true);
    assert.match(await page.locator('#start').innerText(), /^Continue\nThe Dawn Pass · wave 1 · /);
    await start('2');
    // it stands still, and the bronze button in the middle leads back into it
    await until('2-paused', data => count(data, [440, 120, 400, 160], [110, 55, 10], [215, 135, 70]).then(found => found > 9000));
    await page.keyboard.press('Escape');
    await fights('2');
    assert.equal(await page.locator('#downloads-dialog').isVisible(), false);
    console.log('PASS the battle goes on after the browser was closed, and without a network');
    await context.close();

    const dots = 3;
    await open(false, {viewport: {width: 844, height: 390}, deviceScaleFactor: dots, isMobile: true, hasTouch: true});
    // most of a part of the screen has the colour
    const filled = ([x, y, w, h], low, high) => data =>
      count(data, [x, y, w, h].map(part => part * dots), low, high).then(found => found > w * h * dots * dots * 0.4);
    const bronze = [[110, 55, 10], [215, 135, 70]];
    // no battle waits on this phone
    await page.evaluate(() => localStorage.removeItem('rogue_commander_run_v1'));
    await page.reload();
    assert.equal((await page.locator('#start').innerText()).trim(), 'Play');
    await start('3');
    await until('3-road', filled([35, 262, 155, 28], ...bronze));
    await page.touchscreen.tap(113, 276);
    await until('3-commanders', filled([300, 310, 505, 26], ...bronze), 60);
    await page.touchscreen.tap(552, 322);
    await until('3-battle', async data => !(await filled([300, 310, 505, 26], ...bronze)(data)), 60);
    console.log('PASS a finger marches out and chooses a commander on a phone');
    assert.deepEqual(errors, []);
  } finally {
    await fs.writeFile(path.join(output, 'console.log'), messages.join('\n'));
    await context?.close();
    await fs.rm(profile, {recursive: true, force: true});
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
