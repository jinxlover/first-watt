// Runs the demo in hidden, silent Chrome on the processor, not the graphics card, for the test scripts.
// Closes itself at the time limit, or if Chrome passes 3 GB.
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFile, mkdir, writeFile, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join, extname, normalize } from 'node:path';

const web = join(import.meta.dirname, '..', 'web');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

export const pause = ms => new Promise(done => setTimeout(done, ms));

export async function open({ out, seconds, width = 1280, height = 720 }) {
  await mkdir(out, { recursive: true });
  const server = createServer(async (req, res) => {
    const path = normalize(new URL(req.url, 'http://x').pathname).replace(/^[\\/]+/, '') || 'index.html';
    try {
      const body = await readFile(join(web, path));
      res.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' }).end(body);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  const base = `http://127.0.0.1:${server.address().port}/`;

  const profile = await mkdtemp(join(tmpdir(), 'waterfall-'));
  const chrome = spawn('C:/Program Files/Google/Chrome/Application/chrome.exe', [
    '--headless=new', '--mute-audio', '--no-first-run', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', 'about:blank',
  ], { stdio: ['ignore', 'ignore', 'pipe'] });

  let failed = false;
  async function close(why) {
    if (why) { failed = true; console.error(why); }
    clearTimeout(limit);
    clearInterval(memory);
    // Only the Chrome started above, with its children.
    try { execFileSync('taskkill', ['/PID', String(chrome.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
    server.close();
    await pause(500);
    await rm(profile, { recursive: true, force: true }).catch(() => {});
    process.exit(failed ? 1 : 0);
  }
  process.on('uncaughtException', e => close(e.stack));
  const limit = setTimeout(() => close(`Stopped: ${seconds} s limit`), seconds * 1000);
  const memory = setInterval(() => {
    try {
      const used = execFileSync('powershell', ['-NoProfile', '-Command',
        `(Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object { $_.CommandLine -like '*${basename(profile)}*' } | Measure-Object WorkingSetSize -Sum).Sum`]);
      if (Number(used) > 3e9) close('Stopped: Chrome passed 3 GB');
    } catch (e) { close(`Stopped: could not check memory (${e.message})`); }
  }, 15_000);

  const address = await new Promise(done => {
    let text = '';
    chrome.stderr.on('data', d => {
      text += d;
      const m = text.match(/DevTools listening on (ws:\S+)/);
      if (m) done(m[1]);
    });
  });
  const tabs = await (await fetch(`http://127.0.0.1:${new URL(address).port}/json`)).json();
  const socket = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(done => socket.addEventListener('open', done));
  let id = 0;
  const waiting = new Map();
  socket.addEventListener('message', e => {
    const m = JSON.parse(e.data);
    if (m.error) close(`Chrome refused: ${m.error.message} ${m.error.data ?? ''}`);
    if (m.id) { waiting.get(m.id)(m.result ?? m); waiting.delete(m.id); }
    if (m.method === 'Runtime.exceptionThrown') close(`PAGE ERROR ${m.params.exceptionDetails.exception?.description}`);
    if (m.method === 'Runtime.consoleAPICalled') {
      const line = m.params.args.map(a => a.value ?? a.description).join(' ');
      if (m.params.type === 'error') failed = true;
      if (!line.includes('is present in JS')) console.log(`[${m.params.type}]`, line.slice(0, 1500));
    }
  });
  const send = (method, params = {}) => new Promise(done => {
    waiting.set(++id, done);
    socket.send(JSON.stringify({ id, method, params }));
  });
  const value = async expression => (await send('Runtime.evaluate', { expression })).result?.value;
  const size = (w, h) => send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await send('Runtime.enable');
  await send('Page.enable');
  await size(width, height);

  return {
    value, size, close,
    async load(query = '', from = base) {
      await send('Page.navigate', { url: from + query });
      for (let k = 0; k < 160; k++) {
        await pause(250);
        const ready = await value('window.demoReady');
        if (ready) return ready / 1000;
      }
      await close('The game never started');
    },
    async picture(name) {
      const { data } = await send('Page.captureScreenshot', { format: 'png' });
      await writeFile(join(out, `${name}.png`), Buffer.from(data, 'base64'));
    },
    mouse: (type, button = 'left') =>
      send('Input.dispatchMouseEvent', { type, x: width / 2, y: height / 2, button, clickCount: 1 }),
    key: (type, code, key, number) =>
      send('Input.dispatchKeyEvent', { type, code, key, windowsVirtualKeyCode: number }),
  };
}
