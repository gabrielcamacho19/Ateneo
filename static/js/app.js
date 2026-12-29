import { api, connectNotificationStream } from './api.js';
import { playNotificationChime } from './audio.js';
import { closeModal, esc, formatCountdown, showToast, state } from './state.js';
import { renderCoursesView } from './ui_courses.js';
import { renderScheduleView } from './ui_schedule.js';
import { renderStudyView } from './ui_study.js';
import { renderSyncView } from './ui_sync.js';
import { renderTasksView } from './ui_tasks.js';
import { renderTodayView } from './ui_today.js';
import { renderVoiceView } from './ui_voice.js';

const ROUTES = {
  hoy: renderTodayView,
  horario: renderScheduleView,
  voz: renderVoiceView,
  materias: renderCoursesView,
  tareas: renderTasksView,
  estudio: renderStudyView,
  sync: renderSyncView,
};

const app = {
  navigate(route) {
    if (!ROUTES[route]) route = 'hoy';
    state.route = route;
    window.location.hash = route;
    window.scrollTo({ top: 0, behavior: 'instant' });
    updateNavActiveState();
    app.renderCurrent();
  },

  renderCurrent() {
    const main = document.getElementById('main-view');
    const renderer = ROUTES[state.route] || renderTodayView;
    renderer(main, app);
    updateSidebarBadges();
  },

  async refreshAll() {
    try {
      const [
        dashboard,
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
      ] = await Promise.all([
        api.dashboard(),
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
      ]);

      Object.assign(state, {
        dashboard,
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
      });

      app.renderCurrent();
      renderNotificationDrawerList();
    } catch (err) {
      showToast(`No se pudieron cargar los datos: ${err.message}`, 'error');
    }
  },
};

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

  const bEv = document.getElementById('badge-events');
  if (bEv) bEv.textContent = d.upcoming_events.length ? `${d.upcoming_events.length}` : '';

  const bGpa = document.getElementById('badge-gpa');
  if (bGpa) bGpa.textContent = d.semester_gpa != null ? d.semester_gpa.toFixed(2) : '';

  const bTasks = document.getElementById('badge-tasks');
  if (bTasks) bTasks.textContent = d.pending_tasks_count ? `${d.pending_tasks_count}` : '';

  const bCards = document.getElementById('badge-cards');
  if (bCards) bCards.textContent = d.due_flashcards_count ? `${d.due_flashcards_count}` : '';

  const unread = (state.notifications || []).filter((n) => !n.read).length;
  document.getElementById('notif-dot')?.classList.toggle('hidden', unread === 0);
  document.getElementById('mobile-notif-dot')?.classList.toggle('hidden', unread === 0);

  const nextBox = document.getElementById('sidebar-next-class');
  if (nextBox) {
    if (d.current_class) {
      nextBox.innerHTML = `
        <div class="mono text-xs" style="color:var(--vermilion);font-weight:600">EN CURSO AHORA</div>
        <div style="font-weight:600;margin-top:2px">${esc(d.current_class.title)}</div>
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

// Theme management
function initTheme() {
  const saved = localStorage.getItem('ateneo-theme') || 'light';
  document.documentElement.setAttribute('data-theme', saved);
}

function toggleTheme() {
  const cur = document.documentElement.getAttribute('data-theme') || 'light';
  const next = cur === 'dark' ? 'light' : 'dark';
  document.documentElement.setAttribute('data-theme', next);
  localStorage.setItem('ateneo-theme', next);
}

// Command Palette (⌘K)
function openCommandPalette() {
  const bd = document.getElementById('cmd-backdrop');
  const inp = document.getElementById('cmd-input');
  bd.classList.remove('hidden');
  inp.value = '';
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
    { label: 'Ir a Hoy', sub: 'Resumen del día y próxima clase', run: () => app.navigate('hoy') },
    { label: 'Ir a Horario semanal', sub: 'Ver calendario o subir horario', run: () => app.navigate('horario') },
    { label: 'Abrir Voz y Agenda', sub: 'Dictar parciales y sincronizar calendario', run: () => app.navigate('voz') },
    { label: 'Ir a Materias y Notas', sub: 'Promedio ponderado y cuánto necesito', run: () => app.navigate('materias') },
    { label: 'Ir a Tablero de Tareas', sub: 'Entregas, talleres y Kanban', run: () => app.navigate('tareas') },
    { label: 'Ir a Estudio Profundo', sub: 'Pomodoro, apuntes y flashcards SM-2', run: () => app.navigate('estudio') },
    { label: 'Calendario y Alertas', sub: 'Suscripción iOS, Android, Mac y Windows', run: () => app.navigate('sync') },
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

  for (const c of state.courses || []) {
    if (q && (c.name.toLowerCase().includes(q) || c.code.toLowerCase().includes(q))) {
      items.push({
        label: `Materia: ${c.name}`,
        sub: `${c.code} · ${c.professor || c.room || ''}`,
        run: () => app.navigate('materias'),
      });
    }
  }

  res.innerHTML = items
    .map(
      (it, idx) => `
      <button class="cmd-item" data-cmd-idx="${idx}" type="button">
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
}

function wireGlobalUI() {
  document.querySelectorAll('[data-route]').forEach((el) => {
    el.addEventListener('click', (e) => {
      e.preventDefault();
      app.navigate(el.dataset.route);
    });
  });

  document.getElementById('sidebar-voice-btn')?.addEventListener('click', () => app.navigate('voz'));
  document.getElementById('btn-theme-toggle')?.addEventListener('click', toggleTheme);
  document.getElementById('mobile-theme-btn')?.addEventListener('click', toggleTheme);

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
  document.getElementById('cmd-input')?.addEventListener('input', (e) => renderCommandResults(e.target.value));
  document.getElementById('cmd-input')?.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      const first = document.querySelector('#cmd-results [data-cmd-idx]');
      first?.click();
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
    } else if (e.key >= '1' && e.key <= '7') {
      const keys = Object.keys(ROUTES);
      app.navigate(keys[Number(e.key) - 1]);
    }
  });

  window.addEventListener('hashchange', () => {
    const h = window.location.hash.replace('#', '');
    if (ROUTES[h] && h !== state.route) {
      state.route = h;
      updateNavActiveState();
      app.renderCurrent();
    }
  });
}

// Live SSE real-time notifications
function initLiveNotifications() {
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
        // ignore in unsupported contexts
      }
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

// Boot
initTheme();
wireGlobalUI();
const initialHash = window.location.hash.replace('#', '');
if (ROUTES[initialHash]) state.route = initialHash;
updateNavActiveState();
initLiveNotifications();
app.refreshAll();

// Periodic live clock refresh every 60s
setInterval(() => {
  api.dashboard().then((d) => {
    state.dashboard = d;
    updateSidebarBadges();
    if (state.route === 'hoy' || state.route === 'horario') {
      app.renderCurrent();
    }
  }).catch(() => {});
}, 60_000);
