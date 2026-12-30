// Cozy Lofi Multi-Layer Synthesizer & Mixer (Web Audio API)
// Generative warm electric piano chords + rain + cafe/library + vinyl crackle + soft keys

const PRESETS = [
  {
    id: 'rain_lofi',
    name: 'Lluvia Lofi',
    icon: '🌧️',
    layers: { chords: 0.48, rain: 0.52, cafe: 0.12, vinyl: 0.28, keys: 0.0 },
  },
  {
    id: 'sunset_cafe',
    name: 'Cafetería Atardecer',
    icon: '☕',
    layers: { chords: 0.44, rain: 0.0, cafe: 0.55, vinyl: 0.24, keys: 0.22 },
  },
  {
    id: 'night_library',
    name: 'Noche de Biblioteca',
    icon: '📚',
    layers: { chords: 0.26, rain: 0.22, cafe: 0.35, vinyl: 0.18, keys: 0.38 },
  },
  {
    id: 'zen_chords',
    name: 'Acordes Zen',
    icon: '🎹',
    layers: { chords: 0.65, rain: 0.0, cafe: 0.0, vinyl: 0.32, keys: 0.0 },
  },
];

// Warm jazz-lofi chord progressions (Hz)
const PROGRESSIONS = [
  [
    [174.61, 220.0, 261.63, 329.63], // Fmaj7
    [164.81, 196.0, 246.94, 293.66], // Em7
    [146.83, 174.61, 220.0, 261.63, 329.63], // Dm9
    [130.81, 164.81, 196.0, 246.94, 293.66], // Cmaj9
  ],
  [
    [220.0, 261.63, 329.63, 392.0], // Am7
    [174.61, 220.0, 261.63, 329.63], // Fmaj7
    [196.0, 246.94, 293.66, 349.23], // G7sus
    [164.81, 196.0, 246.94, 329.63], // Em7
  ],
];

const LAYER_META = [
  { key: 'chords', label: 'Acordes Lofi', icon: '🎹' },
  { key: 'rain', label: 'Lluvia en ventana', icon: '🌧️' },
  { key: 'cafe', label: 'Cafetería / Biblioteca', icon: '☕' },
  { key: 'vinyl', label: 'Textura vinilo', icon: '💿' },
  { key: 'keys', label: 'Teclas suaves', icon: '⌨️' },
];

class CozyLofiMixer {
  constructor() {
    this.ctx = null;
    this.masterGain = null;
    this.playing = false;
    this.masterVol = 0.65;
    this.presetIdx = 0;
    this.layers = { ...PRESETS[0].layers };
    this.layerGains = {};
    this.nodes = [];
    this.chordTimer = null;
    this.keyTimer = null;
    this.chordStep = 0;
    this.progIdx = 0;
    this.expanded = false;
    this.listeners = new Set();
  }

  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  notify() {
    this.listeners.forEach((fn) => {
      try {
        fn(this);
      } catch {
        // ignore listener errors
      }
    });
  }

  getCurrentPreset() {
    return PRESETS[this.presetIdx] || PRESETS[0];
  }

  getPresets() {
    return PRESETS;
  }

  getLayerMeta() {
    return LAYER_META;
  }

  applyPreset(presetId) {
    const idx = PRESETS.findIndex((p) => p.id === presetId);
    if (idx < 0) return;
    this.presetIdx = idx;
    this.layers = { ...PRESETS[idx].layers };
    this.syncLiveGains();
    if (!this.playing) this.start();
    else this.notify();
  }

  cyclePreset() {
    this.presetIdx = (this.presetIdx + 1) % PRESETS.length;
    this.layers = { ...PRESETS[this.presetIdx].layers };
    this.syncLiveGains();
    if (!this.playing) this.start();
    else this.notify();
  }

  setLayer(key, value) {
    const v = Math.max(0, Math.min(1, Number(value) || 0));
    this.layers[key] = v;
    this.syncLiveGains();
    if (v > 0 && !this.playing) {
      this.start();
    } else {
      this.notify();
    }
  }

