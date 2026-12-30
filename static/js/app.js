import { api, connectNotificationStream, connectSocialStream } from './api.js';
import { isSfxMuted, playNotificationChime, playSfx, toggleSfxMuted } from './audio.js';
import { enhanceViewMotion, initButtonRipples, initSpotlightTracking } from './fx.js';
import { lofiMixer, mountSidebarLofiDeck } from './lofi_mixer.js';
import { avatarFrameClass } from './lofi_pet.js';
import { closeModal, esc, formatCountdown, initials, openModal, showToast, state } from './state.js';
import { clearArcadeTimers, renderArcadeView } from './ui_arcade.js';
import { openAccountModal, openPublicScheduleModal, renderAuthGate } from './ui_auth.js';
import { renderCatalogView } from './ui_catalog.js';
import { renderCoursesView } from './ui_courses.js';
import { clearFriendsTimers, renderFriendsView } from './ui_friends.js';
import { openWrappedModal, renderRewardsView } from './ui_rewards.js';
import { openProcrastinationRoulette } from './ui_roulette.js';
import { renderScheduleView } from './ui_schedule.js';
import { renderSemestersView } from './ui_semesters.js';
import { renderStudyView } from './ui_study.js';
import { renderSyncView } from './ui_sync.js';
import { renderTasksView } from './ui_tasks.js';
import { renderTodayView } from './ui_today.js';
import { renderVoiceView } from './ui_voice.js';

const ROUTES = {
  hoy: renderTodayView,
  horario: renderScheduleView,
  semestres: renderSemestersView,
  voz: renderVoiceView,
  materias: renderCoursesView,
  catalogo: renderCatalogView,
  tareas: renderTasksView,
  estudio: renderStudyView,
  arcade: renderArcadeView,
  recompensas: renderRewardsView,
  amigos: renderFriendsView,
  sync: renderSyncView,
};

let cmdActiveIdx = 0;
let cmdItemsCache = [];
let streamsStarted = false;

const app = {
  navigate(route) {
    if (!ROUTES[route]) route = 'hoy';
    if (state.route === 'amigos' && route !== 'amigos') {
      clearFriendsTimers();
    }
    if (state.route === 'arcade' && route !== 'arcade') {
      clearArcadeTimers();
      state.arcadeActiveGame = null;
    }
    state.route = route;
    if (window.location.hash.split('?')[0] !== `#${route}`) {
      window.location.hash = route;
    }
    window.scrollTo({ top: 0, behavior: 'instant' });
    updateNavActiveState();
    app.renderCurrent();
  },

  updateBadgesExternal() {
    updateSidebarBadges();
  },

  renderCurrent() {
    const main = document.getElementById('main-view');
    const renderer = ROUTES[state.route] || renderTodayView;
    const maybePromise = renderer(main, app);
    if (maybePromise && typeof maybePromise.then === 'function') {
      maybePromise.then(() => enhanceViewMotion(main)).catch(() => {});
    } else {
      enhanceViewMotion(main);
    }
    updateSidebarBadges();
    renderSidebarAccountBox();
  },

  showAuthGate() {
    clearFriendsTimers();
    clearArcadeTimers();
    document.getElementById('app-shell')?.classList.add('hidden');
    const gate = document.getElementById('auth-gate-root');
    gate?.classList.remove('hidden');
    renderAuthGate(gate, app);
  },

  async enterWorkspace() {
    document.getElementById('auth-gate-root')?.classList.add('hidden');
    document.getElementById('app-shell')?.classList.remove('hidden');
    if (!streamsStarted) {
      streamsStarted = true;
      initLiveStreams();
    }
    await app.refreshAll();
  },

  async logout() {
    try {
      await api.logout();
    } catch {
      // ignore
    }
    sessionStorage.removeItem('ateneo-guest-mode');
    state.guestMode = false;
    state.authUser = null;
    state.selectedFriendIds = null;
    state.activeCircleId = null;
    state.previewSemesterId = null;
    state.pendingScheduleImport = null;
    try {
      state.authStatus = await api.authMe();
    } catch {
      // ignore
    }
    showToast('Sesión cerrada');
    app.showAuthGate();
  },

  async refreshSocialOnly() {
    try {
      const social = await api.socialOverview();
      state.social = social;
      updateSidebarBadges();
      renderSidebarAccountBox();
      if (state.route === 'amigos' || state.route === 'hoy') {
        app.renderCurrent();
      }
    } catch {
      // ignore transient errors
    }
  },

  async refreshAll() {
    try {
      const [
        health,
        dashboard,
        analytics,
        networkInfo,
        semesters,
        semesterSummaries,
        courses,
        schedule,
        events,
        voiceCaptures,
        gradesOverview,
        tasks,
        studySessions,
        notes,
        flashcards,
        notifications,
        notifPrefs,
        syncInfo,
        social,
        catalogMeta,
        gamification,
      ] = await Promise.all([
        api.health(),
        api.dashboard(),
        api.analytics(),
        api.networkInfo(),
        api.listSemesters(),
        api.listSemesterSummaries(),
        api.listCourses(),
        api.listSchedule(),
        api.listEvents(),
        api.listVoiceCaptures(),
        api.gradesOverview(),
        api.listTasks(),
        api.listStudySessions(),
        api.listNotes(),
        api.listFlashcards(),
        api.listNotifications(),
        api.getNotificationPrefs(),
        api.getCalendarSyncInfo(),
        api.socialOverview(),
        api.catalogMeta(),
        api.gamificationOverview().catch(() => null),
      ]);

      Object.assign(state, {
        health,
        dashboard,
        analytics,
        networkInfo,
        semesters,
        semesterSummaries,
        courses,
        schedule,
        events,
        voiceCaptures,
        gradesOverview,
        tasks,
        studySessions,
        notes,
        flashcards,
        notifications,
        notifPrefs,
        syncInfo,
        social,
        catalogMeta,
        gamification,
      });

      app.renderCurrent();
      renderNotificationDrawerList();
      await checkHashImportToken();
    } catch (err) {
      showToast(`No se pudieron cargar los datos: ${err.message}`, 'error');
    }
  },
};

