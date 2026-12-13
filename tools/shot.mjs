// Saves pictures from fixed viewpoints: node tools/shot.mjs <outDir> name=x,y,z,yaw,pitch [name=...]
import { open, pause } from './chrome.mjs';

const [out, ...shots] = process.argv.slice(2);
const game = await open({ out, seconds: 90 });
for (const shot of shots) {
  const [name, view] = shot.split('=');
  const started = await game.load(`?view=${view}`);
  await pause(2500);
  await game.picture(name);
  console.log(`${name}: started in ${started.toFixed(1)} s`);
}
await game.close();