  setMasterVolume(value) {
    this.masterVol = Math.max(0.05, Math.min(1, Number(value) || 0.65));
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setTargetAtTime(this.masterVol * 0.42, this.ctx.currentTime, 0.06);
    }
    this.notify();
  }

  toggle() {
    if (this.playing) this.stop();
    else this.start();
  }

  syncLiveGains() {
    if (!this.ctx) return;
    const now = this.ctx.currentTime;
    const map = {
      rain: 0.24,
      cafe: 0.28,
      vinyl: 0.14,
      chords: 0.22,
      keys: 0.16,
    };
    Object.entries(map).forEach(([k, scale]) => {
      const g = this.layerGains[k];
      if (g) {
        g.gain.setTargetAtTime((this.layers[k] || 0) * scale, now, 0.08);
      }
    });
  }

  start() {
    if (this.playing) return;
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      const ctx = new AudioCtx();
      this.ctx = ctx;

      const master = ctx.createGain();
      master.gain.setValueAtTime(0.001, ctx.currentTime);
      master.gain.exponentialRampToValueAtTime(Math.max(0.02, this.masterVol * 0.42), ctx.currentTime + 0.45);
      master.connect(ctx.destination);
      this.masterGain = master;

      // Create per-layer gain buses
      this.layerGains = {};
      for (const m of LAYER_META) {
        const g = ctx.createGain();
        g.gain.value = 0;
        g.connect(master);
        this.layerGains[m.key] = g;
      }

      this.nodes = [];
      this.buildRainLayer(ctx, this.layerGains.rain);
      this.buildCafeLayer(ctx, this.layerGains.cafe);
      this.buildVinylLayer(ctx, this.layerGains.vinyl);

      this.playing = true;
      this.syncLiveGains();

      // Generative warm chords scheduler
      this.playWarmChord();
      this.chordTimer = setInterval(() => this.playWarmChord(), 3600);

      // Soft mechanical key clicks scheduler
      this.keyTimer = setInterval(() => this.triggerSoftKey(), 340);

      this.notify();
    } catch {
      this.playing = false;
      this.notify();
    }
  }

  stop() {
    if (!this.playing && !this.ctx) return;
    clearInterval(this.chordTimer);
    clearInterval(this.keyTimer);
    this.chordTimer = null;
    this.keyTimer = null;
    for (const n of this.nodes) {
      try {
        n.stop?.();
      } catch {}
    }
    this.nodes = [];
    try {
      this.ctx?.close();
    } catch {}
    this.ctx = null;
    this.masterGain = null;
    this.layerGains = {};
    this.playing = false;
    this.notify();
  }

  buildRainLayer(ctx, dest) {
    const len = ctx.sampleRate * 4;
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const d = buf.getChannelData(0);
    let b0 = 0, b1 = 0, b2 = 0;
    for (let i = 0; i < len; i++) {
      const w = Math.random() * 2 - 1;
      b0 = 0.996 * b0 + w * 0.03;
      b1 = 0.985 * b1 + w * 0.034;
      b2 = 0.948 * b2 + w * 0.048;
      // gentle raindrop shimmer
      const drop = Math.random() < 0.0005 ? (Math.random() - 0.5) * 0.45 : 0;
      d[i] = (b0 + b1 + b2 + w * 0.015) * 0.42 + drop;
    }
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;

    const filter = ctx.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.value = 1050;
    filter.Q.value = 0.55;

    src.connect(filter);
    filter.connect(dest);
    src.start();
    this.nodes.push(src);
  }

  buildCafeLayer(ctx, dest) {
    const len = ctx.sampleRate * 4;
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const d = buf.getChannelData(0);
    let last = 0, p0 = 0;
    for (let i = 0; i < len; i++) {
      const w = Math.random() * 2 - 1;
      last = (last + 0.018 * w) / 1.018;
      p0 = 0.992 * p0 + w * 0.025;
      const swell = 0.82 + 0.18 * Math.sin((i / ctx.sampleRate) * 0.55);
      d[i] = (last * 1.85 + p0 * 0.65) * 0.5 * swell;
    }
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;

    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 460;

    src.connect(lp);
    lp.connect(dest);
    src.start();
    this.nodes.push(src);
  }

  buildVinylLayer(ctx, dest) {
    const len = ctx.sampleRate * 3;
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const d = buf.getChannelData(0);
    let hiss = 0;
    for (let i = 0; i < len; i++) {
      const w = Math.random() * 2 - 1;
      hiss = 0.88 * hiss + w * 0.08;
      const crackle = Math.random() < 0.0014 ? (Math.random() * 2 - 1) * 0.85 : 0;
      d[i] = hiss * 0.18 + crackle;
    }
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;

    const hp = ctx.createBiquadFilter();
    hp.type = 'highpass';
    hp.frequency.value = 1400;

    src.connect(hp);
    hp.connect(dest);
    src.start();
    this.nodes.push(src);
  }

  playWarmChord() {
    if (!this.ctx || !this.playing || (this.layers.chords || 0) <= 0.01) return;
    const ctx = this.ctx;
    const dest = this.layerGains.chords;
    if (!dest) return;

    const prog = PROGRESSIONS[this.progIdx % PROGRESSIONS.length];
    const chord = prog[this.chordStep % prog.length];
    this.chordStep += 1;
    if (this.chordStep % 8 === 0) this.progIdx += 1;

    const now = ctx.currentTime;
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.setValueAtTime(1050, now);
    lp.frequency.exponentialRampToValueAtTime(420, now + 3.2);
    lp.connect(dest);

    chord.forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = i === 0 ? 'triangle' : 'sine';
      // subtle analog tape detune
      const wobble = (Math.random() - 0.5) * 1.1;
      osc.frequency.setValueAtTime(freq + wobble, now + i * 0.055);
      gain.gain.setValueAtTime(0.0001, now + i * 0.055);
      gain.gain.exponentialRampToValueAtTime(0.18 / chord.length, now + i * 0.055 + 0.14);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 3.35);

      osc.connect(gain);
      gain.connect(lp);
      osc.start(now + i * 0.055);
      osc.stop(now + 3.45);
    });
  }

  triggerSoftKey() {
    if (!this.ctx || !this.playing || (this.layers.keys || 0) <= 0.02) return;
    if (Math.random() > 0.58) return;
    const ctx = this.ctx;
    const dest = this.layerGains.keys;
    if (!dest) return;

    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = 'triangle';
    const baseFreq = 260 + Math.random() * 190;
    osc.frequency.setValueAtTime(baseFreq, now);
    osc.frequency.exponentialRampToValueAtTime(85, now + 0.028);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.exponentialRampToValueAtTime(0.22, now + 0.004);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.032);
    osc.connect(gain);
    gain.connect(dest);
    osc.start(now);
    osc.stop(now + 0.04);
  }
}