function renderSidebarAccountBox() {
  const box = document.getElementById('sidebar-account-box');
  if (!box) return;
  const user = state.authUser;
  const gp = state.gamification?.profile;
  const frameCls = avatarFrameClass(gp?.equipped_frame);
  if (user) {
    box.innerHTML = `
      <div class="row-gap" style="min-width:0;flex:1">
        <div class="avatar-circle avatar-sm ${frameCls}" style="background:${esc(user.avatar_color)}">${esc(initials(user.display_name))}</div>
        <div style="min-width:0">
          <div class="text-xs" style="font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(user.display_name)}</div>
          <div class="mono text-xs muted" style="font-size:0.7rem">@${esc(user.username)} · Nv.${gp?.level ?? 1}</div>
        </div>
      </div>
      <div class="row-gap" style="gap:4px">
        <button class="btn btn-xs btn-ghost" id="btn-sb-account" type="button" title="Mi cuenta y privacidad">Cuenta</button>
        <button class="btn btn-xs btn-danger-ghost" id="btn-sb-logout" type="button" title="Cerrar sesión">Salir</button>
      </div>
    `;
    box.querySelector('#btn-sb-account')?.addEventListener('click', () => openAccountModal(app));
    box.querySelector('#btn-sb-logout')?.addEventListener('click', () => app.logout());
  } else {
    box.innerHTML = `
      <div style="min-width:0;flex:1">
        <div class="text-xs" style="font-weight:600">Espacio local</div>
        <div class="text-xs muted" style="font-size:0.7rem">Sin sesión iniciada</div>
      </div>
      <button class="btn btn-xs btn-primary" id="btn-sb-signin" type="button">Ingresar</button>
    `;
    box.querySelector('#btn-sb-signin')?.addEventListener('click', () => {
      sessionStorage.removeItem('ateneo-guest-mode');
      state.guestMode = false;
      app.showAuthGate();
    });
  }
}

function updateNavActiveState() {
  document.querySelectorAll('[data-route]').forEach((el) => {
    el.classList.toggle('active', el.dataset.route === state.route);
  });
}

