// Cozy Lofi Motion, Confetti & Reward Celebration Engine for Ateneo
// Respects prefers-reduced-motion

import { playSfx } from './audio.js';

const prefersReducedMotion = () =>
  typeof window !== 'undefined' &&
  window.matchMedia &&
  window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export function applyStaggerEntrance(root) {
  if (!root || prefersReducedMotion()) return;
  const targets = root.querySelectorAll(
    '.page-header, .quick-voice-strip, .now-hero, .metric-tile, .analytics-band > *, .surface, .course-card, .semester-card, .friend-card, .slot-card, .kanban-col, .catalog-card, .profile-strip, .circles-strip, .schedule-toolbar, .arcade-game-card, .shop-item-card, .ach-card'
  );
  targets.forEach((el, idx) => {
    if (el.dataset.staggered) return;
    el.dataset.staggered = '1';
    el.classList.add('anim-enter');
    el.style.setProperty('--stagger-delay', `${Math.min(idx * 34, 340)}ms`);
  });
}

export function animateNumericCounters(root) {
  if (!root) return;
  const els = root.querySelectorAll('[data-count-to]');
  if (prefersReducedMotion()) {
    els.forEach((el) => {
      const target = Number(el.dataset.countTo);
      const decimals = Number(el.dataset.countDecimals || 0);
      const suffix = el.dataset.countSuffix || '';
      if (!Number.isNaN(target)) el.textContent = `${target.toFixed(decimals)}${suffix}`;
    });
    return;
  }

  els.forEach((el) => {
    const target = Number(el.dataset.countTo);
    if (Number.isNaN(target)) return;
    const decimals = Number(el.dataset.countDecimals || 0);
    const suffix = el.dataset.countSuffix || '';
    const dur = 640;
    const start = performance.now();

    const tick = (now) => {
      const p = Math.min(1, (now - start) / dur);
      const eased = p === 1 ? 1 : 1 - Math.pow(2, -10 * p);
      const val = target * eased;
      el.textContent = `${val.toFixed(decimals)}${suffix}`;
      if (p < 1) requestAnimationFrame(tick);
      else el.textContent = `${target.toFixed(decimals)}${suffix}`;
    };
    requestAnimationFrame(tick);
  });
}

export function animateSvgRings(root) {
  if (!root || prefersReducedMotion()) return;
  root.querySelectorAll('[data-ring-target]').forEach((circle) => {
    const circ = Number(circle.dataset.ringCirc || 220);
    const target = Number(circle.dataset.ringTarget || 0);
    circle.style.transition = 'none';
    circle.style.strokeDashoffset = String(circ);
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        circle.style.transition = 'stroke-dashoffset 900ms cubic-bezier(0.22, 1, 0.36, 1)';
        circle.style.strokeDashoffset = String(target);
      });
    });
  });
}

export function initSpotlightTracking() {
  if (prefersReducedMotion()) return;
  let rafId = null;
  let lastEv = null;

  document.addEventListener(
    'pointermove',
    (e) => {
      lastEv = e;
      if (rafId) return;
      rafId = requestAnimationFrame(() => {
        rafId = null;
        if (!lastEv) return;
        const card = lastEv.target?.closest?.(
          '.metric-tile, .now-hero, .semester-card, .course-card, .slot-card, .auth-gate-card, .student-xp-card, .arcade-game-card, .shop-item-card'
        );
        if (!card) return;
        const rect = card.getBoundingClientRect();
        card.style.setProperty('--mx', `${lastEv.clientX - rect.left}px`);
        card.style.setProperty('--my', `${lastEv.clientY - rect.top}px`);
      });
    },
    { passive: true }
  );
}

export function initButtonRipples() {
  if (prefersReducedMotion()) return;
  document.addEventListener('pointerdown', (e) => {
    const btn = e.target?.closest?.('.btn-primary, .btn-vermilion, .btn-sage');
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    const ripple = document.createElement('span');
    ripple.className = 'btn-ripple';
    const size = Math.max(rect.width, rect.height) * 1.4;
    ripple.style.width = `${size}px`;
    ripple.style.height = `${size}px`;
    ripple.style.left = `${e.clientX - rect.left - size / 2}px`;
    ripple.style.top = `${e.clientY - rect.top - size / 2}px`;
    btn.appendChild(ripple);
    setTimeout(() => ripple.remove(), 520);
  });
}

