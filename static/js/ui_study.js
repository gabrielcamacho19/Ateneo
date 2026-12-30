import { api } from './api.js';
import { playNotificationChime, playSfx } from './audio.js';
import { burstConfetti } from './fx.js';
import { bindFullLofiMixerEvents, lofiMixer, renderFullLofiMixerHtml } from './lofi_mixer.js';
import { PET_META, SCENE_META, getPetSpeech, renderPetSvg } from './lofi_pet.js';
import {
  closeModal,
  esc,
  formatMinutesToDuration,
  openModal,
  renderMarkdownLite,
  showToast,
  state,
} from './state.js';

let immersiveOpen = false;

const pomo = {
  mode: 'pomodoro', // pomodoro (25) | deep_work (50) | break (5)
  totalSeconds: 25 * 60,
  remaining: 25 * 60,
  running: false,
  intervalId: null,
  courseId: '',
};

let selectedNoteId = null;
let noteSearchQuery = '';
let cardFlipped = false;
let cardKeyHandler = null;

function syncSidebarPomoPill(app) {
  const pill = document.getElementById('sidebar-pomo-pill');
  if (!pill) return;
  if (!pomo.running) {
    pill.classList.add('hidden');
    return;
  }
  const mm = String(Math.floor(Math.max(0, pomo.remaining) / 60)).padStart(2, '0');
  const ss = String(Math.max(0, pomo.remaining) % 60).padStart(2, '0');
  const course = (state.courses || []).find((c) => c.id === pomo.courseId);
  pill.classList.remove('hidden');
  pill.innerHTML = `
    <div class="row-between">
      <div>
        <div class="row-gap" style="gap:6px">
          <span class="eq-bars" aria-hidden="true"><span></span><span></span><span></span></span>
          <span class="mono text-xs" style="color:var(--sage);font-weight:700">ENFOQUE ACTIVO</span>
        </div>
        <div class="text-xs muted" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:130px;margin-top:2px">${esc(course?.name || 'Sesión Pomodoro')}</div>
      </div>
      <strong class="mono" style="font-size:1.05rem">${mm}:${ss}</strong>
    </div>
  `;
  pill.onclick = () => {
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
  };
}

