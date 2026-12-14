// Plays the demo from start to finish with real key presses and clicks: node tools/playtest.mjs <outDir> [film]
// With "film" it also saves short clips and views for the store page.
// It is moved from place to place and has its view pointed for it; everything else goes through the game's own controls.
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { open, pause } from './chrome.mjs';

const film = process.argv[3] === 'film';
const game = await open({ out: process.argv[2], seconds: film ? 3000 : 1500, width: 320, height: 180 });
const began = Date.now();
const say = line => console.log(`${((Date.now() - began) / 1000).toFixed(0).padStart(4)} s  ${line}`);
const hud = async () => JSON.parse(await game.value('JSON.stringify(window.demoHud)'));
const go = (x, z) => game.value(`window.demoGo = [${x}, ${z}, 0, 0]; 0`);
const look = (x, z, up = 0) => game.value(`window.demoAim = [${x}, ${up}, ${z}]; 0`);
const frames = async n => {
  const from = await game.value('window.demoFrame');
  while (await game.value('window.demoFrame') < from + n) await pause(15);
};
const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
// The stream's course, as in sim/src/valley.rs.
const streamX = z => z < 34
  ? 46 + 3 * Math.sin((z - 7) * 0.23) * smooth(7, 12, z) * (1 - smooth(27, 33, z))
  : 46 + 18 * smooth(36, 60, z);
const codes = { e: ['KeyE', 69], q: ['KeyQ', 81], r: ['KeyR', 82], w: ['KeyW', 87] };
async function tap(k) {
  k = String(k);
  const [code, number] = codes[k] ?? [`Digit${k}`, 48 + Number(k)];
  await game.key('keyDown', code, k, number);
  await frames(2);
  await game.key('keyUp', code, k, number);
  await frames(2);
}
async function click(button = 'left') {
  await game.mouse('mousePressed', button);
  await frames(2);
  await game.mouse('mouseReleased', button);
  await frames(2);
}
async function check(what, ok) {
  if (ok) return say(`ok: ${what}`);
  const h = await hud();
  await game.size(1280, 720);
  await frames(3);
  await game.picture('failed');
  await game.close(`FAILED: ${what}\n${JSON.stringify(h, null, 1)}`);
}
const text = shown => game.value(`document.getElementById('hud').style.opacity = ${shown ? 1 : 0}; 0`);
// While Chrome draws slowly each frame covers a tenth of a second of play, so a picture a frame plays at 10 a second.
async function clip(name, count, every = () => {}) {
  if (!film || existsSync(join(process.argv[2], `-00.png`))) return;
  await text(false);
  await game.size(960, 540);
  await frames(2);
  for (let k = 0; k < count; k++) {
    await every(k);
    await game.picture(`${name}-${String(k).padStart(2, '0')}`);
    await frames(1);
  }
  await text(true);
  await game.size(320, 180);
  await frames(2);
}
async function view(name, [x, z], [tx, tz, up], size = [1920, 1080]) {
  if (!film || existsSync(join(process.argv[2], `view-.png`))) return;
  await go(x, z);
  await look(tx, tz, up);
  await text(false);
  await game.size(...size);
  await frames(5);
  await game.picture(`view-${name}`);
  await text(true);
  await game.size(320, 180);
  await frames(2);
}
async function picture(name) {
  await game.size(...(film ? [1920, 1080] : [1280, 720]));
  await frames(4);
  await game.picture(name);
  await game.size(320, 180);
  await frames(2);
}
const raw = async k => Number((await hud()).raw.split('|')[k].split(' ')[0]);
const part = async name => Number((await hud()).bar.split('|').find(t => t.startsWith(`${name};`)).split(';')[1]);

async function gather(kind, want) {
  const spots = JSON.parse(await game.value('JSON.stringify(window.demoSources)')).filter(s => s[0] === kind);
  for (const s of spots) {
    if (await raw(kind) >= want) break;
    const [, x, z] = s;
    await go(x + 1.6, z + 1.2);
    await look(x, z, 0.8);
    await frames(3);
    if (!(await hud()).prompt.startsWith('Hold left mouse')) continue;
    await game.mouse('mousePressed');
    let last = -1, still = 0;
    while (still < 12 && await raw(kind) < want) {
      await frames(4);
      const now = await raw(kind);
      still = now === last ? still + 1 : 0;
      last = now;
    }
    await game.mouse('mouseReleased');
  }
  await check(`gathered ${want} of ${['wood', 'clay', 'ore'][kind]}`, await raw(kind) >= want);
}
async function craft(station, list) {
  await go(...(station === 'Workbench' ? [32.2, 78.4] : [33.8, 72.8]));
  await frames(2);
  await tap('e');
  await check(`${station} opens`, (await hud()).menu?.startsWith(station));
  if (station === 'Workbench' && !craft.seen) { craft.seen = true; await picture('workbench'); }
  for (const [number, name, n] of list) {
    const before = await part(name);
    for (let k = 0; k < n; k++) await tap(number);
    await check(`made ${n} ${name}`, await part(name) === before + n);
  }
  await tap('e');
}
async function arm(x, z, button, frameLimit) {
  await look(x, z);
  await frames(8);
  await game.mouse('mousePressed', button);
  await frames(frameLimit);
  await game.mouse('mouseReleased', button);
}

