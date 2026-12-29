// Typed API client + SSE real-time notification listener for Ateneo

async function request(path, options = {}) {
  const init = { ...options };
  if (init.body && !(init.body instanceof FormData) && typeof init.body === 'object') {
    init.headers = { 'Content-Type': 'application/json', ...(init.headers || {}) };
    init.body = JSON.stringify(init.body);
  }
  const res = await fetch(path, init);
  if (res.status === 204) return null;
  const text = await res.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  if (!res.ok) {
    const msg = data?.error?.message || `Error HTTP ${res.status}`;
    throw new Error(msg);
  }
  return data;
}

export const api = {
  health: () => request('/api/health'),
  dashboard: () => request('/api/dashboard'),
  seedDemo: () => request('/api/demo/seed', { method: 'POST' }),

  // Semesters
  listSemesters: () => request('/api/semesters'),
  createSemester: (payload) => request('/api/semesters', { method: 'POST', body: payload }),
  activateSemester: (id) => request(`/api/semesters/${id}/activate`, { method: 'POST' }),

  // Courses
  listCourses: () => request('/api/courses'),
  createCourse: (payload) => request('/api/courses', { method: 'POST', body: payload }),
  updateCourse: (id, payload) => request(`/api/courses/${id}`, { method: 'PATCH', body: payload }),
  deleteCourse: (id) => request(`/api/courses/${id}`, { method: 'DELETE' }),

  // Schedule
  listSchedule: () => request('/api/schedule'),
  createScheduleBlock: (payload) => request('/api/schedule', { method: 'POST', body: payload }),
  updateScheduleBlock: (id, payload) => request(`/api/schedule/${id}`, { method: 'PUT', body: payload }),
  deleteScheduleBlock: (id) => request(`/api/schedule/${id}`, { method: 'DELETE' }),
  parseScheduleText: (text) => request('/api/schedule/parse-text', { method: 'POST', body: { text } }),
  parseScheduleUpload: (file) => {
    const fd = new FormData();
    fd.append('file', file);
    return request('/api/schedule/parse-upload', { method: 'POST', body: fd });
  },
  importScheduleBulk: (payload) => request('/api/schedule/import', { method: 'POST', body: payload }),

  // Voice & Events
  parseVoice: (payload) => request('/api/voice/parse', { method: 'POST', body: payload }),
  uploadVoiceAudio: (blob, filename, transcript) => {
    const fd = new FormData();
    fd.append('file', blob, filename);
    if (transcript) fd.append('transcript', transcript);
    return request('/api/voice/upload-audio', { method: 'POST', body: fd });
  },
  listVoiceCaptures: () => request('/api/voice/captures'),
  listEvents: () => request('/api/events'),
  createEvent: (payload) => request('/api/events', { method: 'POST', body: payload }),
  updateEvent: (id, payload) => request(`/api/events/${id}`, { method: 'PATCH', body: payload }),
  deleteEvent: (id) => request(`/api/events/${id}`, { method: 'DELETE' }),
  getEventLinks: (id) => request(`/api/events/${id}/links`),

  // Calendar Sync
  getCalendarSyncInfo: () => request('/api/calendar/sync-info'),

  // Grades
  gradesOverview: () => request('/api/grades/overview'),
  createGradeItem: (payload) => request('/api/grades', { method: 'POST', body: payload }),
  updateGradeItem: (id, payload) => request(`/api/grades/${id}`, { method: 'PATCH', body: payload }),
  deleteGradeItem: (id) => request(`/api/grades/${id}`, { method: 'DELETE' }),

  // Tasks
  listTasks: () => request('/api/tasks'),
  createTask: (payload) => request('/api/tasks', { method: 'POST', body: payload }),
  updateTask: (id, payload) => request(`/api/tasks/${id}`, { method: 'PATCH', body: payload }),
  deleteTask: (id) => request(`/api/tasks/${id}`, { method: 'DELETE' }),

  // Study
  listStudySessions: () => request('/api/study/sessions'),
  createStudySession: (payload) => request('/api/study/sessions', { method: 'POST', body: payload }),
  listNotes: () => request('/api/notes'),
  upsertNote: (payload) => request('/api/notes', { method: 'POST', body: payload }),
  deleteNote: (id) => request(`/api/notes/${id}`, { method: 'DELETE' }),
  listFlashcards: () => request('/api/flashcards'),
  createFlashcard: (payload) => request('/api/flashcards', { method: 'POST', body: payload }),
  reviewFlashcard: (id, quality) =>
    request(`/api/flashcards/${id}/review`, { method: 'POST', body: { quality } }),
  deleteFlashcard: (id) => request(`/api/flashcards/${id}`, { method: 'DELETE' }),

  // Notifications
  listNotifications: () => request('/api/notifications'),
  markNotificationsRead: (id = null) =>
    request('/api/notifications/read', { method: 'POST', body: { id } }),
  sendTestNotification: () => request('/api/notifications/test', { method: 'POST' }),
  getNotificationPrefs: () => request('/api/notifications/prefs'),
  updateNotificationPrefs: (payload) =>
    request('/api/notifications/prefs', { method: 'PATCH', body: payload }),
};

export function connectNotificationStream(onNotification) {
  let es = null;
  let retryTimer = null;

  function open() {
    es = new EventSource('/api/notifications/stream');
    es.addEventListener('notification', (ev) => {
      try {
        const item = JSON.parse(ev.data);
        onNotification(item);
      } catch {
        // ignore malformed chunk
      }
    });
    es.onerror = () => {
      es?.close();
      clearTimeout(retryTimer);
      retryTimer = setTimeout(open, 5000);
    };
  }

  open();
  return () => {
    clearTimeout(retryTimer);
    es?.close();
  };
}
