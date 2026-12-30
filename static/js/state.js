// Shared reactive state, formatting helpers, and UI utilities

export const DAYS_ES = ['', 'Lunes', 'Martes', 'Miércoles', 'Jueves', 'Viernes', 'Sábado', 'Domingo'];
export const DAYS_SHORT_ES = ['', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb', 'Dom'];

export const CATEGORY_LABELS = {
  parcial: 'Parcial / Examen',
  quiz: 'Quiz',
  entrega: 'Entrega / Taller',
  sustentacion: 'Sustentación',
  tutoria: 'Tutoría',
  reunion: 'Reunión',
  clase: 'Clase',
  otro: 'Evento',
};

export const BLOCK_TYPE_LABELS = {
  clase: 'Clase magistral',
  laboratorio: 'Laboratorio',
  tutoria: 'Tutoría',
  monitoria: 'Monitoría',
  seminario: 'Seminario',
  social: 'Socializar con amigos',
  trabajo: 'Trabajo en grupo',
  estudio: 'Estudio en grupo',
};

export const PURPOSE_META = {
  socializar: { label: 'Socializar', icon: '☕', color: '#2D6A4F', tagCls: 'tag-sage' },
  trabajo: { label: 'Trabajo en grupo', icon: '💼', color: '#1E4D6B', tagCls: 'tag-accent' },
  estudio: { label: 'Estudio conjunto', icon: '📚', color: '#9A6B2F', tagCls: 'tag-ochre' },
};

export const PALETTE = [
  '#7C3AED', '#2A8C6B', '#E15B44', '#D97706', '#C026D3',
  '#B45309', '#0F766E', '#DB2777', '#6D28D9', '#EA580C',
];

export const STATUS_META = {
  disponible: { label: 'Disponible', color: '#2D6A4F' },
  estudiando: { label: 'Estudiando', color: '#1E4D6B' },
  en_clase: { label: 'En clase', color: '#9A6B2F' },
  ocupado: { label: 'Ocupado', color: '#C84B31' },
};

export const state = {
  route: 'hoy',
  health: null,
  authStatus: null,
  authUser: null,
  authTab: 'login',
  guestMode: false,
  dashboard: null,
  analytics: null,
  networkInfo: null,
  semesters: [],
  semesterSummaries: [],
  previewSemesterId: null,
  courses: [],
  schedule: [],
  events: [],
  voiceCaptures: [],
  gradesOverview: null,
  tasks: [],
  studySessions: [],
  notes: [],
  flashcards: [],
  notifications: [],
  notifPrefs: null,
  syncInfo: null,
  social: null,
  gamification: null,
  arcadeActiveGame: null,
  rewardsTab: 'resumen', // resumen | tienda | logros
  shopCategory: 'all',
  wrappedSummary: null,
  catalogMeta: null,
  catalogFilters: {
    q: '',
    career_code: 'PREG',
    acad_org_code: '',
    open_only: true,
    credits_bucket: '',
    page: 1,
  },
  catalogResults: null,
  catalogBasket: [], // [{ id, name, course_id, credits, acad_org }]
  socialTab: 'circulo', // circulo | asignaciones | salas | grupos | reto
  selectedFriendIds: null, // null -> auto-pick favorites
  activeCircleId: null,
  assignmentFilter: 'all', // all | socializar | trabajo | estudio
  socialMatch: null,
  socialMinMinutes: 60,
  activeRoomId: null,
  selectedMobileDay: null,
  scheduleIncludeSunday: false,
  scheduleShowEvents: true,
  scheduleShowFreeGaps: false,
  scheduleOverlayFriendId: '',
  whatIfMode: false,
  whatIfScores: {}, // { [gradeItemId]: number }
  taskFilterCourse: '',
  taskFilterPriority: '',
  taskSearch: '',
  studyTab: 'pomodoro',
  taskViewMode: 'kanban',
  lastVoiceDraft: null,
  lastSavedEventLinks: null,
  pendingScheduleImport: null,
  pendingImportImageUrl: null,
  pendingImportSemesterId: null,
  pendingImportSemesterName: null,
};

export function initials(name) {
  const parts = String(name || 'A')
    .replace(/\(.*?\)/g, '')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (!parts.length) return 'A';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

export function esc(str) {
  return String(str ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

export function formatMinutesToDuration(mins) {
  const m = Math.max(0, Math.round(mins));
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  const rem = m % 60;
  return rem === 0 ? `${h} h` : `${h} h ${rem} min`;
}

export function formatCountdown(mins) {
  if (mins <= 0) return 'Ahora';
  if (mins < 60) return `en ${mins} min`;
  const h = Math.floor(mins / 60);
  const rem = mins % 60;
  if (h < 24) return rem ? `en ${h} h ${rem} min` : `en ${h} h`;
  const d = Math.floor(h / 24);
  const rh = h % 24;
  return rh ? `en ${d} d ${rh} h` : `en ${d} día(s)`;
}

export function formatDateShortEs(isoDate) {
  if (!isoDate) return '';
  const parts = isoDate.split('-').map(Number);
  if (parts.length !== 3) return isoDate;
  const months = ['', 'ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic'];
  const dt = new Date(parts[0], parts[1] - 1, parts[2]);
  const wd = ['Dom', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb'][dt.getDay()];
  return `${wd} ${parts[2]} ${months[parts[1]] || ''}`;
}

export function timeToMinutes(hhmm) {
  const [h, m] = String(hhmm || '00:00').split(':').map(Number);
  return (h || 0) * 60 + (m || 0);
}

export function showToast(message, variant = 'default') {
  const stack = document.getElementById('toast-stack');
  if (!stack) return;
  const el = document.createElement('div');
  el.className = `toast ${variant === 'success' ? 'toast-success' : variant === 'error' ? 'toast-error' : ''}`;
  el.textContent = message;
  stack.appendChild(el);
  setTimeout(() => {
    el.style.opacity = '0';
    el.style.transform = 'translateY(6px)';
    el.style.transition = 'all 180ms ease';
    setTimeout(() => el.remove(), 200);
  }, 3600);
}

export function openModal(title, html, { wide = false } = {}) {
  const backdrop = document.getElementById('modal-backdrop');
  const card = document.getElementById('modal-card');
  document.getElementById('modal-title').textContent = title;
  document.getElementById('modal-body').innerHTML = html;
  card.classList.toggle('modal-wide', wide);
  backdrop.classList.remove('hidden');
  return document.getElementById('modal-body');
}

export function closeModal() {
  document.getElementById('modal-backdrop')?.classList.add('hidden');
}

export function renderMarkdownLite(md) {
  const safe = esc(md || '');
  const lines = safe.split('\n');
  let html = '';
  let inList = false;
  for (const raw of lines) {
    const line = raw.trim();
    if (line.startsWith('### ')) {
      if (inList) { html += '</ul>'; inList = false; }
      html += `<h4 style="margin:12px 0 6px">${formatInline(line.slice(4))}</h4>`;
    } else if (line.startsWith('## ')) {
      if (inList) { html += '</ul>'; inList = false; }
      html += `<h3 style="margin:14px 0 6px">${formatInline(line.slice(3))}</h3>`;
    } else if (line.startsWith('- ') || line.startsWith('* ')) {
      if (!inList) { html += '<ul style="margin:6px 0 10px;padding-left:20px">'; inList = true; }
      html += `<li>${formatInline(line.slice(2))}</li>`;
    } else if (/^\d+\.\s+/.test(line)) {
      if (!inList) { html += '<ul style="margin:6px 0 10px;padding-left:20px">'; inList = true; }
      html += `<li>${formatInline(line.replace(/^\d+\.\s+/, ''))}</li>`;
    } else if (!line) {
      if (inList) { html += '</ul>'; inList = false; }
    } else {
      if (inList) { html += '</ul>'; inList = false; }
      html += `<p style="margin:6px 0">${formatInline(line)}</p>`;
    }
  }
  if (inList) html += '</ul>';
  return html;
}

function formatInline(s) {
  return s
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/`([^`]+)`/g, '<code class="mono" style="background:var(--surface-subtle);padding:1px 5px;border-radius:4px">$1</code>');
}