export function burstConfetti({ x = null, y = null, count = 46 } = {}) {
  if (prefersReducedMotion()) return;
  const canvas = document.createElement('canvas');
  canvas.className = 'confetti-canvas';
  canvas.width = window.innerWidth;
  canvas.height = window.innerHeight;
  document.body.appendChild(canvas);

  const ctx = canvas.getContext('2d');
  const cx = x ?? window.innerWidth * 0.5;
  const cy = y ?? window.innerHeight * 0.34;
  // Warm Sunset Lofi celebration palette
  const colors = ['#E15B44', '#7C3AED', '#F59E0B', '#2A8C6B', '#EC4899', '#F97316', '#C026D3'];

  const particles = Array.from({ length: count }, () => {
    const angle = Math.random() * Math.PI * 2;
    const speed = 3.5 + Math.random() * 8.5;
    return {
      x: cx,
      y: cy,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed - 4.2,
      w: 6 + Math.random() * 6,
      h: 4 + Math.random() * 5,
      color: colors[Math.floor(Math.random() * colors.length)],
      rot: Math.random() * Math.PI * 2,
      vrot: (Math.random() - 0.5) * 0.28,
      alpha: 1,
    };
  });

  const start = performance.now();
  const maxDur = 1300;

  function frame(now) {
    const elapsed = now - start;
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    let alive = 0;
    for (const p of particles) {
      p.x += p.vx;
      p.y += p.vy;
      p.vy += 0.24;
      p.vx *= 0.985;
      p.rot += p.vrot;
      p.alpha = Math.max(0, 1 - elapsed / maxDur);
      if (p.alpha <= 0.01) continue;
      alive++;

      ctx.save();
      ctx.globalAlpha = p.alpha;
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rot);
      ctx.fillStyle = p.color;
      ctx.fillRect(-p.w / 2, -p.h / 2, p.w, p.h);
      ctx.restore();
    }

    if (alive > 0 && elapsed < maxDur) {
      requestAnimationFrame(frame);
    } else {
      canvas.remove();
    }
  }
  requestAnimationFrame(frame);
}

/**
 * Displays a golden toast for unlocked achievements or level-ups.
 */
export function showGoldenToast(icon, title, subtitle = '') {
  const stack = document.getElementById('toast-stack');
  if (!stack) return;
  const el = document.createElement('div');
  el.className = 'toast toast-golden';
  el.innerHTML = `
    <div class="row-gap" style="gap:10px">
      <span style="font-size:1.35rem;line-height:1">${icon}</span>
      <div>
        <div style="font-weight:700;font-size:0.88rem">${title}</div>
        ${subtitle ? `<div style="font-size:0.76rem;opacity:0.9">${subtitle}</div>` : ''}
      </div>
    </div>
  `;
  stack.appendChild(el);
  setTimeout(() => {
    el.style.opacity = '0';
    el.style.transform = 'translateY(6px)';
    el.style.transition = 'all 220ms ease';
    setTimeout(() => el.remove(), 240);
  }, 4600);
}

/**
 * Celebrates a backend RewardEventResult with sounds, confetti, and golden toasts.
 */
export function celebrateRewardResult(res) {
  if (!res) return;
  if (res.leveled_up) {
    playSfx('levelup');
    burstConfetti({ count: 72 });
    showGoldenToast(
      '🌟',
      `¡Subiste a Nivel ${res.new_level}!`,
      `${res.new_rank_title} · +35 🪙 bono de nivel`
    );
  } else if (res.streak_milestone_hit) {
    playSfx('chest');
    burstConfetti({ count: 64 });
    showGoldenToast(
      res.streak_milestone_hit.icon || '🔥',
      `¡Hito de racha: ${res.streak_milestone_hit.title}!`,
      `+${res.streak_milestone_hit.reward_coins} 🪙 ganados`
    );
  } else if (res.delta_coins > 0 || res.delta_xp > 0) {
    playSfx('coin');
  }

  for (const ach of res.unlocked_achievements || []) {
    playSfx('chest');
    burstConfetti({ count: 40 });
    showGoldenToast(
      ach.icon || '🏆',
      `Logro desbloqueado: ${ach.title}`,
      `+${ach.reward_coins} 🪙 · Rareza ${ach.rarity}`
    );
  }
}

export function computeStudentRank(gamification, dashboard, analytics) {
  const gp = gamification?.profile;
  if (gp) {
    return {
      xp: gp.xp,
      level: gp.level,
      intoLevel: gp.xp_in_level,
      needed: Math.max(0, gp.xp_for_next_level - gp.xp_in_level),
      progressPct: gp.progress_pct,
      title: gp.equipped_title_label || gp.rank_title,
      coins: gp.coins,
      streak: Math.max(gp.streak_days || 0, analytics?.current_streak_days || 0),
    };
  }
  const studyMins = analytics?.total_study_minutes_84d ?? dashboard?.weekly_study_minutes ?? 0;
  const xp = Math.max(20, Math.round(studyMins * 1.4));
  const level = Math.floor(xp / 180) + 1;
  const intoLevel = xp % 180;
  return {
    xp,
    level,
    intoLevel,
    needed: 180 - intoLevel,
    progressPct: Math.round((intoLevel / 180) * 100),
    title: 'Explorador del Campus',
    coins: 80,
    streak: analytics?.current_streak_days ?? 0,
  };
}

export function enhanceViewMotion(container) {
  applyStaggerEntrance(container);
  animateNumericCounters(container);
  animateSvgRings(container);
}
