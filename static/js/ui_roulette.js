// Ruleta Anti-Procrastinación ("¿Por dónde empiezo?") + Mini-Sprint 10 min con Doble Recompensa
import { api } from './api.js';
import { playNotificationChime, playSfx } from './audio.js';
import { burstConfetti, celebrateRewardResult } from './fx.js';
import { lofiMixer } from './lofi_mixer.js';
import { renderPetSvg } from './lofi_pet.js';
import { closeModal, esc, openModal, showToast, state } from './state.js';

const WHEEL_COLORS = ['#E15B44', '#7C3AED', '#2A8C6B', '#D97706', '#C026D3', '#EA580C', '#0F766E', '#DB2777'];

const FALLBACK_MICRO_ACTIONS = [
  { id: null, title: 'Repasar 5 tarjetas de memoria', course: 'Estudio exprés' },
  { id: null, title: 'Ordenar tus apuntes de hoy', course: 'Organización' },
  { id: null, title: 'Leer 3 páginas de tu próxima clase', course: 'Calentamiento' },
  { id: null, title: 'Hacer 1 ejercicio rápido sin distracciones', course: 'Práctica' },
  { id: null, title: 'Planear tu próximo parcial en el horario', course: 'Estrategia' },
  { id: null, title: 'Completar la Palabra del Campus', course: 'Reto diario' },
];

export function openProcrastinationRoulette(app) {
  const pending = (state.tasks || [])
    .filter((t) => t.status !== 'done')
    .slice(0, 8)
    .map((t) => ({ id: t.id, title: t.title, course: t.course_name || 'Tarea pendiente' }));

  const items = pending.length >= 2 ? pending : FALLBACK_MICRO_ACTIONS;
  let angle = 0;
  let spinning = false;
  let chosen = null;

  const body = openModal(
    '🎯 Ruleta Anti-Procrastinación',
    `
    <div class="roulette-shell">
      <p class="text-sm muted" style="text-align:center;max-width:440px">
        ¿Bloqueado sin saber por dónde arrancar? Gira la ruleta, toma una micro-acción de <strong>10 minutos</strong> y gana <strong>Doble XP y Monedas ⚡</strong>.
      </p>

      <div class="roulette-wheel-wrap">
        <div class="roulette-pointer" aria-hidden="true">▼</div>
        <canvas id="roulette-canvas" width="310" height="310"></canvas>
      </div>

      <div id="roulette-result-box" class="roulette-result-box">
        <button class="btn btn-vermilion" id="btn-spin-roulette" type="button" style="padding:11px 24px">
          🎲 ¡Girar la ruleta!
        </button>
      </div>
    </div>
    `
  );

  const canvas = body.querySelector('#roulette-canvas');
  const ctx = canvas.getContext('2d');
  const resultBox = body.querySelector('#roulette-result-box');

  const drawWheel = (rot) => {
    const w = canvas.width;
    const h = canvas.height;
    const cx = w / 2;
    const cy = h / 2;
    const r = cx - 10;
    const n = items.length;
    const arc = (Math.PI * 2) / n;

    ctx.clearRect(0, 0, w, h);

    // Outer cozy ring
    ctx.beginPath();
    ctx.arc(cx, cy, r + 5, 0, Math.PI * 2);
    ctx.fillStyle = '#F3E8DC';
    ctx.fill();

    for (let i = 0; i < n; i++) {
      const start = rot + i * arc;
      const end = start + arc;

      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, r, start, end);
      ctx.closePath();
      ctx.fillStyle = WHEEL_COLORS[i % WHEEL_COLORS.length];
      ctx.fill();
      ctx.strokeStyle = '#FFFDFA';
      ctx.lineWidth = 2.5;
      ctx.stroke();

      // Label
      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(start + arc / 2);
      ctx.textAlign = 'right';
      ctx.fillStyle = '#FFFDFA';
      ctx.font = '600 11.5px "Plus Jakarta Sans", sans-serif';
      const raw = items[i].title;
      const label = raw.length > 19 ? raw.slice(0, 18) + '…' : raw;
      ctx.fillText(label, r - 14, 4);
      ctx.restore();
    }

    // Center hub
    ctx.beginPath();
    ctx.arc(cx, cy, 24, 0, Math.PI * 2);
    ctx.fillStyle = '#FFFDFA';
    ctx.fill();
    ctx.strokeStyle = '#4A3228';
    ctx.lineWidth = 2.5;
    ctx.stroke();

    ctx.fillStyle = '#271E1B';
    ctx.font = '700 14px sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText('🎯', cx, cy + 5);
  };

  drawWheel(angle);

  const spin = () => {
    if (spinning) return;
    spinning = true;
    const extraSpins = 5 + Math.random() * 3;
    const targetOffset = Math.random() * Math.PI * 2;
    const startAngle = angle;
    const finalAngle = startAngle + extraSpins * Math.PI * 2 + targetOffset;
    const dur = 3100;
    const startTs = performance.now();
    let lastSlice = -1;

    const frame = (now) => {
      const t = Math.min(1, (now - startTs) / dur);
      // Cubic ease out
      const eased = 1 - Math.pow(1 - t, 3);
      angle = startAngle + (finalAngle - startAngle) * eased;
      drawWheel(angle);

      const n = items.length;
      const arc = (Math.PI * 2) / n;
      // Top pointer is at -Math.PI / 2 (or 1.5 * Math.PI)
      const norm = ((Math.PI * 1.5 - (angle % (Math.PI * 2))) + Math.PI * 4) % (Math.PI * 2);
      const sliceIdx = Math.floor(norm / arc) % n;
      if (sliceIdx !== lastSlice) {
        lastSlice = sliceIdx;
        playSfx('tick');
      }

      if (t < 1) {
        requestAnimationFrame(frame);
      } else {
        spinning = false;
        chosen = items[sliceIdx];
        playSfx('combo');
        burstConfetti({ count: 44 });
        renderChosenAction(resultBox, chosen, app, spin);
      }
    };
    requestAnimationFrame(frame);
  };

  body.querySelector('#btn-spin-roulette')?.addEventListener('click', spin);
}

