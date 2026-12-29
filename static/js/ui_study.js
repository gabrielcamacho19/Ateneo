import { api } from './api.js';
import { AmbientFocusAudio, playNotificationChime } from './audio.js';
import {
  closeModal,
  esc,
  formatMinutesToDuration,
  openModal,
  renderMarkdownLite,
  showToast,
  state,
} from './state.js';

const ambientAudio = new AmbientFocusAudio();

const pomo = {
  mode: 'pomodoro', // pomodoro (25) | deep_work (50) | break (5)
  totalSeconds: 25 * 60,
  remaining: 25 * 60,
  running: false,
  intervalId: null,
  courseId: '',
};

let selectedNoteId = null;
let cardFlipped = false;

export function renderStudyView(container, app) {
  const tab = state.studyTab || 'pomodoro';
  const todayStr = state.dashboard?.local_date || new Date().toISOString().slice(0, 10);
  const dueCards = (state.flashcards || []).filter((c) => c.next_review <= todayStr);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Espacio de Estudio Profundo · Pomodoro · Apuntes · Repetición Espaciada SM-2</span>
        <h1>Estudia con foco y retención real</h1>
      </div>
      <div class="page-actions">
        <div class="tabs-bar">
          <button class="tab-btn ${tab === 'pomodoro' ? 'active' : ''}" data-stab="pomodoro" type="button">Pomodoro</button>
          <button class="tab-btn ${tab === 'notes' ? 'active' : ''}" data-stab="notes" type="button">Apuntes (${(state.notes || []).length})</button>
          <button class="tab-btn ${tab === 'flashcards' ? 'active' : ''}" data-stab="flashcards" type="button">Flashcards (${dueCards.length} hoy)</button>
        </div>
      </div>
    </div>

    <div id="study-tab-body"></div>
  `;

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
  const pct = Math.max(0, Math.min(1, 1 - pomo.remaining / pomo.totalSeconds));
  const radius = 98;
  const circ = 2 * Math.PI * radius;
  const dashOffset = circ * (1 - pct);
  const mm = String(Math.floor(pomo.remaining / 60)).padStart(2, '0');
  const ss = String(pomo.remaining % 60).padStart(2, '0');

  body.innerHTML = `
    <div class="pomodoro-layout">
      <section class="surface timer-face">
        <div class="tabs-bar">
          <button class="tab-btn ${pomo.mode === 'pomodoro' ? 'active' : ''}" data-pmode="pomodoro" type="button">Pomodoro 25m</button>
          <button class="tab-btn ${pomo.mode === 'deep_work' ? 'active' : ''}" data-pmode="deep_work" type="button">Profundo 50m</button>
          <button class="tab-btn ${pomo.mode === 'break' ? 'active' : ''}" data-pmode="break" type="button">Descanso 5m</button>
        </div>

        <div class="timer-ring-wrap">
          <svg width="224" height="224" viewBox="0 0 224 224">
            <circle cx="112" cy="112" r="${radius}" fill="none" stroke="var(--surface-subtle)" stroke-width="8"/>
            <circle id="pomo-progress-circle" cx="112" cy="112" r="${radius}" fill="none" stroke="var(--accent)" stroke-width="8" stroke-linecap="round"
              stroke-dasharray="${circ}" stroke-dashoffset="${dashOffset}"/>
          </svg>
          <span class="timer-digits" id="pomo-digits">${mm}:${ss}</span>
        </div>

        <div class="field" style="width:min(320px,100%)">
          <label for="pomo-course-select">Materia de esta sesión</label>
          <select class="select" id="pomo-course-select">
            <option value="">Estudio general</option>
            ${courses
              .map((c) => `<option value="${esc(c.id)}" ${pomo.courseId === c.id ? 'selected' : ''}>${esc(c.name)}</option>`)
              .join('')}
          </select>
        </div>

        <div class="row-gap">
          <button class="btn btn-primary" id="pomo-toggle-btn" type="button">${pomo.running ? 'Pausar' : 'Iniciar sesión'}</button>
          <button class="btn" id="pomo-reset-btn" type="button">Reiniciar</button>
          <button class="btn btn-ghost" id="pomo-log-now-btn" type="button" title="Registrar sesión completada">Registrar sesión</button>
        </div>

        <div class="row-gap" style="padding-top:10px;border-top:1px solid var(--border);width:100%;justify-content:center">
          <span class="text-xs muted">Sonido ambiental:</span>
          <button class="btn btn-xs ${ambientAudio.mode === 'off' ? 'btn-primary' : ''}" data-amb="off" type="button">Silencio</button>
          <button class="btn btn-xs ${ambientAudio.mode === 'brown' ? 'btn-primary' : ''}" data-amb="brown" type="button">Ruido cálido</button>
          <button class="btn btn-xs ${ambientAudio.mode === 'rain' ? 'btn-primary' : ''}" data-amb="rain" type="button">Lluvia suave</button>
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
      </section>
    </div>
  `;

  body.querySelectorAll('[data-pmode]').forEach((btn) => {
    btn.addEventListener('click', () => {
      clearInterval(pomo.intervalId);
      pomo.running = false;
      pomo.mode = btn.dataset.pmode;
      const mins = pomo.mode === 'deep_work' ? 50 : pomo.mode === 'break' ? 5 : 25;
      pomo.totalSeconds = mins * 60;
      pomo.remaining = mins * 60;
      renderPomodoroPane(body, app);
    });
  });

  body.querySelector('#pomo-course-select').addEventListener('change', (e) => {
    pomo.courseId = e.target.value;
  });

  body.querySelector('#pomo-toggle-btn').addEventListener('click', () => {
    if (pomo.running) {
      clearInterval(pomo.intervalId);
      pomo.running = false;
    } else {
      pomo.running = true;
      pomo.intervalId = setInterval(async () => {
        pomo.remaining -= 1;
        const digits = document.getElementById('pomo-digits');
        const circle = document.getElementById('pomo-progress-circle');
        if (digits) {
          const m = String(Math.floor(Math.max(0, pomo.remaining) / 60)).padStart(2, '0');
          const s = String(Math.max(0, pomo.remaining) % 60).padStart(2, '0');
          digits.textContent = `${m}:${s}`;
        }
        if (circle) {
          const progress = Math.max(0, Math.min(1, 1 - pomo.remaining / pomo.totalSeconds));
          circle.style.strokeDashoffset = String(circ * (1 - progress));
        }
        if (pomo.remaining <= 0) {
          clearInterval(pomo.intervalId);
          pomo.running = false;
          playNotificationChime();
          if (pomo.mode !== 'break') {
            await logStudySession(app);
          } else {
            showToast('Descanso terminado — listo para volver al foco', 'success');
          }
          pomo.remaining = pomo.totalSeconds;
          if (state.route === 'estudio' && state.studyTab === 'pomodoro') {
            app.renderCurrent();
          }
        }
      }, 1000);
    }
    renderPomodoroPane(body, app);
  });

  body.querySelector('#pomo-reset-btn').addEventListener('click', () => {
    clearInterval(pomo.intervalId);
    pomo.running = false;
    pomo.remaining = pomo.totalSeconds;
    renderPomodoroPane(body, app);
  });

  body.querySelector('#pomo-log-now-btn').addEventListener('click', async () => {
    await logStudySession(app);
  });

  body.querySelectorAll('[data-amb]').forEach((btn) => {
    btn.addEventListener('click', () => {
      ambientAudio.start(btn.dataset.amb);
      renderPomodoroPane(body, app);
    });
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
    showToast(`Sesión registrada (${mins} min)`, 'success');
    await app.refreshAll();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderNotesPane(body, app) {
  const notes = state.notes || [];
  const courses = state.courses || [];
  if (!selectedNoteId && notes.length) selectedNoteId = notes[0].id;
  const active = notes.find((n) => n.id === selectedNoteId) || null;

  body.innerHTML = `
    <div class="notes-layout">
      <aside class="surface stack-sm">
        <div class="row-between">
          <h3>Tus apuntes</h3>
          <button class="btn btn-xs btn-primary" id="btn-new-note" type="button">+ Nuevo</button>
        </div>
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
              : `<p class="text-xs muted">Sin apuntes todavía.</p>`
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
          <div class="field">
            <label for="note-content">Contenido (admite títulos ##, listas y código \`fórmula\`)</label>
            <textarea class="textarea mono" id="note-content" rows="9" placeholder="## Concepto clave&#10;- Definición y ejemplos...">${esc(active?.content || '')}</textarea>
          </div>
          <div class="row-between">
            ${active ? `<button class="btn btn-xs btn-danger-ghost" id="btn-del-note" type="button">Eliminar apunte</button>` : '<span></span>'}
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
          <h3>Repaso espaciado SM-2</h3>
          <p class="text-sm muted">${dueCards.length} tarjeta(s) pendiente(s) hoy · ${allCards.length} en total</p>
        </div>
        <button class="btn btn-primary btn-sm" id="btn-new-flashcard" type="button">+ Nueva tarjeta</button>
      </div>

      ${
        current
          ? `
        <div class="flashcard-card" id="flashcard-flip-area">
          <span class="tag tag-accent">${esc(current.course_name)} · Repetición #${current.repetitions + 1}</span>
          <div class="flashcard-text">${esc(cardFlipped ? current.back : current.front)}</div>
          <span class="text-xs muted">${cardFlipped ? 'Respuesta — evalúa qué tan bien la recordaste:' : 'Haz clic para revelar la respuesta'}</span>
        </div>

        ${
          cardFlipped
            ? `
          <div class="sm2-actions">
            <button class="btn btn-vermilion" data-sm2-q="1" type="button">Otra vez (1d)</button>
            <button class="btn" data-sm2-q="3" type="button">Difícil</button>
            <button class="btn btn-primary" data-sm2-q="4" type="button">Bien</button>
            <button class="btn btn-sage" data-sm2-q="5" type="button">Fácil</button>
          </div>
        `
            : `<button class="btn btn-primary" id="btn-reveal-card" type="button">Mostrar respuesta</button>`
        }
      `
          : `
        <div class="surface empty-state">
          <h3>¡Sesión de repaso completada!</h3>
          <p class="text-sm muted">Todas tus tarjetas están programadas para su próximo intervalo óptimo de memoria.</p>
          <button class="btn btn-primary" id="btn-new-flashcard-empty" type="button">Crear nueva tarjeta</button>
        </div>
      `
      }
    </div>
  `;

  body.querySelector('#btn-new-flashcard')?.addEventListener('click', () => openNewFlashcardModal(app));
  body.querySelector('#btn-new-flashcard-empty')?.addEventListener('click', () => openNewFlashcardModal(app));

  const flip = () => {
    cardFlipped = !cardFlipped;
    renderFlashcardsPane(body, dueCards, app);
  };
  body.querySelector('#flashcard-flip-area')?.addEventListener('click', flip);
  body.querySelector('#btn-reveal-card')?.addEventListener('click', flip);

  body.querySelectorAll('[data-sm2-q]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        const res = await api.reviewFlashcard(current.id, Number(btn.dataset.sm2Q));
        cardFlipped = false;
        showToast(`Próximo repaso programado para ${res.next_review} (intervalo ${res.interval_days}d)`, 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });
}

function openNewFlashcardModal(app) {
  const courses = state.courses || [];
  const body = openModal(
    'Nueva tarjeta de repaso (SM-2)',
    `
    <form id="fc-form" class="stack-md">
      <div class="field">
        <label for="fc-course">Materia</label>
        <select class="select" id="fc-course">
          <option value="">General</option>
          ${courses.map((c) => `<option value="${esc(c.id)}">${esc(c.name)}</option>`).join('')}
        </select>
      </div>
      <div class="field">
        <label for="fc-front">Pregunta / Concepto (Anverso)</label>
        <textarea class="textarea" id="fc-front" required rows="2" placeholder="ej. ¿Cuál es la derivada de arctan(x)?"></textarea>
      </div>
      <div class="field">
        <label for="fc-back">Respuesta / Explicación (Reverso)</label>
        <textarea class="textarea" id="fc-back" required rows="3" placeholder="ej. 1 / (1 + x²)"></textarea>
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