export function renderStudyView(container, app) {
  if (cardKeyHandler) {
    window.removeEventListener('keydown', cardKeyHandler);
    cardKeyHandler = null;
  }

  const tab = state.studyTab || 'pomodoro';
  const todayStr = state.dashboard?.local_date || new Date().toISOString().slice(0, 10);
  const dueCards = (state.flashcards || []).filter((c) => c.next_review <= todayStr);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Espacio de Estudio Lofi · Pomodoro · Apuntes · Tarjetas de Memoria</span>
        <h1>Estudia con calma, música y foco real</h1>
      </div>
      <div class="page-actions">
        <div class="tabs-bar">
          <button class="tab-btn ${tab === 'pomodoro' ? 'active' : ''}" data-stab="pomodoro" type="button">Pomodoro</button>
          <button class="tab-btn ${tab === 'notes' ? 'active' : ''}" data-stab="notes" type="button">Apuntes (${(state.notes || []).length})</button>
          <button class="tab-btn ${tab === 'flashcards' ? 'active' : ''}" data-stab="flashcards" type="button">Tarjetas (${dueCards.length} hoy)</button>
        </div>
        <button class="btn btn-sm btn-vermilion" id="btn-open-immersive-top" type="button">🎧 Rincón Lofi</button>
        <button class="btn btn-sm" id="btn-study-live-room" type="button">Estudiar con amigos →</button>
      </div>
    </div>

    <div id="study-tab-body"></div>
  `;

  container.querySelector('#btn-open-immersive-top')?.addEventListener('click', () => {
    openImmersiveLofiRoom(app);
  });
  container.querySelector('#btn-study-live-room')?.addEventListener('click', () => {
    state.socialTab = 'salas';
    app.navigate('amigos');
  });

  container.querySelectorAll('[data-stab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.studyTab = btn.dataset.stab;
      cardFlipped = false;
      renderStudyView(container, app);
    });
  });

  const body = container.querySelector('#study-tab-body');
  if (tab === 'pomodoro') renderPomodoroPane(body, app);
  else if (tab === 'notes') renderNotesPane(body, app);
  else renderFlashcardsPane(body, dueCards, app);
}

function renderPomodoroPane(body, app) {
  const courses = state.courses || [];
  const sessions = state.studySessions || [];
  const gp = state.gamification?.profile;
  const petId = gp?.equipped_pet || 'gato';
  const petAcc = gp?.equipped_accessory || 'none';
  const petMood = pomo.running ? (pomo.mode === 'break' ? 'sleeping' : 'studying') : 'idle';
  const firstName = state.social?.profile?.name?.split(' ')[0] || '';
  const petLine = getPetSpeech(petMood, gp?.streak_days || 0, firstName);

  const pct = Math.max(0, Math.min(1, 1 - pomo.remaining / pomo.totalSeconds));
  const radius = 98;
  const circ = 2 * Math.PI * radius;
  const dashOffset = circ * (1 - pct);
  const mm = String(Math.floor(pomo.remaining / 60)).padStart(2, '0');
  const ss = String(pomo.remaining % 60).padStart(2, '0');

  body.innerHTML = `
    <div class="pomodoro-layout">
      <section class="surface timer-face">
        <div class="row-between" style="width:100%;flex-wrap:wrap;gap:8px">
          <div class="tabs-bar">
            <button class="tab-btn ${pomo.mode === 'pomodoro' ? 'active' : ''}" data-pmode="pomodoro" type="button">Pomodoro 25m</button>
            <button class="tab-btn ${pomo.mode === 'deep_work' ? 'active' : ''}" data-pmode="deep_work" type="button">Profundo 50m</button>
            <button class="tab-btn ${pomo.mode === 'break' ? 'active' : ''}" data-pmode="break" type="button">Descanso 5m</button>
          </div>
          <button class="btn btn-sm btn-vermilion" id="pomo-fullscreen-btn" type="button">🖥️ Pantalla completa Lofi</button>
        </div>

        <div class="pomo-pet-stage-row">
          <div class="timer-ring-wrap">
            <svg width="224" height="224" viewBox="0 0 224 224">
              <circle cx="112" cy="112" r="${radius}" fill="none" stroke="var(--surface-subtle)" stroke-width="8"/>
              <circle id="pomo-progress-circle" cx="112" cy="112" r="${radius}" fill="none" stroke="var(--accent)" stroke-width="8" stroke-linecap="round"
                stroke-dasharray="${circ}" stroke-dashoffset="${dashOffset}"/>
            </svg>
            <span class="timer-digits" id="pomo-digits">${mm}:${ss}</span>
          </div>

          <div class="pomo-companion-card">
            ${renderPetSvg(petId, petAcc, petMood, 96)}
            <strong class="text-sm">${esc((PET_META[petId] || PET_META.gato).name)}</strong>
            <p class="text-xs muted" style="text-align:center;max-width:210px">“${esc(petLine)}”</p>
            ${
              pomo.mode === 'break'
                ? `<button class="btn btn-xs btn-sage" id="pomo-arcade-break" type="button">🕹️ 5 min en el Arcade</button>`
                : `<span class="tag tag-ochre text-xs">+XP · +🪙 · +1 Ficha x2</span>`
            }
          </div>
        </div>

        <div class="field" style="width:min(340px,100%)">
          <label for="pomo-course-select">Materia de esta sesión</label>
          <select class="select" id="pomo-course-select">
            <option value="">Estudio general</option>
            ${courses
              .map((c) => `<option value="${esc(c.id)}" ${pomo.courseId === c.id ? 'selected' : ''}>${esc(c.name)}</option>`)
              .join('')}
          </select>
        </div>

        <div class="row-gap" style="flex-wrap:wrap;justify-content:center">
          <button class="btn btn-primary" id="pomo-toggle-btn" type="button">${pomo.running ? 'Pausar' : 'Iniciar sesión'}</button>
          <button class="btn" id="pomo-reset-btn" type="button">Reiniciar</button>
          <button class="btn btn-ghost" id="pomo-log-now-btn" type="button" title="Registrar sesión completada">Registrar sesión</button>
        </div>

        <div style="padding-top:14px;border-top:1px solid var(--border);width:100%">
          ${renderFullLofiMixerHtml()}
        </div>
      </section>

      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <h3>Historial de estudio</h3>
            <p class="text-xs muted">Sesiones registradas por materia</p>
          </div>
          <span class="tag tag-accent">${formatMinutesToDuration(state.dashboard?.weekly_study_minutes || 0)} esta semana</span>
        </div>
        <div class="stack-sm">
          ${
            sessions.length
              ? sessions
                  .slice(0, 10)
                  .map(
                    (s) => `
                <div class="row-between" style="padding:10px 12px;border-radius:9px;background:var(--bg-elevated);border:1px solid var(--border)">
                  <div>
                    <strong class="text-sm">${esc(s.course_name)}</strong>
                    <div class="text-xs muted">${esc(s.mode)} · ${esc(s.completed_at.slice(0, 10))}</div>
                  </div>
                  <span class="mono tag tag-sage">${s.duration_minutes} min</span>
                </div>
              `
                  )
                  .join('')
              : `<p class="text-sm muted">Completa tu primera sesión para ver tus estadísticas de estudio.</p>`
          }
        </div>
        <div style="padding-top:12px;border-top:1px solid var(--border)" class="row-between">
          <span class="text-xs muted">¿Descanso merecido?</span>
          <button class="btn btn-xs" id="pomo-go-arcade-side" type="button">🕹️ Ir al Arcade →</button>
        </div>
      </section>
    </div>
  `;

  body.querySelector('#pomo-fullscreen-btn')?.addEventListener('click', () => openImmersiveLofiRoom(app));
  body.querySelector('#pomo-arcade-break')?.addEventListener('click', () => {
    state.arcadeActiveGame = 'cafe_typing';
    app.navigate('arcade');
  });
  body.querySelector('#pomo-go-arcade-side')?.addEventListener('click', () => {
    state.arcadeActiveGame = null;
    app.navigate('arcade');
  });

  bindFullLofiMixerEvents(body, () => renderPomodoroPane(body, app));

  body.querySelectorAll('[data-pmode]').forEach((btn) => {
    btn.addEventListener('click', () => {
      clearInterval(pomo.intervalId);
      pomo.running = false;
      pomo.mode = btn.dataset.pmode;
      const mins = pomo.mode === 'deep_work' ? 50 : pomo.mode === 'break' ? 5 : 25;
      pomo.totalSeconds = mins * 60;
      pomo.remaining = mins * 60;
      syncSidebarPomoPill(app);
      renderPomodoroPane(body, app);
    });
  });

  body.querySelector('#pomo-course-select').addEventListener('change', (e) => {
    pomo.courseId = e.target.value;
    syncSidebarPomoPill(app);
  });

  body.querySelector('#pomo-toggle-btn').addEventListener('click', () => {
    togglePomodoroRun(app, () => renderPomodoroPane(body, app));
  });

  body.querySelector('#pomo-reset-btn').addEventListener('click', () => {
    clearInterval(pomo.intervalId);
    pomo.running = false;
    pomo.remaining = pomo.totalSeconds;
    syncSidebarPomoPill(app);
    renderPomodoroPane(body, app);
  });

  body.querySelector('#pomo-log-now-btn').addEventListener('click', async () => {
    await logStudySession(app);
  });
}

function togglePomodoroRun(app, onUiUpdate) {
  const circ = 2 * Math.PI * 98;
  if (pomo.running) {
    clearInterval(pomo.intervalId);
    pomo.running = false;
    syncSidebarPomoPill(app);
  } else {
    pomo.running = true;
    playSfx('check');
    syncSidebarPomoPill(app);
    pomo.intervalId = setInterval(async () => {
      pomo.remaining -= 1;
      syncSidebarPomoPill(app);
      const m = String(Math.floor(Math.max(0, pomo.remaining) / 60)).padStart(2, '0');
      const s = String(Math.max(0, pomo.remaining) % 60).padStart(2, '0');
      const digits = document.getElementById('pomo-digits');
      if (digits) digits.textContent = `${m}:${s}`;
      const immDigits = document.getElementById('imm-pomo-digits');
      if (immDigits) immDigits.textContent = `${m}:${s}`;
      const immCoins = document.getElementById('imm-live-coins');
      if (immCoins) {
        const elapsedMins = Math.max(0, (pomo.totalSeconds - pomo.remaining) / 60);
        const est = Math.max(1, Math.floor(elapsedMins * 0.6));
        immCoins.textContent = `+${est} 🪙 acumulando`;
      }
      const circle = document.getElementById('pomo-progress-circle');
      if (circle) {
        const progress = Math.max(0, Math.min(1, 1 - pomo.remaining / pomo.totalSeconds));
        circle.style.strokeDashoffset = String(circ * (1 - progress));
      }
      if (pomo.remaining <= 0) {
        clearInterval(pomo.intervalId);
        pomo.running = false;
        syncSidebarPomoPill(app);
        playNotificationChime();
        if (pomo.mode !== 'break') {
          await logStudySession(app);
        } else {
          showToast('Descanso terminado — ¡listo para volver al foco!', 'success');
        }
        pomo.remaining = pomo.totalSeconds;
        if (immersiveOpen) renderImmersiveOverlay(app);
        if (state.route === 'estudio' && state.studyTab === 'pomodoro') {
          app.renderCurrent();
        }
      }
    }, 1000);
  }
  onUiUpdate?.();
  if (immersiveOpen) renderImmersiveOverlay(app);
}

// =============================================================================
// Fullscreen Immersive Cozy Lofi Focus Room
// =============================================================================
export function openImmersiveLofiRoom(app) {
  immersiveOpen = true;
  if (!lofiMixer.playing) {
    lofiMixer.start();
  }
  const root = document.getElementById('lofi-immersive-root');
  if (!root) return;
  root.classList.remove('hidden');
  renderImmersiveOverlay(app);
}

function closeImmersiveLofiRoom() {
  immersiveOpen = false;
  document.getElementById('lofi-immersive-root')?.classList.add('hidden');
}

function renderImmersiveOverlay(app) {
  const root = document.getElementById('lofi-immersive-root');
  if (!root || !immersiveOpen) return;
  const gp = state.gamification?.profile;
  const sceneId = gp?.equipped_scene || 'sunset_window';
  const scene = SCENE_META[sceneId] || SCENE_META.sunset_window;
  const petId = gp?.equipped_pet || 'gato';
  const petAcc = gp?.equipped_accessory || 'none';
  const mood = pomo.running ? (pomo.mode === 'break' ? 'sleeping' : 'studying') : 'idle';
  const mm = String(Math.floor(Math.max(0, pomo.remaining) / 60)).padStart(2, '0');
  const ss = String(Math.max(0, pomo.remaining) % 60).padStart(2, '0');
  const course = (state.courses || []).find((c) => c.id === pomo.courseId);
  const elapsedMins = Math.max(0, (pomo.totalSeconds - pomo.remaining) / 60);
  const liveCoins = Math.max(1, Math.floor(elapsedMins * 0.6));

  const rainDrops =
    scene.mood === 'rain'
      ? Array.from({ length: 28 }, (_, i) => `<span class="imm-raindrop" style="left:${(i * 3.7) % 100}%;animation-delay:${(i * 0.13) % 1.4}s;animation-duration:${0.75 + (i % 4) * 0.18}s"></span>`).join('')
      : '';
  const stars =
    scene.mood === 'stars' || scene.mood === 'cafe'
      ? Array.from({ length: 26 }, (_, i) => `<span class="imm-star" style="left:${(i * 19.3) % 98}%;top:${(i * 13.7) % 58}%;animation-delay:${(i * 0.27) % 3}s"></span>`).join('')
      : '';

  root.innerHTML = `
    <div class="lofi-immersive-backdrop" style="background:${scene.bg}">
      <div class="imm-particles" aria-hidden="true">${rainDrops}${stars}</div>
      <div class="imm-window-frame" style="background:${scene.windowTint}"></div>

      <div class="imm-content">
        <div class="row-between" style="width:100%">
          <div class="row-gap" style="gap:10px;flex-wrap:wrap">
            <span class="imm-pill">🎧 Rincón Lofi · ${esc(scene.name)}</span>
            <span class="imm-pill mono" id="imm-live-coins">+${liveCoins} 🪙 acumulando</span>
            <span class="imm-pill">🔥 Racha ${gp?.streak_days ?? 0}d</span>
          </div>
          <button class="imm-close-btn" id="imm-close-btn" type="button">✕ Salir</button>
        </div>

        <div class="imm-center-stage">
          <div class="imm-pet-halo">
            ${renderPetSvg(petId, petAcc, mood, 134)}
          </div>
          <div class="imm-course-label">${esc(course?.name || 'Sesión de Enfoque Profundo')}</div>
          <div class="imm-digits mono" id="imm-pomo-digits">${mm}:${ss}</div>
          <p class="imm-speech">“${esc(getPetSpeech(mood, gp?.streak_days || 0, ''))}”</p>

          <div class="row-gap" style="justify-content:center;flex-wrap:wrap;margin-top:8px">
            <button class="btn btn-vermilion" id="imm-toggle-pomo" type="button" style="padding:11px 26px">
              ${pomo.running ? '⏸ Pausar enfoque' : '▶ Iniciar enfoque'}
            </button>
            <button class="imm-ghost-btn" id="imm-toggle-music" type="button">
              ${lofiMixer.playing ? '🔊 Música Lofi ON' : '🔇 Encender Lofi'}
            </button>
            <button class="imm-ghost-btn" id="imm-cycle-preset" type="button">
              ↻ ${esc(lofiMixer.getCurrentPreset().icon)} ${esc(lofiMixer.getCurrentPreset().name)}
            </button>
            <button class="imm-ghost-btn" id="imm-go-arcade" type="button">🕹️ Descanso Arcade</button>
          </div>
        </div>

        <div class="imm-bottom-bar">
          <span style="font-size:0.78rem;opacity:0.85">Tip: desbloquea más escenas Lofi (lluvia, cafetería, librería, balcón) en la Tienda Lofi.</span>
        </div>
      </div>
    </div>
  `;

  root.querySelector('#imm-close-btn')?.addEventListener('click', closeImmersiveLofiRoom);
  root.querySelector('#imm-toggle-pomo')?.addEventListener('click', () => {
    togglePomodoroRun(app, () => {
      if (state.route === 'estudio' && state.studyTab === 'pomodoro') {
        app.renderCurrent();
      }
    });
  });
  root.querySelector('#imm-toggle-music')?.addEventListener('click', () => {
    lofiMixer.toggle();
    renderImmersiveOverlay(app);
  });
  root.querySelector('#imm-cycle-preset')?.addEventListener('click', () => {
    lofiMixer.cyclePreset();
    renderImmersiveOverlay(app);
  });
  root.querySelector('#imm-go-arcade')?.addEventListener('click', () => {
    closeImmersiveLofiRoom();
    state.arcadeActiveGame = 'cafe_typing';
    app.navigate('arcade');
  });
}

async function logStudySession(app) {
  const course = (state.courses || []).find((c) => c.id === pomo.courseId);
  const mins = Math.max(1, Math.round(pomo.totalSeconds / 60));
  try {
    await api.createStudySession({
      course_id: course ? course.id : null,
      course_name: course ? course.name : 'Estudio general',
      mode: pomo.mode,
      duration_minutes: mins,
    });
    playSfx('win');
    burstConfetti({ count: 52 });
    const estCoins = Math.max(12, Math.floor(mins / 2));
    showToast(`¡Sesión completada (${mins} min)! +${estCoins} 🪙 · +1 Ficha Bonus x2 para el Arcade 🎉`, 'success');
    await app.refreshAll();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderNotesPane(body, app) {
  const allNotes = state.notes || [];
  const q = noteSearchQuery.trim().toLowerCase();
  const notes = allNotes.filter(
    (n) =>
      !q ||
      n.title.toLowerCase().includes(q) ||
      n.content.toLowerCase().includes(q) ||
      n.course_name.toLowerCase().includes(q)
  );
  const courses = state.courses || [];
  if (!selectedNoteId && notes.length) selectedNoteId = notes[0].id;
  const active = allNotes.find((n) => n.id === selectedNoteId) || null;

  body.innerHTML = `
    <div class="notes-layout">
      <aside class="surface stack-sm">
        <div class="row-between">
          <h3>Tus apuntes</h3>
          <button class="btn btn-xs btn-primary" id="btn-new-note" type="button">+ Nuevo</button>
        </div>
        <input class="input" id="note-search-inp" placeholder="Buscar apunte…" value="${esc(noteSearchQuery)}" style="padding:6px 10px;font-size:0.83rem">
        <div class="stack-sm">
          ${
            notes.length
              ? notes
                  .map(
                    (n) => `
                <button
                  class="sample-btn"
                  data-select-note="${esc(n.id)}"
                  style="border-color:${n.id === selectedNoteId ? 'var(--accent)' : 'var(--border)'};background:${n.id === selectedNoteId ? 'var(--accent-soft)' : 'var(--surface)'}"
                  type="button"
                >
                  <div style="font-weight:600;color:var(--ink)">${n.pinned ? '📌 ' : ''}${esc(n.title)}</div>
                  <div class="text-xs muted">${esc(n.course_name)}</div>
                </button>
              `
                  )
                  .join('')
              : `<p class="text-xs muted">Sin apuntes coincidentes.</p>`
          }
        </div>
      </aside>

      <section class="surface stack-md">
        <form id="note-editor-form" class="stack-md">
          <div class="form-grid">
            <div class="field">
              <label for="note-title">Título del apunte</label>
              <input class="input" id="note-title" required value="${esc(active?.title || '')}" placeholder="ej. Formulario de Derivadas">
            </div>
            <div class="field">
              <label for="note-course">Materia</label>
              <select class="select" id="note-course">
                <option value="">General</option>
                ${courses
                  .map(
                    (c) => `<option value="${esc(c.id)}" ${active?.course_id === c.id ? 'selected' : ''}>${esc(c.name)}</option>`
                  )
                  .join('')}
              </select>
            </div>
          </div>

          <div class="row-between">
            <div class="row-gap">
              <button class="btn btn-xs" data-md-ins="## " type="button">H2</button>
              <button class="btn btn-xs" data-md-ins="**texto**" type="button"><strong>B</strong></button>
              <button class="btn btn-xs" data-md-ins="- " type="button">• Lista</button>
              <button class="btn btn-xs mono" data-md-ins="\`fórmula\`" type="button">f(x)</button>
            </div>
            <label class="row-gap text-xs" style="cursor:pointer">
              <input type="checkbox" id="note-pinned" ${active?.pinned ? 'checked' : ''}>
              <span>Fijar apunte 📌</span>
            </label>
          </div>

          <div class="field">
            <textarea class="textarea mono" id="note-content" rows="9" placeholder="## Concepto clave&#10;- Definición y ejemplos...">${esc(active?.content || '')}</textarea>
          </div>
          <div class="row-between">
            <div class="row-gap">
              ${active ? `<button class="btn btn-xs btn-danger-ghost" id="btn-del-note" type="button">Eliminar</button>` : ''}
              ${active ? `<button class="btn btn-xs" id="btn-note-to-card" type="button">+ Crear Flashcard</button>` : ''}
              ${active ? `<button class="btn btn-xs" id="btn-share-note-pack" type="button">Compartir con amigo</button>` : ''}
            </div>
            <button class="btn btn-primary" type="submit">Guardar apunte</button>
          </div>
        </form>

        ${
          active
            ? `<div style="border-top:1px solid var(--border);padding-top:14px">
                 <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Vista previa limpia</span>
                 <div style="margin-top:8px">${renderMarkdownLite(active.content)}</div>
               </div>`
            : ''
        }
      </section>
    </div>
  `;

  body.querySelector('#note-search-inp')?.addEventListener('input', (e) => {
    noteSearchQuery = e.target.value;
    renderNotesPane(body, app);
    const inp = body.querySelector('#note-search-inp');
    if (inp) {
      inp.focus();
      inp.setSelectionRange(inp.value.length, inp.value.length);
    }
  });

  body.querySelectorAll('[data-md-ins]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const ta = body.querySelector('#note-content');
      const snippet = btn.dataset.mdIns;
      const start = ta.selectionStart;
      ta.value = ta.value.slice(0, start) + snippet + ta.value.slice(ta.selectionEnd);
      ta.focus();
    });
  });

  body.querySelector('#btn-new-note').addEventListener('click', () => {
    selectedNoteId = '__new__';
    renderNotesPane(body, app);
  });

  body.querySelectorAll('[data-select-note]').forEach((btn) => {
    btn.addEventListener('click', () => {
      selectedNoteId = btn.dataset.selectNote;
      renderNotesPane(body, app);
    });
  });

  body.querySelector('#btn-del-note')?.addEventListener('click', async () => {
    if (!active) return;
    await api.deleteNote(active.id);
    selectedNoteId = null;
    showToast('Apunte eliminado');
    await app.refreshAll();
  });

  body.querySelector('#btn-note-to-card')?.addEventListener('click', () => {
    if (!active) return;
    openNewFlashcardModal(app, {
      course_id: active.course_id,
      front: `Resume los puntos clave de: ${active.title}`,
      back: active.content.slice(0, 260),
    });
  });

  body.querySelector('#btn-share-note-pack')?.addEventListener('click', async () => {
    if (!active) return;
    try {
      const res = await api.exportStudyPack({
        title: active.title,
        course_name: active.course_name,
        note_ids: [active.id],
        flashcard_ids: [],
      });
      await navigator.clipboard.writeText(res.token).catch(() => {});
      showToast('Código ATENEOPACK1 del apunte copiado — compártelo con tus amigos', 'success');
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelector('#note-editor-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const cid = body.querySelector('#note-course').value || null;
    const course = courses.find((c) => c.id === cid);
    try {
      const saved = await api.upsertNote({
        id: active ? active.id : null,
        course_id: cid,
        course_name: course ? course.name : 'General',
        title: body.querySelector('#note-title').value.trim(),
        content: body.querySelector('#note-content').value,
        pinned: body.querySelector('#note-pinned').checked,
      });
      selectedNoteId = saved.id;
      showToast('Apunte guardado', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function renderFlashcardsPane(body, dueCards, app) {
  const allCards = state.flashcards || [];
  const current = dueCards[0] || null;

  body.innerHTML = `
    <div class="flashcard-stage">
      <div class="row-between">
        <div>
          <h3>Repaso inteligente de tarjetas</h3>
          <p class="text-sm muted">${dueCards.length} tarjeta(s) pendiente(s) hoy · ${allCards.length} en total · Atajos: <kbd>Espacio</kbd> voltear, <kbd>1–4</kbd> calificar</p>
        </div>
        <button class="btn btn-primary btn-sm" id="btn-new-flashcard" type="button">+ Nueva tarjeta</button>
      </div>

      ${
        current
          ? `
        <div class="flashcard-3d-scene" id="flashcard-flip-area">
          <div class="flashcard-3d-inner ${cardFlipped ? 'is-flipped' : ''}" id="flashcard-3d-inner">
            <div class="flashcard-face flashcard-face-front">
              <span class="tag tag-accent">${esc(current.course_name)} · Repetición #${current.repetitions + 1} · Facilidad ${current.ease_factor.toFixed(2)}</span>
              <div class="flashcard-text">${esc(current.front)}</div>
              <span class="text-xs muted">Haz clic o presiona <kbd>Espacio</kbd> para girar en 3D</span>
            </div>
            <div class="flashcard-face flashcard-face-back">
              <span class="tag tag-sage">✓ Respuesta · ${esc(current.course_name)}</span>
              <div class="flashcard-text">${esc(current.back)}</div>
              <span class="text-xs muted">Evalúa qué tan bien la recordaste abajo</span>
            </div>
          </div>
        </div>

        <div id="fc-actions-slot">
          ${
            cardFlipped
              ? `
            <div class="sm2-actions">
              <button class="btn btn-vermilion" data-sm2-q="1" type="button"><kbd class="kbd-light">1</kbd> Otra vez</button>
              <button class="btn" data-sm2-q="3" type="button"><kbd>2</kbd> Difícil</button>
              <button class="btn btn-primary" data-sm2-q="4" type="button"><kbd class="kbd-light">3</kbd> Bien</button>
              <button class="btn btn-sage" data-sm2-q="5" type="button"><kbd class="kbd-light">4</kbd> Fácil</button>
            </div>
          `
              : `<button class="btn btn-primary" id="btn-reveal-card" type="button" style="width:100%">Mostrar respuesta (Espacio)</button>`
          }
        </div>
      `
          : `
        <div class="surface empty-state">
          <h3>¡Sesión de repaso completada!</h3>
          <p class="text-sm muted">Todas tus tarjetas están programadas para su próximo intervalo óptimo de memoria.</p>
          <button class="btn btn-primary" id="btn-new-flashcard-empty" type="button">Crear nueva tarjeta</button>
        </div>
      `
      }

      <!-- Full Deck Manager -->
      <section class="surface stack-sm" style="margin-top:16px">
        <div class="row-between">
          <h3>Mazo completo (${allCards.length})</h3>
          <button class="btn btn-xs" id="btn-share-deck-pack" type="button">Compartir mazo con amigo</button>
        </div>
        <div class="stack-sm">
          ${
            allCards.length
              ? allCards
                  .map(
                    (c) => `
                <div class="row-between" style="padding:10px 12px;border-radius:9px;background:var(--bg-elevated);border:1px solid var(--border)">
                  <div style="min-width:0;flex:1">
                    <div class="text-xs muted">${esc(c.course_name)} · Próximo repaso <span class="mono">${esc(c.next_review)}</span></div>
                    <strong class="text-sm">${esc(c.front)}</strong>
                    <div class="text-xs muted" style="margin-top:2px">${esc(c.back)}</div>
                  </div>
                  <button class="btn btn-xs btn-danger-ghost" data-del-fc="${esc(c.id)}" type="button" title="Eliminar tarjeta">✕</button>
                </div>
              `
                  )
                  .join('')
              : `<p class="text-xs muted">Aún no has creado tarjetas de estudio.</p>`
          }
        </div>
      </section>
    </div>
  `;

  body.querySelector('#btn-new-flashcard')?.addEventListener('click', () => openNewFlashcardModal(app));
  body.querySelector('#btn-new-flashcard-empty')?.addEventListener('click', () => openNewFlashcardModal(app));

  body.querySelector('#btn-share-deck-pack')?.addEventListener('click', async () => {
    try {
      const res = await api.exportStudyPack({
        title: 'Mazo de Tarjetas de Memoria',
        note_ids: [],
        flashcard_ids: allCards.map((c) => c.id),
      });
      await navigator.clipboard.writeText(res.token).catch(() => {});
      showToast('Código ATENEOPACK1 del mazo copiado — pégalo en Amigos → Packs', 'success');
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelectorAll('[data-del-fc]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      await api.deleteFlashcard(btn.dataset.delFc);
      showToast('Tarjeta eliminada');
      await app.refreshAll();
    });
  });

  const submitQuality = async (q) => {
    if (!current) return;
    try {
      const res = await api.reviewFlashcard(current.id, q);
      cardFlipped = false;
      if (q >= 4 && dueCards.length <= 1) burstConfetti({ count: 44 });
      showToast(`Próximo repaso programado para ${res.next_review} (intervalo ${res.interval_days}d)`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  };

  const wireSm2Buttons = () => {
    body.querySelectorAll('[data-sm2-q]').forEach((btn) => {
      btn.addEventListener('click', () => submitQuality(Number(btn.dataset.sm2Q)));
    });
    body.querySelector('#btn-reveal-card')?.addEventListener('click', flip);
  };

  const flip = () => {
    cardFlipped = !cardFlipped;
    const inner = body.querySelector('#flashcard-3d-inner');
    if (inner) {
      inner.classList.toggle('is-flipped', cardFlipped);
    }
    const slot = body.querySelector('#fc-actions-slot');
    if (slot) {
      slot.innerHTML = cardFlipped
        ? `
          <div class="sm2-actions">
            <button class="btn btn-vermilion" data-sm2-q="1" type="button"><kbd class="kbd-light">1</kbd> Otra vez</button>
            <button class="btn" data-sm2-q="3" type="button"><kbd>2</kbd> Difícil</button>
            <button class="btn btn-primary" data-sm2-q="4" type="button"><kbd class="kbd-light">3</kbd> Bien</button>
            <button class="btn btn-sage" data-sm2-q="5" type="button"><kbd class="kbd-light">4</kbd> Fácil</button>
          </div>
        `
        : `<button class="btn btn-primary" id="btn-reveal-card" type="button" style="width:100%">Mostrar respuesta (Espacio)</button>`;
      wireSm2Buttons();
    }
  };

  body.querySelector('#flashcard-flip-area')?.addEventListener('click', flip);
  wireSm2Buttons();

  // Keyboard shortcuts for smart review
  if (current) {
    cardKeyHandler = (e) => {
      if (state.route !== 'estudio' || state.studyTab !== 'flashcards') return;
      const tag = document.activeElement?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.code === 'Space') {
        e.preventDefault();
        flip();
      } else if (cardFlipped) {
        const map = { '1': 1, '2': 3, '3': 4, '4': 5 };
        if (map[e.key]) {
          e.preventDefault();
          submitQuality(map[e.key]);
        }
      }
    };
    window.addEventListener('keydown', cardKeyHandler);
  }
}

function openNewFlashcardModal(app, prefill = {}) {
  const courses = state.courses || [];
  const body = openModal(
    'Nueva tarjeta de memoria',
    `
    <form id="fc-form" class="stack-md">
      <div class="field">
        <label for="fc-course">Materia</label>
        <select class="select" id="fc-course">
          <option value="">General</option>
          ${courses.map((c) => `<option value="${esc(c.id)}" ${prefill.course_id === c.id ? 'selected' : ''}>${esc(c.name)}</option>`).join('')}
        </select>
      </div>
      <div class="field">
        <label for="fc-front">Pregunta / Concepto (Anverso)</label>
        <textarea class="textarea" id="fc-front" required rows="2" placeholder="ej. ¿Cuál es la derivada de arctan(x)?">${esc(prefill.front || '')}</textarea>
      </div>
      <div class="field">
        <label for="fc-back">Respuesta / Explicación (Reverso)</label>
        <textarea class="textarea" id="fc-back" required rows="3" placeholder="ej. 1 / (1 + x²)">${esc(prefill.back || '')}</textarea>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-fc">Cancelar</button>
          <button class="btn btn-primary" type="submit">Crear tarjeta</button>
        </div>
      </div>
    </form>
    `
  );
  body.querySelector('#btn-cancel-fc').addEventListener('click', closeModal);
  body.querySelector('#fc-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const cid = body.querySelector('#fc-course').value || null;
    const course = courses.find((c) => c.id === cid);
    try {
      await api.createFlashcard({
        course_id: cid,
        course_name: course ? course.name : 'General',
        front: body.querySelector('#fc-front').value.trim(),
        back: body.querySelector('#fc-back').value.trim(),
      });
      closeModal();
      showToast('Tarjeta creada', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
