// Packs web\ into one file, index.html, that opens straight from disk with no server.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const web = name => join(root, 'web', name);

let page = readFileSync(web('index.html'), 'utf8');
for (const name of ['mq_js_bundle.js', 'sound.js', 'hud.js']) {
  const tag = `<script src="${name}"></script>`;
  if (!page.includes(tag)) throw new Error(`index.html no longer loads ${name}`);
  const code = readFileSync(web(name), 'utf8').replaceAll('</script', '<\\/script');
  page = page.replace(tag, () => `<script>\n${code}\n</script>`);
}
const start = "load('game.wasm');";
if (page.split(start).length !== 2) throw new Error('index.html no longer starts the game as expected');
const wasm = readFileSync(web('game.wasm')).toString('base64');
page = page.replace(start, () => `// The game itself, packed into the page.
const packed = Uint8Array.from(atob('${wasm}'), c => c.charCodeAt(0));
window.fetch = async () => new Response(packed, { headers: { 'content-type': 'application/wasm' } });
${start}`);
writeFileSync(join(root, 'index.html'), page);
console.log(`index.html ${(page.length / 1e6).toFixed(2)} MB`);