function updateSidebarBadges() {
  const d = state.dashboard;
  if (!d) return;

  const semEl = document.getElementById('sidebar-semester-name');
  if (semEl) semEl.textContent = d.semester.name;

  const bSched = document.getElementById('badge-schedule');
  if (bSched) bSched.textContent = state.schedule.length ? `${state.schedule.length}` : '';

  const bSems = document.getElementById('badge-semesters');
  if (bSems) bSems.textContent = state.semesters?.length ? `${state.semesters.length}` : '';

  const bEv = document.getElementById('badge-events');
  if (bEv) bEv.textContent = d.upcoming_events.length ? `${d.upcoming_events.length}` : '';

  const bGpa = document.getElementById('badge-gpa');
  if (bGpa) bGpa.textContent = d.semester_gpa != null ? d.semester_gpa.toFixed(2) : '';

  const bCat = document.getElementById('badge-catalog');
  if (bCat && state.catalogMeta?.total_courses) {
    bCat.textContent = `${(state.catalogMeta.total_courses / 1000).toFixed(1)}k`;
  }

  const bTasks = document.getElementById('badge-tasks');
  if (bTasks) bTasks.textContent = d.pending_tasks_count ? `${d.pending_tasks_count}` : '';

  const bCards = document.getElementById('badge-cards');
  if (bCards) bCards.textContent = d.due_flashcards_count ? `${d.due_flashcards_count}` : '';

  const gam = state.gamification;
  const bArc = document.getElementById('badge-arcade');
  if (bArc && gam) {
    const wordleOpen = !gam.wordle_today?.completed;
    const tokens = gam.profile?.arcade_bonus_tokens || 0;
    bArc.textContent = wordleOpen ? 'Reto' : tokens > 0 ? `x2 (${tokens})` : '';
  }

  const bRew = document.getElementById('badge-rewards');
  if (bRew && gam?.profile) {
    const readyQ = (gam.quests || []).filter((q) => q.completed && !q.claimed).length;
    const chestOpen = !gam.checkin?.claimed_today;
    bRew.textContent = readyQ > 0 || chestOpen ? `🎁 ${gam.profile.coins}` : `${gam.profile.coins} 🪙`;
  }

  const bFriends = document.getElementById('badge-friends');
  if (bFriends) {
    const freeNow = state.social?.free_right_now?.length || 0;
    const totalFr = state.social?.friends?.length || 0;
    bFriends.textContent = freeNow ? `${freeNow} libre` : totalFr ? `${totalFr}` : '';
  }

  const unread = (state.notifications || []).filter((n) => !n.read).length;
  document.getElementById('notif-dot')?.classList.toggle('hidden', unread === 0);
  document.getElementById('mobile-notif-dot')?.classList.toggle('hidden', unread === 0);

  const nextBox = document.getElementById('sidebar-next-class');
  if (nextBox) {
    if (d.current_class) {
      nextBox.innerHTML = `
        <div class="row-gap" style="gap:6px"><span class="live-beacon"></span><span class="mono text-xs" style="color:var(--vermilion);font-weight:700">EN CURSO AHORA</span></div>
        <div style="font-weight:700;margin-top:3px">${esc(d.current_class.title)}</div>
        <div class="text-xs muted">${esc(d.current_class.start_time)}–${esc(d.current_class.end_time)}${d.current_class.room ? ` · ${esc(d.current_class.room)}` : ''}</div>
      `;
    } else if (d.next_class) {
      nextBox.innerHTML = `
        <div class="mono text-xs muted">PRÓXIMA CLASE · ${esc(formatCountdown(d.next_class.starts_in_minutes))}</div>
        <div style="font-weight:600;margin-top:2px">${esc(d.next_class.block.title)}</div>
        <div class="text-xs muted">${esc(d.next_class.day_label)} · ${esc(d.next_class.block.start_time)}</div>
      `;
    } else {
      nextBox.innerHTML = '';
    }
  }
}

function renderNotificationDrawerList() {
  const list = document.getElementById('notif-list');
  if (!list) return;
  const items = state.notifications || [];
  if (!items.length) {
    list.innerHTML = `<div class="empty-state"><p class="text-sm muted">No tienes notificaciones pendientes.</p></div>`;
    return;
  }
  list.innerHTML = items
    .map(
      (n) => `
      <div style="padding:12px 13px;border-radius:10px;border:1px solid var(--border);background:${n.read ? 'var(--bg-elevated)' : 'var(--surface)'}">
        <div class="row-between">
          <strong class="text-sm">${esc(n.title)}</strong>
          ${!n.read ? `<span class="tag tag-vermilion">Nueva</span>` : ''}
        </div>
        <p class="text-xs muted" style="margin-top:4px">${esc(n.body)}</p>
      </div>
    `
    )
    .join('');
}

// =============================================================================
// Semester Switcher Modal
// =============================================================================