export const lofiMixer = new CozyLofiMixer();

/**
 * Renders the compact Cozy Lofi Mini-Deck in the sidebar (persistent across routes).
 */
export function mountSidebarLofiDeck() {
  const host = document.getElementById('sidebar-lofi-deck');
  if (!host) return;

  const render = () => {
    const preset = lofiMixer.getCurrentPreset();
    const playing = lofiMixer.playing;

    host.innerHTML = `
      <div class="lofi-deck-head">
        <button class="lofi-play-btn ${playing ? 'is-playing' : ''}" id="sb-lofi-toggle" type="button" title="${playing ? 'Pausar ambiente Lofi' : 'Reproducir música Lofi'}">
          ${playing ? '⏸' : '▶'}
        </button>
        <div class="lofi-deck-meta">
          <div class="row-gap" style="gap:5px">
            <span class="lofi-deck-title">${preset.icon} ${preset.name}</span>
            ${playing ? '<span class="eq-bars" aria-hidden="true"><span></span><span></span><span></span></span>' : ''}
          </div>
          <div class="text-xs muted" style="font-size:0.68rem">${playing ? 'Ambiente Lofi activo' : 'Pulsa ▶ para estudiar con beats'}</div>
        </div>
        <button class="icon-circle" id="sb-lofi-next" type="button" title="Cambiar mezcla Lofi" style="width:26px;height:26px;font-size:0.74rem">↻</button>
        <button class="icon-circle" id="sb-lofi-expand" type="button" title="Abrir mezclador de capas" style="width:26px;height:26px;font-size:0.74rem">${lofiMixer.expanded ? '▾' : '🎚'}</button>
      </div>
      ${
        lofiMixer.expanded
          ? `
        <div class="lofi-deck-sliders">
          ${LAYER_META.map(
            (m) => `
            <label class="lofi-slider-row">
              <span>${m.icon} ${m.label}</span>
              <input type="range" min="0" max="1" step="0.02" value="${lofiMixer.layers[m.key] ?? 0}" data-lofi-layer="${m.key}">
            </label>
          `
          ).join('')}
        </div>
      `
          : ''
      }
    `;

    host.querySelector('#sb-lofi-toggle')?.addEventListener('click', () => lofiMixer.toggle());
    host.querySelector('#sb-lofi-next')?.addEventListener('click', () => lofiMixer.cyclePreset());
    host.querySelector('#sb-lofi-expand')?.addEventListener('click', () => {
      lofiMixer.expanded = !lofiMixer.expanded;
      render();
    });
    host.querySelectorAll('[data-lofi-layer]').forEach((inp) => {
      inp.addEventListener('input', (e) => {
        lofiMixer.setLayer(e.target.dataset.lofiLayer, Number(e.target.value));
      });
    });
  };

  render();
  lofiMixer.subscribe(render);
}