function renderChosenAction(resultBox, chosen, app, onRespin) {
  resultBox.innerHTML = `
    <div class="roulette-winner-card">
      <span class="tag tag-ochre">⚡ Elegida por la ruleta · Doble recompensa</span>
      <h3 style="margin-top:6px;font-size:1.1rem">${esc(chosen.title)}</h3>
      <p class="text-xs muted">${esc(chosen.course)} · Solo 10 minutos para romper la inercia</p>
      <div class="row-gap" style="justify-content:center;flex-wrap:wrap;margin-top:10px">
        <button class="btn btn-primary" id="btn-launch-mini-sprint" type="button">🚀 Arrancar Mini-Sprint 10m (2x)</button>
        <button class="btn btn-sm" id="btn-respin-roulette" type="button">Girar otra vez</button>
      </div>
    </div>
  `;

  resultBox.querySelector('#btn-respin-roulette')?.addEventListener('click', () => {
    resultBox.innerHTML = `<span class="text-xs muted">Girando…</span>`;
    onRespin();
  });

  resultBox.querySelector('#btn-launch-mini-sprint')?.addEventListener('click', () => {
    openMiniSprintModal(chosen, app);
  });
}

function openMiniSprintModal(chosen, app) {
  const gp = state.gamification?.profile;
  let remaining = 10 * 60;
  let elapsed = 0;
  let running = true;
  let finished = false;

  if (!lofiMixer.playing) {
    lofiMixer.start();
  }

  const body = openModal(
    '⚡ Mini-Sprint de 10 minutos (2x)',
    `
    <div class="stack-md" style="align-items:center;text-align:center">
      ${renderPetSvg(gp?.equipped_pet || 'gato', gp?.equipped_accessory || 'none', 'studying', 96)}
      <div>
        <span class="tag tag-ochre">Doble XP y Monedas al terminar</span>
        <h3 style="margin-top:6px">${esc(chosen.title)}</h3>
        <p class="text-xs muted">${esc(chosen.course)} · Música Lofi activada</p>
      </div>
      <div class="mono" id="msprint-digits" style="font-size:3rem;font-weight:700;letter-spacing:-0.03em;color:var(--vermilion)">10:00</div>
      <div class="row-gap" style="justify-content:center;flex-wrap:wrap">
        <button class="btn btn-sm" id="msprint-pause" type="button">Pausar</button>
        <button class="btn btn-sage" id="msprint-done" type="button">✓ ¡Lo completé! Reclamar 2x</button>
      </div>
    </div>
    `
  );

  const completeSprint = async () => {
    if (finished) return;
    finished = true;
    clearInterval(timer);
    playNotificationChime();
    burstConfetti({ count: 64 });
    try {
      // Log study session + double reward roulette bonus
      const mins = Math.max(5, Math.round(Math.max(600 - remaining, 300) / 60));
      const res = await api.recordGamificationActivity({
        action: 'sprint_roulette',
        minutes: mins,
        double_reward: true,
      });
      state.gamification = res.overview;
      celebrateRewardResult(res);
      showToast(`¡Mini-Sprint logrado! +${res.delta_xp} XP · +${res.delta_coins} 🪙`, 'success');
      closeModal();
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  };

  const timer = setInterval(() => {
    if (!running || finished) return;
    // Stop cleanly if user closed modal
    if (!document.getElementById('msprint-digits')) {
      clearInterval(timer);
      return;
    }
    remaining -= 1;
    elapsed += 1;
    const mm = String(Math.floor(Math.max(0, remaining) / 60)).padStart(2, '0');
    const ss = String(Math.max(0, remaining) % 60).padStart(2, '0');
    const el = document.getElementById('msprint-digits');
    if (el) el.textContent = `${mm}:${ss}`;
    if (remaining <= 0) {
      completeSprint();
    }
  }, 1000);

  body.querySelector('#msprint-pause')?.addEventListener('click', (e) => {
    running = !running;
    e.target.textContent = running ? 'Pausar' : 'Reanudar';
  });
  body.querySelector('#msprint-done')?.addEventListener('click', () => {
    if (elapsed < 3) {
      showToast('Dale al menos unos segundos de arranque antes de reclamar 😉');
      return;
    }
    completeSprint();
  });
}