function openSemesterManagerModal() {
  const sems = state.semesters || [];
  const active = state.dashboard?.semester;
  const m = openModal(
    'Gestión de semestres académicos',
    `
    <div class="stack-md">
      <div class="stack-sm">
        <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Tus semestres</span>
        ${sems
          .map(
            (s) => `
          <div class="row-between" style="padding:11px 13px;border-radius:10px;border:1px solid ${s.id === active?.id ? 'var(--accent)' : 'var(--border)'};background:${s.id === active?.id ? 'var(--accent-soft)' : 'var(--bg-elevated)'}">
            <div>
              <strong>${esc(s.name)}</strong>
              <div class="mono text-xs muted">${esc(s.start_date)} → ${esc(s.end_date)} · Escala 0–${s.grade_scale_max} (pasa ${s.passing_grade})</div>
            </div>
            ${
              s.id === active?.id
                ? `<span class="tag tag-accent">Activo</span>`
                : `<button class="btn btn-xs btn-primary" data-activate-sem="${esc(s.id)}" type="button">Activar</button>`
            }
          </div>
        `
          )
          .join('')}
      </div>

      <form id="new-semester-form" class="stack-md" style="padding-top:14px;border-top:1px solid var(--border)">
        <h3>Crear nuevo semestre</h3>
        <div class="form-grid">
          <div class="field span-2">
            <label for="sem-name">Nombre del periodo</label>
            <input class="input" id="sem-name" required placeholder="ej. Semestre 2027-1">
          </div>
          <div class="field">
            <label for="sem-start">Inicio</label>
            <input class="input mono" type="date" id="sem-start" required value="${new Date().toISOString().slice(0, 10)}">
          </div>
          <div class="field">
            <label for="sem-end">Fin</label>
            <input class="input mono" type="date" id="sem-end" required value="${new Date(Date.now() + 126 * 86400_000).toISOString().slice(0, 10)}">
          </div>
          <div class="field">
            <label for="sem-scale">Escala máxima</label>
            <select class="select" id="sem-scale">
              <option value="5.0" selected>0.0 – 5.0 (Colombia / Perú)</option>
              <option value="10.0">0.0 – 10.0 (México / España / Argentina)</option>
              <option value="4.0">0.0 – 4.0 (GPA Internacional)</option>
              <option value="100.0">0 – 100 (Porcentual)</option>
            </select>
          </div>
          <div class="field">
            <label for="sem-pass">Nota mínima aprobatoria</label>
            <input class="input mono" type="number" step="0.1" id="sem-pass" required value="3.0">
          </div>
        </div>
        <div class="row-between">
          <button class="btn" type="button" id="btn-cancel-sem">Cerrar</button>
          <button class="btn btn-primary" type="submit">Crear y activar semestre</button>
        </div>
      </form>
    </div>
    `
  );

  m.querySelector('#sem-scale')?.addEventListener('change', (e) => {
    const max = Number(e.target.value);
    const passInput = m.querySelector('#sem-pass');
    passInput.value = max === 10 ? '6.0' : max === 4 ? '2.0' : max === 100 ? '60' : '3.0';
  });

  m.querySelector('#btn-cancel-sem')?.addEventListener('click', closeModal);

  m.querySelectorAll('[data-activate-sem]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      await api.activateSemester(btn.dataset.activateSem);
      closeModal();
      showToast('Semestre activado', 'success');
      await app.refreshAll();
    });
  });

  m.querySelector('#new-semester-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      await api.createSemester({
        name: m.querySelector('#sem-name').value.trim(),
        start_date: m.querySelector('#sem-start').value,
        end_date: m.querySelector('#sem-end').value,
        grade_scale_max: Number(m.querySelector('#sem-scale').value) || 5.0,
        passing_grade: Number(m.querySelector('#sem-pass').value) || 3.0,
      });
      closeModal();
      showToast('Nuevo semestre creado y activado', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

// Mobile "Más" navigation modal
function openMobileMoreSheet() {
  const m = openModal(
    'Más secciones de Ateneo',
    `
    <div class="stack-sm">
      <button class="cmd-item" data-mob-go="semestres" type="button">
        <div><strong>Horarios por Semestre</strong><div class="text-xs muted">Ver, cambiar, subir o eliminar horarios por periodo</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="materias" type="button">
        <div><strong>Materias y Notas</strong><div class="text-xs muted">Promedio ponderado, fallas y simulador What-If</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="catalogo" type="button">
        <div><strong>Catálogo PUJ</strong><div class="text-xs muted">7,846 asignaturas oficiales de la Javeriana</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="tareas" type="button">
        <div><strong>Tablero de Tareas</strong><div class="text-xs muted">Kanban, entregas y subtareas</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="estudio" type="button">
        <div><strong>Estudio Lofi</strong><div class="text-xs muted">Pomodoro, rincón inmersivo, apuntes y tarjetas</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="recompensas" type="button">
        <div><strong>Recompensas y Tienda Lofi</strong><div class="text-xs muted">Cofre diario, mascota, misiones, tienda y logros</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="amigos" type="button">
        <div><strong>Amigos, Huecos y Salas</strong><div class="text-xs muted">Grupos, huecos en común, reto en parche y salas en vivo</div></div><span>→</span>
      </button>
      <button class="cmd-item" data-mob-go="sync" type="button">
        <div><strong>Calendario y Alertas</strong><div class="text-xs muted">Apple, Google, Outlook, QR y respaldo</div></div><span>→</span>
      </button>
      <button class="cmd-item" id="mob-open-semesters" type="button">
        <div><strong>Cambiar de semestre</strong><div class="text-xs muted">${esc(state.dashboard?.semester?.name || '')}</div></div><span>▾</span>
      </button>
      <button class="cmd-item" id="mob-open-account" type="button">
        <div><strong>${state.authUser ? `Mi cuenta (@${esc(state.authUser.username)})` : 'Iniciar sesión / Crear cuenta'}</strong><div class="text-xs muted">Usuario, contraseña y privacidad del horario</div></div><span>→</span>
      </button>
    </div>
    `
  );
  m.querySelectorAll('[data-mob-go]').forEach((btn) => {
    btn.addEventListener('click', () => {
      closeModal();
      app.navigate(btn.dataset.mobGo);
    });
  });
  m.querySelector('#mob-open-semesters')?.addEventListener('click', () => {
    closeModal();
    openSemesterManagerModal();
  });
  m.querySelector('#mob-open-account')?.addEventListener('click', () => {
    closeModal();
    openAccountModal(app);
  });
}

// Check URL hash for #amigos?import=ATENEO1:... or #ver-horario/<code_or_username>
let lastImportedHashToken = null;
let lastPublicViewSlug = null;
async function checkHashImportToken() {
  const hash = window.location.hash || '';
  const pubMatch = hash.match(/^#ver-horario\/([^?&#]+)/);
  if (pubMatch) {
    const slug = decodeURIComponent(pubMatch[1]);
    if (slug && slug !== lastPublicViewSlug) {
      lastPublicViewSlug = slug;
      await openPublicScheduleModal(slug, app);
    }
    return;
  }
  const match = hash.match(/import=([^&]+)/);
  if (!match) return;
  const tok = decodeURIComponent(match[1]);
  if (!tok || tok === lastImportedHashToken) return;
  lastImportedHashToken = tok;
  try {
    const fr = await api.importFriendToken(tok);
    showToast(`¡${fr.name} agregado automáticamente con ${fr.blocks.length} clases!`, 'success');
    window.location.hash = 'amigos';
    await app.refreshSocialOnly();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

// Cozy Lofi Campus — Unique Lofi Identity + Subtle Time-of-Day Ambient Lighting
function initCozyLofiEnvironment() {
  document.documentElement.setAttribute('data-theme', 'lofi');
  try {
    localStorage.removeItem('ateneo-theme');
  } catch {}
  const updateTimeOfDayLighting = () => {
    const h = new Date().getHours();
    document.body.classList.remove('lofi-morning', 'lofi-afternoon', 'lofi-night');
    if (h >= 5 && h < 12) document.body.classList.add('lofi-morning');
    else if (h >= 12 && h < 18) document.body.classList.add('lofi-afternoon');
    else document.body.classList.add('lofi-night');
  };
  updateTimeOfDayLighting();
  setInterval(updateTimeOfDayLighting, 15 * 60_000);
  mountSidebarLofiDeck();
  syncSfxButtonUI();
}

function syncSfxButtonUI() {
  const muted = isSfxMuted();
  const desk = document.getElementById('btn-sfx-toggle');
  if (desk) {
    desk.title = muted ? 'Sonidos silenciados (clic para activar)' : 'Sonidos suaves activos (clic para silenciar)';
    desk.style.opacity = muted ? '0.52' : '1';
  }
  const mob = document.getElementById('mobile-sfx-btn');
  if (mob) {
    mob.textContent = muted ? '🔇' : '🔊';
  }
}

// =============================================================================
// Enhanced Command Palette (⌘K) with Arrow Keys & Cross-Domain Search
// =============================================================================

function openCommandPalette() {
  const bd = document.getElementById('cmd-backdrop');
  const inp = document.getElementById('cmd-input');
  bd.classList.remove('hidden');
  inp.value = '';
  cmdActiveIdx = 0;
  renderCommandResults('');
  inp.focus();
}

function closeCommandPalette() {
  document.getElementById('cmd-backdrop').classList.add('hidden');
}

function renderCommandResults(query) {
  const res = document.getElementById('cmd-results');
  const q = query.trim().toLowerCase();
  const actions = [
    { label: 'Ir a Hoy', sub: 'Tu mascota, racha, salud académica y plan del día', run: () => app.navigate('hoy') },
    { label: 'Ir a Horario semanal', sub: 'Ver calendario, subir captura de horario o exportar PNG', run: () => app.navigate('horario') },
    { label: 'Horarios por Semestre', sub: 'Ver, duplicar, activar o eliminar horarios de cada semestre', run: () => app.navigate('semestres') },
    { label: 'Abrir Voz y Agenda', sub: 'Dictar parciales y sincronizar tu calendario', run: () => app.navigate('voz') },
    { label: 'Ir a Materias y Notas', sub: 'Promedio ponderado y simulador What-If', run: () => app.navigate('materias') },
    { label: 'Explorar Catálogo PUJ (Javeriana)', sub: '7,846 materias oficiales · inscripción rápida', run: () => app.navigate('catalogo') },
    { label: 'Ir a Tablero de Tareas', sub: 'Tablero drag & drop, entregas y ruleta anti-procrastinación', run: () => app.navigate('tareas') },
    { label: 'Ir a Estudio Lofi', sub: 'Pomodoro, rincón Lofi pantalla completa, apuntes y tarjetas', run: () => app.navigate('estudio') },
    { label: 'Abrir Arcade Estudiantil', sub: '5 minijuegos rápidos: Duelo, Memoria, Sprint, Typing y Palabra del Campus', run: () => app.navigate('arcade') },
    { label: 'Recompensas y Tienda Lofi', sub: 'Cofre diario, mascota, misiones, tienda y vitrina de logros', run: () => app.navigate('recompensas') },
    { label: '🎯 Ruleta "¿Por dónde empiezo?"', sub: 'Escoge una tarea al azar y arranca un Mini-Sprint 10m con doble XP', run: () => openProcrastinationRoulette(app) },
    { label: '✨ Abrir mi Ateneo Wrapped', sub: 'Tarjeta semanal Lofi lista para descargar en PNG o compartir', run: () => openWrappedModal(app) },
    { label: '🎧 Reproducir / Pausar Música Lofi', sub: 'Enciende o pausa el mezclador de acordes Lofi y lluvia', run: () => { lofiMixer.toggle(); showToast(lofiMixer.playing ? '🎧 Ambiente Lofi encendido' : 'Ambiente Lofi pausado'); } },
    { label: 'Amigos, Grupos y Huecos', sub: 'Grupos de amigos, ver horarios, reto en parche y huecos en común', run: () => { state.socialTab = 'circulo'; app.navigate('amigos'); } },
    { label: 'Sala de Estudio en Vivo con Amigos', sub: 'Pomodoro sincronizado + chat en tiempo real', run: () => { state.socialTab = 'salas'; app.navigate('amigos'); } },
    { label: 'Calendario y Alertas', sub: 'Apple, Google, Outlook, QR y respaldo', run: () => app.navigate('sync') },
    { label: 'Mi cuenta / Cerrar sesión', sub: 'Usuario, contraseña y privacidad del horario', run: () => openAccountModal(app) },
  ];

  const items = [];
  if (q.length >= 6) {
    items.push({
      label: `Interpretar como evento por voz: “${query.trim()}”`,
      sub: 'Analizar día, franja y materia en español',
      isVoice: true,
      run: async () => {
        const parsed = await api.parseVoice({ transcript: query.trim() });
        state.lastVoiceDraft = parsed;
        app.navigate('voz');
      },
    });
  }

  for (const a of actions) {
    if (!q || a.label.toLowerCase().includes(q) || a.sub.toLowerCase().includes(q)) {
      items.push(a);
    }
  }

  if (q) {
    for (const c of state.courses || []) {
      if (c.name.toLowerCase().includes(q) || c.code.toLowerCase().includes(q)) {
        items.push({
          label: `Materia: ${c.name}`,
          sub: `${c.code} · ${c.professor || c.room || ''}`,
          run: () => app.navigate('materias'),
        });
      }
    }
    for (const f of state.social?.friends || []) {
      if (f.name.toLowerCase().includes(q) || f.major.toLowerCase().includes(q)) {
        items.push({
          label: `Amigo: ${f.name}`,
          sub: `${f.major || 'Estudiante'} · ${f.blocks.length} clases — cruzar horario`,
          run: () => {
            state.socialTab = 'circulo';
            state.selectedFriendIds = [f.id];
            app.navigate('amigos');
          },
        });
      }
    }
    for (const t of state.tasks || []) {
      if (t.title.toLowerCase().includes(q)) {
        items.push({
          label: `Tarea: ${t.title}`,
          sub: `${t.course_name || 'General'} · ${t.status}`,
          run: () => app.navigate('tareas'),
        });
      }
    }
    for (const n of state.notes || []) {
      if (n.title.toLowerCase().includes(q) || n.content.toLowerCase().includes(q)) {
        items.push({
          label: `Apunte: ${n.title}`,
          sub: n.course_name || 'General',
          run: () => {
            state.studyTab = 'notes';
            app.navigate('estudio');
          },
        });
      }
    }
  }

  cmdItemsCache = items;
  cmdActiveIdx = Math.min(cmdActiveIdx, Math.max(0, items.length - 1));

  res.innerHTML = items
    .map(
      (it, idx) => `
      <button class="cmd-item ${idx === cmdActiveIdx ? 'is-active' : ''}" data-cmd-idx="${idx}" type="button">
        <div>
          <div style="font-weight:600;color:${it.isVoice ? 'var(--vermilion)' : 'var(--ink)'}">${esc(it.label)}</div>
          <div class="text-xs muted">${esc(it.sub)}</div>
        </div>
        <span class="text-xs muted">↵</span>
      </button>
    `
    )
    .join('');

  res.querySelectorAll('[data-cmd-idx]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      closeCommandPalette();
      await items[Number(btn.dataset.cmdIdx)].run();
    });
  });

  // Live async PUJ Catalog search inside ⌘K when user types >= 3 chars
  if (q.length >= 3) {
    const reqQuery = q;
    api
      .searchCatalog({ q: reqQuery, open_only: true, page_size: 4 })
      .then((catRes) => {
        const curInput = document.getElementById('cmd-input')?.value.trim().toLowerCase();
        if (curInput !== reqQuery || !catRes?.items?.length) return;
        const baseLen = cmdItemsCache.length;
        const catItems = catRes.items.map((c) => ({
          label: `Catálogo PUJ: ${c.name} (${c.credits} cr.)`,
          sub: `ID ${c.course_id} · ${c.acad_org} · ${c.career} — clic para inscribir`,
          run: async () => {
            const added = await api.enrollCatalogCourse({ catalog_id: c.id });
            showToast(`Inscrita desde Catálogo PUJ: ${added.name}`, 'success');
            await app.refreshAll();
          },
        }));
        cmdItemsCache = [...cmdItemsCache, ...catItems];
        const frag = catItems
          .map(
            (it, i) => `
          <button class="cmd-item" data-cmd-idx="${baseLen + i}" type="button">
            <div>
              <div style="font-weight:600;color:var(--accent)">${esc(it.label)}</div>
              <div class="text-xs muted">${esc(it.sub)}</div>
            </div>
            <span class="tag tag-accent">PUJ</span>
          </button>
        `
          )
          .join('');
        res.insertAdjacentHTML('beforeend', frag);
        res.querySelectorAll('[data-cmd-idx]').forEach((btn) => {
          const idx = Number(btn.dataset.cmdIdx);
          if (idx >= baseLen) {
            btn.addEventListener('click', async () => {
              closeCommandPalette();
              await cmdItemsCache[idx].run();
            });
          }
        });
      })
      .catch(() => {});
  }
}

function wireGlobalUI() {
  document.querySelectorAll('[data-route]').forEach((el) => {
    el.addEventListener('click', (e) => {
      e.preventDefault();
      app.navigate(el.dataset.route);
    });
  });

  document.getElementById('btn-semester-switcher')?.addEventListener('click', openSemesterManagerModal);
  document.getElementById('mobile-more-btn')?.addEventListener('click', openMobileMoreSheet);
  document.getElementById('sidebar-voice-btn')?.addEventListener('click', () => app.navigate('voz'));
  const onToggleSfx = () => {
    const muted = toggleSfxMuted();
    syncSfxButtonUI();
    showToast(muted ? '🔇 Sonidos de interfaz silenciados' : '🔊 Sonidos suaves activados');
  };
  document.getElementById('btn-sfx-toggle')?.addEventListener('click', onToggleSfx);
  document.getElementById('mobile-sfx-btn')?.addEventListener('click', onToggleSfx);
  document.getElementById('mobile-lofi-btn')?.addEventListener('click', () => {
    lofiMixer.toggle();
    playSfx('tick');
    showToast(lofiMixer.playing ? `🎧 ${lofiMixer.getCurrentPreset().name} activado` : 'Ambiente Lofi pausado');
  });

  // Notification drawer
  const openDrawer = () => document.getElementById('notif-drawer-backdrop').classList.remove('hidden');
  const closeDrawer = () => document.getElementById('notif-drawer-backdrop').classList.add('hidden');
  document.getElementById('btn-notifications-drawer')?.addEventListener('click', openDrawer);
  document.getElementById('mobile-notif-btn')?.addEventListener('click', openDrawer);
  document.getElementById('close-notif-drawer')?.addEventListener('click', closeDrawer);
  document.getElementById('notif-drawer-backdrop')?.addEventListener('click', (e) => {
    if (e.target.id === 'notif-drawer-backdrop') closeDrawer();
  });

  document.getElementById('btn-enable-browser-notif')?.addEventListener('click', async () => {
    if (typeof Notification !== 'undefined') {
      const p = await Notification.requestPermission();
      showToast(p === 'granted' ? 'Alertas del navegador activadas' : 'Permiso no concedido');
    }
  });
  document.getElementById('btn-mark-all-read')?.addEventListener('click', async () => {
    await api.markNotificationsRead(null);
    await app.refreshAll();
  });

  // Generic modal close
  document.getElementById('modal-close-btn')?.addEventListener('click', closeModal);
  document.getElementById('modal-backdrop')?.addEventListener('click', (e) => {
    if (e.target.id === 'modal-backdrop') closeModal();
  });

  // Command palette
  document.getElementById('cmd-palette-trigger')?.addEventListener('click', openCommandPalette);
  document.getElementById('mobile-cmd-btn')?.addEventListener('click', openCommandPalette);
  document.getElementById('cmd-backdrop')?.addEventListener('click', (e) => {
    if (e.target.id === 'cmd-backdrop') closeCommandPalette();
  });
  document.getElementById('cmd-input')?.addEventListener('input', (e) => {
    cmdActiveIdx = 0;
    renderCommandResults(e.target.value);
  });
  document.getElementById('cmd-input')?.addEventListener('keydown', async (e) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      cmdActiveIdx = Math.min(cmdItemsCache.length - 1, cmdActiveIdx + 1);
      renderCommandResults(e.target.value);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      cmdActiveIdx = Math.max(0, cmdActiveIdx - 1);
      renderCommandResults(e.target.value);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const target = cmdItemsCache[cmdActiveIdx];
      if (target) {
        closeCommandPalette();
        await target.run();
      }
    }
  });

  // Keyboard shortcuts
  window.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      openCommandPalette();
      return;
    }
    if (e.key === 'Escape') {
      closeModal();
      closeCommandPalette();
      closeDrawer();
      return;
    }
    const tag = document.activeElement?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    if (e.key.toLowerCase() === 'v') {
      app.navigate('voz');
    } else if (e.key >= '1' && e.key <= '9') {
      const keys = Object.keys(ROUTES);
      if (keys[Number(e.key) - 1]) app.navigate(keys[Number(e.key) - 1]);
    }
  });

  window.addEventListener('hashchange', () => {
    const h = window.location.hash.replace('#', '').split('?')[0];
    if (ROUTES[h] && h !== state.route) {
      if (state.route === 'amigos') clearFriendsTimers();
      state.route = h;
      updateNavActiveState();
      app.renderCurrent();
    }
    checkHashImportToken();
  });
}

