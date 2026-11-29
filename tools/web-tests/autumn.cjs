// Follow the workshop document into the player and cross the stream with real keys.
const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
  const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'] });
  try {
    const root = process.env.NELINKA_URL || 'http://127.0.0.1:8765';
    const page = await browser.newPage({ viewport: { width: 1440, height: 978 } });
    const dir = path.join(__dirname, '../../screenshots');
    fs.mkdirSync(dir, { recursive: true });
    const shot = name => page.screenshot({ path: path.join(dir, 'autumn-' + name + '.png') });
    const level = JSON.parse(fs.readFileSync(path.join(__dirname, '../../levels/podzimni-prehanka.json')));
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    const ready = () => page.locator('canvas[data-ready=true]').waitFor({ timeout: 60000 });
    const settle = async () => {
      const frame = Number(await page.locator('canvas').getAttribute('data-frame'));
      await page.waitForFunction(f => Number(document.querySelector('canvas').dataset.frame) >= f + 2, frame);
    };
    const click = async (x, y) => { await page.mouse.click(x, y + 78); await settle(); };
    const key = async k => {
      await page.keyboard.down(k); await settle(); await page.keyboard.up(k); await settle();
    };
    const save = async () => {
      await page.keyboard.down('Control'); await key('s'); await page.keyboard.up('Control');
      return page.evaluate(() => JSON.parse(localStorage.getItem('nelinka-workshop-level-v2')));
    };
    await page.goto(root);
    await ready();
    const meadow = await save();
    const grass = () => page.screenshot({ clip: { x: 18, y: 302, width: 68, height: 54 } });
    const meadowGrass = await grass();
    await click(438, 15);
    await click(438, 90);
    assert.deepEqual(await save(), { ...meadow, season: 'autumn' });
    const autumnGrass = await grass();
    assert.ok(!autumnGrass.equals(meadowGrass), 'the tileset repaints the terrain palette');
    await click(438, 15); await shot('tileset'); await key('Escape');
    await page.keyboard.down('Control'); await key('z'); await page.keyboard.up('Control');
    assert.deepEqual(await save(), meadow);
    assert.ok((await grass()).equals(meadowGrass), 'undo restores the meadow preview');
    await click(348, 15); await click(400, 128);
    assert.deepEqual(await save(), level);
    await key('Tab'); await key('ArrowRight'); await key('Tab');
    assert.deepEqual(await save(), level);

    await page.evaluate(level => sessionStorage.setItem('nelinka-custom-play', JSON.stringify({
      format: 'nelinka-campaign', version: 1, name: level.name, levels: [level]
    })), level);
    await page.addInitScript(() => {
      window.autumnTime = 10000;
      performance.now = () => window.autumnTime;
    });
    await page.goto(new URL('player.html?custom=1', root).href);
    await ready();
    await page.locator('#chapters button').filter({ hasText: level.name }).click();
    const stats = page.locator('#stats');
    await stats.filter({ hasText: 'Kachňátka 0/1' }).waitFor();
    const advance = async steps => {
      for (let i = 0; i < steps; i++) {
        await page.evaluate(() => window.autumnTime += 50);
        await settle();
      }
    };
    const hop = async (held, released) => {
      await page.keyboard.down('Space'); await advance(held);
      await page.keyboard.up('Space'); await advance(released);
    };
    await advance(4);
    const sky = { x: 630, y: 110, width: 320, height: 220 };
    const still = await page.screenshot({ clip: sky });
    await advance(4);
    assert.ok(!(await page.screenshot({ clip: sky })).equals(still), 'rain moves above a stationary player');
    await page.keyboard.down('ArrowRight'); await advance(19);
    await page.keyboard.down('Space'); await advance(3);
    await shot('jump');
    await page.keyboard.up('Space'); await advance(11);
    await hop(3, 11);
    await shot('stream');
    await hop(3, 12);
    await hop(3, 14);
    await shot('shelter');
    await advance(10);
    assert.match(await stats.textContent(), /Kachňátka 1\/1.*Pamlsky 0\/1/);
    await page.keyboard.up('ArrowRight');
    await page.keyboard.down('ArrowLeft'); await advance(12);
    await hop(10, 18);
    await shot('branch');
    await advance(24);
    assert.match(await stats.textContent(), /Pamlsky 1\/1/);
    await advance(53);
    await page.keyboard.up('ArrowLeft');
    await page.locator('#title').filter({ hasText: 'Všichni jsou doma!' }).waitFor();
    assert.deepEqual(errors, []);
    console.log('PASS: tileset selection, palette redraw and undo, moving night rain, stepping stones, duckling rescue and biscuit return');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