say(`started in ${(await game.load()).toFixed(1)} s`);
// Hidden Chrome can't lock the mouse, so this pretends it did. Real locking needs a person to check.
await game.value(`document.getElementById('glcanvas').requestPointerLock = function () {
  Object.defineProperty(document, 'pointerLockElement', { value: this, configurable: true }); }; 0`);
await game.value('window.demoFrame = 0; (function f() { demoFrame++; requestAnimationFrame(f); })()');
await picture('title');
await click();
await check('a click starts play', (await hud()).playing === '1');
await frames(5);
await picture('begin');
await view('start', [33, 90], [47, 38, 10]);
await view('sky', [50, 70], [38, 30, 30], [3000, 1520]);

await go(34, 80);
await frames(3);
await gather(0, 48);
await gather(2, 17);
await gather(1, 11);
await craft('Workbench', [[1, 'Water wheel', 1], [4, 'Gears 1:5', 2], [3, 'Gears 1:3', 1]]);
await craft('Furnace', [[1, 'Generator', 1], [2, 'Cable', 5]]);

// Dig from the stream to the cliff edge, then dam the stream just past the channel.
await go(53.5, 60.5);
await frames(3);
await tap('e');
await check('the excavator can be driven', (await hud()).prompt.includes('dig'));
const from = [streamX(52), 52], to = [49, 62.2];
const long = Math.hypot(to[0] - from[0], to[1] - from[1]);
const side = [-(to[1] - from[1]) / long, (to[0] - from[0]) / long];
const ground = (x, z) => game.value(`window.demoHeights[${Math.round((z - 48) * 2) * 61 + Math.round((x - 40) * 2)}]`);
const level = await ground(streamX(52), 52) + 0.15;
for (let k = 0; k <= 14; k++) {
  const f = k / 14;
  const p = [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f];
  const cab = [p[0] + side[0] * 4.5, p[1] + side[1] * 4.5];
  await go(...cab);
  await frames(12);
  for (let n = 0; n < 12 && await ground(...p) > level - 0.35 - 0.25 * f; n++) {
    if (film && k === 7 && n === 0) {
      await look(...p);
      await clip('dig', 22, async f => {
        if (f === 3) await game.mouse('mousePressed', 'left');
        if (f === 11) { await game.mouse('mouseReleased', 'left'); await look(cab[0] + side[0] * 4, cab[1] + side[1] * 4); }
        if (f === 17) await game.mouse('mousePressed', 'right');
      });
      await game.mouse('mouseReleased', 'right');
    }
    await arm(...p, 'left', 9);
    if (k === 7 && n === 0) await picture('digging');
    await arm(cab[0] + side[0] * 4, cab[1] + side[1] * 4, 'right', 6);
  }
}
say('channel cut');
for (const off of [0, -1, 1, -1.8, 1.8, 0]) {
  const x = streamX(55.2);
  await go(x - 4.5, 56.2);
  for (let n = 0; n < 14 && await ground(x + off, 55.2) < level + 0.5; n++) {
    await arm(x - 9 + (n % 3), 57.5 + (n % 4), 'left', 9);
    await arm(x + off, 55.2, 'right', 6);
  }
}
say('stream dammed');
await tap('e');
await check('climbed out', !(await hud()).prompt.includes('climb out'));