// Live SSE real-time notifications + live social room events
function initLiveStreams() {
  connectNotificationStream((item) => {
    state.notifications = [item, ...(state.notifications || [])];
    renderNotificationDrawerList();
    updateSidebarBadges();
    showToast(`${item.title} — ${item.body}`);
    if (state.notifPrefs?.sound_enabled) {
      playNotificationChime();
    }
    if (typeof Notification !== 'undefined' && Notification.permission === 'granted') {
      try {
        new Notification(item.title, {
          body: item.body,
          icon: '/icons/icon-192.png',
        });
      } catch {
        // ignore
      }
    }
  });

  connectSocialStream((ev) => {
    if (ev.event_type === 'nudge' && ev.payload?.message) {
      showToast(`⚡ ${ev.payload.from}: ${ev.payload.message}`, 'success');
    } else if (ev.event_type === 'reaction' && ev.payload?.body) {
      showToast(`${ev.payload.sender_name} reaccionó ${ev.payload.body}`);
    }
    if (state.route === 'amigos') {
      app.refreshSocialOnly();
    }
  });
}

// Register PWA Service Worker on HTTPS deployments; unregister stale localhost SWs
if ('serviceWorker' in navigator) {
  if (window.location.protocol === 'https:') {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  } else {
    navigator.serviceWorker.getRegistrations().then((regs) => {
      regs.forEach((r) => r.unregister().catch(() => {}));
    }).catch(() => {});
  }
}

// Boot with Auth Check
async function boot() {
  initCozyLofiEnvironment();
  initSpotlightTracking();
  initButtonRipples();
  wireGlobalUI();
  const initialHash = window.location.hash.replace('#', '').split('?')[0];
  if (ROUTES[initialHash]) state.route = initialHash;
  updateNavActiveState();

  try {
    const [authStatus, health] = await Promise.all([api.authMe(), api.health()]);
    state.authStatus = authStatus;
    state.health = health;
    state.authUser = authStatus.user || null;
    state.guestMode = sessionStorage.getItem('ateneo-guest-mode') === '1';

    if (authStatus.authenticated || state.guestMode) {
      await app.enterWorkspace();
    } else {
      app.showAuthGate();
    }
  } catch {
    // Fallback to workspace if auth check transiently fails
    await app.enterWorkspace();
  }
}

boot();

// Periodic live clock refresh every 60s
setInterval(() => {
  if (!state.authUser && !state.guestMode) return;
  api.dashboard().then((d) => {
    state.dashboard = d;
    updateSidebarBadges();
    if (state.route === 'hoy' || state.route === 'horario') {
      app.renderCurrent();
    }
  }).catch(() => {});
}, 60_000);