/**
 * Renders an inline interactive Lofi Mixer block (for Pomodoro and Fullscreen Focus Room).
 */
export function renderFullLofiMixerHtml() {
  const preset = lofiMixer.getCurrentPreset();
  return `
    <div class="lofi-full-mixer">
      <div class="row-between" style="flex-wrap:wrap;gap:8px;margin-bottom:10px">
        <div class="row-gap" style="gap:8px">
          <button class="btn btn-sm ${lofiMixer.playing ? 'btn-vermilion' : 'btn-primary'}" data-lm-toggle type="button">
            ${lofiMixer.playing ? '⏸ Pausar Lofi' : '▶ Encender Lofi'}
          </button>
          <span class="text-xs muted">Mezcla: <strong>${preset.icon} ${preset.name}</strong></span>
        </div>
        <div class="row-gap" style="gap:5px;flex-wrap:wrap">
          ${PRESETS.map(
            (p) => `<button class="btn btn-xs ${preset.id === p.id && lofiMixer.playing ? 'btn-primary' : ''}" data-lm-preset="${p.id}" type="button">${p.icon} ${p.name}</button>`
          ).join('')}
        </div>
      </div>
      <div class="lofi-layer-grid">
        ${LAYER_META.map(
          (m) => `
          <label class="lofi-layer-card">
            <span class="text-xs">${m.icon} ${m.label}</span>
            <input type="range" min="0" max="1" step="0.02" value="${lofiMixer.layers[m.key] ?? 0}" data-lm-layer="${m.key}">
          </label>
        `
        ).join('')}
      </div>
    </div>
  `;
}

export function bindFullLofiMixerEvents(root, onRerender) {
  root.querySelector('[data-lm-toggle]')?.addEventListener('click', () => {
    lofiMixer.toggle();
    onRerender?.();
  });
  root.querySelectorAll('[data-lm-preset]').forEach((btn) => {
    btn.addEventListener('click', () => {
      lofiMixer.applyPreset(btn.dataset.lmPreset);
      onRerender?.();
    });
  });
  root.querySelectorAll('[data-lm-layer]').forEach((inp) => {
    inp.addEventListener('input', (e) => {
      lofiMixer.setLayer(e.target.dataset.lmLayer, Number(e.target.value));
    });
  });
}