// Walk along the foot of the cliff with the wheel in hand and stand it where the reading is best.
await frames(150);
await go(49, 69);
await look(49, 64.4);
await tap('1');
await frames(3);
let best = { power: 0 };
for (let x = 40; x <= 58; x += 0.7) {
  for (const z of [63.8, 64.6, 65.4]) {
    await go(x, z + 4.5);
    await look(x, z);
    await frames(2);
    const m = (await hud()).prompt.match(/Water here: (\d+) litres a second, dropping ([\d.]+)/);
    const power = m ? Number(m[1]) * Math.min(4, Number(m[2])) : 0;
    if (power > best.power) best = { power, x, z, says: m[0] };
  }
}
say(`best spot: ${JSON.stringify(best)}`);
await check('water falls somewhere along the cliff', best.power > 0);
await go(best.x, best.z + 4.5);
await look(best.x, best.z);
await frames(3);
for (let k = 0; k < 4; k++) await tap('r');
await check('the wheel shows where it will stand', (await hud()).prompt.startsWith('Left mouse: place'));
await picture('placing');
await click();
for (const [number, name] of [['4', 'first 1:5 gears'], ['4', 'second 1:5 gears'], ['3', '1:3 gears'], ['5', 'generator']]) {
  await tap('q');
  await tap(number);
  const bar = (await hud()).bar;
  // Walk along with the end of the axle.
  const end = JSON.parse(await game.value('JSON.stringify(window.demoEnds)')).at(-1);
  await go(end[0], end[2] + 5);
  await look(end[0], end[2], 1000 + end[1]);
  await frames(3);
  say((await hud()).prompt);
  await click();
  await check(`fitted the ${name}`, (await hud()).bar !== bar);
}
await tap('q');
await tap('6');
await frames(2);
say((await hud()).prompt);
await click();
await tap('q');
await frames(60);
await check('the machine explains itself', (await hud()).info);
await picture('wheel');
if (film) {
  const [x, z] = [best.x, best.z];
  await view('wheel-a', [x - 9, z + 8], [x - 1, z, 2.5]);
  await view('wheel-b', [x - 4, z + 11], [x - 2, z - 2, 3.5]);
  await view('wheel-c', [x + 6, z + 8], [x - 2, z, 2.5]);
  await go(x - 7, z + 8);
  await look(x - 1, z, 2.5);
  await clip('wheel', 24);
}
for (let k = 0; k < 100 && Number((await hud()).kw.split('|')[1]) < 10; k++) await frames(20);
await check('first job done', (await hud()).goal.includes('10 kW'));
say((await hud()).info?.replaceAll('|', '\n        '));

await gather(0, 30);
await gather(1, 32);
await gather(2, 26);
await craft('Furnace', [[1, 'Generator', 1], [2, 'Cable', 5], [3, 'Turbine', 1], [5, 'Wide pipe', 5]]);
await go(51, 45);
await look(49.5, 40);
await tap('7');
await tap('r'); await tap('r'); await tap('r'); await tap('r');
await frames(3);
await click();
await tap('q');
await tap('5');
const end = JSON.parse(await game.value('JSON.stringify(window.demoEnds)')).at(-1);
await look(end[0], end[2], 1000 + end[1]);
await frames(3);
await click();
await check('turbine and generator stand', await part('Generator') === 0);
await tap('q');
await tap('6');
await frames(3);
await click();
await check('cable run', await part('Cable') < 5);
await tap('q');
await tap('9');
await go(48.5, 30);
await look(streamX(31), 31);
await frames(3);
await click();
await check('pipe started in the stream', (await hud()).prompt.startsWith('Now look at'));
await go(51, 45);
await look(49.5, 40, 0.9);
await frames(3);
await click();
await check('pipe connected', await part('Wide pipe') < 5);
await frames(60);
await picture('turbine');
await view('turbine-a', [56, 47], [48, 38, 5]);
await view('turbine-b', [41, 47], [49, 38, 5]);
await view('turbine-c', [53, 51], [48, 36, 6]);
if (film) {
  await go(55, 47);
  await look(48, 38, 4.5);
  await clip('turbine', 18);
}
for (let k = 0; k < 100 && (await hud()).done !== '1'; k++) await frames(20);
say((await hud()).info?.replaceAll('|', '\n        '));
await check('second job done', (await hud()).done === '1');
await go(36, 84);
await look(27, 76, 2);
await frames(5);
await picture('finished');
await view('home-a', [37, 85], [29, 74, 3]);
await view('home-b', [33, 90], [44, 55, 7]);
await view('home-c', [22, 88], [46, 50, 7]);
await view('valley-a', [60, 80], [44, 45, 8]);
await view('valley-b', [80, 60], [48, 48, 4]);
await view('valley-c', [44, 31], [40, 72, 1]);
if (film) {
  await go(37, 85);
  await look(29, 74, 2.5);
  await clip('home', 12);
}
await game.close();
