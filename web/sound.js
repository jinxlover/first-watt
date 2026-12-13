// All the demo's sound, made from noise and tones. Silent until the player first clicks.
let audio, master, muted = false;
const loops = {};

function startSound() {
  if (audio) { audio.resume(); return; }
  audio = new AudioContext();
  master = audio.createGain();
  master.gain.value = muted ? 0 : 0.5;
  master.connect(audio.destination);

  const noise = audio.createBuffer(1, audio.sampleRate * 4, audio.sampleRate);
  const data = noise.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  loops.noise = noise;

  // Water: two bands of noise, one low for weight and one high for splash.
  const water = audio.createGain();
  for (const [type, hz, level] of [['lowpass', 420, 0.5], ['bandpass', 1900, 0.16]]) {
    const source = Object.assign(audio.createBufferSource(), { buffer: noise, loop: true });
    const filter = Object.assign(audio.createBiquadFilter(), { type });
    filter.frequency.value = hz;
    const gain = audio.createGain();
    gain.gain.value = level;
    source.connect(filter).connect(gain).connect(water);
    source.start(0, hz % 3);
  }
  loops.water = steady(water, 0.55);
  loops.engine = steady(tones([[41, 'sawtooth', 0.5], [61.5, 'square', 0.14]], 260), 0.3);
  loops.hum = steady(tones([[50, 'sine', 0.5], [100, 'sine', 0.4], [150, 'triangle', 0.1]], 600), 0.05);
}

function tones(parts, cutoff) {
  const out = Object.assign(audio.createBiquadFilter(), { type: 'lowpass' });
  out.frequency.value = cutoff;
  for (const [hz, type, level] of parts) {
    const o = Object.assign(audio.createOscillator(), { type });
    o.frequency.value = hz;
    const g = audio.createGain();
    g.gain.value = level;
    o.connect(g).connect(out);
    o.start();
  }
  return out;
}

function steady(node, top) {
  const gain = audio.createGain();
  gain.gain.value = 0;
  node.connect(gain).connect(master);
  return { gain: gain.gain, top };
}

function hit({ hz = 0, to = hz, band = 0, length = 0.12, level = 0.3, wait = 0 }) {
  const t = audio.currentTime + wait;
  const gain = audio.createGain();
  gain.gain.setValueAtTime(level, t);
  gain.gain.exponentialRampToValueAtTime(0.001, t + length);
  gain.connect(master);
  let source;
  if (band) {
    source = Object.assign(audio.createBufferSource(), { buffer: loops.noise });
    const filter = Object.assign(audio.createBiquadFilter(), { type: 'bandpass' });
    filter.frequency.value = band;
    source.connect(filter).connect(gain);
  } else {
    source = Object.assign(audio.createOscillator(), { type: 'triangle' });
    source.frequency.setValueAtTime(hz, t);
    source.frequency.exponentialRampToValueAtTime(to, t + length);
    source.connect(gain);
  }
  source.start(t);
  source.stop(t + length);
}

const hits = {
  gather: [{ band: 900, length: 0.09, level: 0.7 }, { hz: 170, to: 90, length: 0.1, level: 0.35 }],
  place: [{ hz: 150, to: 70, length: 0.14, level: 0.5 }, { band: 2400, length: 0.05, level: 0.3 }],
  craft: [{ band: 3200, length: 0.06, level: 0.4 }, { hz: 520, to: 500, length: 0.2, level: 0.2, wait: 0.07 }],
  no: [{ hz: 130, to: 100, length: 0.12, level: 0.25 }],
  goal: [392, 494, 587, 784].map((hz, k) => ({ hz, length: 0.5, level: 0.28, wait: k * 0.13 })),
};

function playSound(name, level) {
  if (!audio) return;
  if (loops[name]?.gain) loops[name].gain.setTargetAtTime(level * loops[name].top, audio.currentTime, 0.15);
  else hits[name]?.forEach(hit);
}

function toggleMute() {
  muted = !muted;
  if (audio) master.gain.setTargetAtTime(muted ? 0 : 0.5, audio.currentTime, 0.03);
}
