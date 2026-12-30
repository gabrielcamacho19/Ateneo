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
  analytics: () => request('/api/analytics'),
  networkInfo: () => request('/api/network/info'),
  seedDemo: () => request('/api/demo/seed', { method: 'POST' }),
  importBackup: (payload) => request('/api/backup/import', { method: 'POST', body: payload }),

  // Authentication & Public Schedule
  authMe: () => request('/api/auth/me'),
  register: (payload) => request('/api/auth/register', { method: 'POST', body: payload }),
  login: (payload) => request('/api/auth/login', { method: 'POST', body: payload }),
  logout: () => request('/api/auth/logout', { method: 'POST' }),
  changePassword: (payload) => request('/api/auth/change-password', { method: 'POST', body: payload }),
  searchUsers: (q = '') => request(`/api/auth/users/search?q=${encodeURIComponent(q)}`),
  getPublicSchedule: (code) => request(`/api/public/schedule/${encodeURIComponent(code)}`),

  // Semesters
  listSemesters: () => request('/api/semesters'),
  listSemesterSummaries: () => request('/api/semesters/summary'),
  createSemester: (payload) => request('/api/semesters', { method: 'POST', body: payload }),
  activateSemester: (id) => request(`/api/semesters/${id}/activate`, { method: 'POST' }),
  deleteSemester: (id) => request(`/api/semesters/${id}`, { method: 'DELETE' }),
  duplicateSemester: (id, payload) =>
    request(`/api/semesters/${id}/duplicate`, { method: 'POST', body: payload }),
  listSemesterSchedule: (id) => request(`/api/semesters/${id}/schedule`),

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
  clearSchedule: (semesterId = null, includeCourses = false) => {
    const qs = new URLSearchParams();
    if (semesterId) qs.set('semester_id', semesterId);
    if (includeCourses) qs.set('include_courses', 'true');
    const qstr = qs.toString();
    return request(`/api/schedule${qstr ? `?${qstr}` : ''}`, { method: 'DELETE' });
  },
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

  // University Course Catalog (Pontificia Universidad Javeriana)
  catalogMeta: () => request('/api/catalog/meta'),
  searchCatalog: (params = {}) => {
    const qs = new URLSearchParams();
    if (params.q) qs.set('q', params.q);
    if (params.career_code) qs.set('career_code', params.career_code);
    if (params.acad_org_code) qs.set('acad_org_code', params.acad_org_code);
    if (params.open_only) qs.set('open_only', 'true');
    if (params.min_credits != null && params.min_credits !== '') qs.set('min_credits', String(params.min_credits));
    if (params.max_credits != null && params.max_credits !== '') qs.set('max_credits', String(params.max_credits));
    if (params.page) qs.set('page', String(params.page));
    if (params.page_size) qs.set('page_size', String(params.page_size));
    return request(`/api/catalog?${qs.toString()}`);
  },
  enrollCatalogCourse: (payload) => request('/api/catalog/enroll', { method: 'POST', body: payload }),
  enrollCatalogBatch: (catalog_ids) =>
    request('/api/catalog/enroll-batch', { method: 'POST', body: { catalog_ids } }),

  // Social: Profile, Friends, Schedule Matching, Meetups, Groups, Live Rooms & Packs
  socialOverview: () => request('/api/social/overview'),
  getProfile: () => request('/api/social/profile'),
  updateProfile: (payload) => request('/api/social/profile', { method: 'PATCH', body: payload }),
  getShareCard: () => request('/api/social/share-card'),
  listFriends: () => request('/api/social/friends'),
  createFriend: (payload) => request('/api/social/friends', { method: 'POST', body: payload }),
  updateFriend: (id, payload) => request(`/api/social/friends/${id}`, { method: 'PATCH', body: payload }),
  deleteFriend: (id) => request(`/api/social/friends/${id}`, { method: 'DELETE' }),
  importFriendToken: (token) => request('/api/social/friends/import-token', { method: 'POST', body: { token } }),
  connectUserFriend: (user_id_or_username) =>
    request('/api/social/friends/connect-user', { method: 'POST', body: { user_id_or_username } }),
  importFriendScheduleText: (id, text, replace_existing = false) =>
    request(`/api/social/friends/${id}/import-schedule-text`, {
      method: 'POST',
      body: { text, replace_existing },
    }),
  importFriendScheduleUpload: (id, file, replaceExisting = true) => {
    const fd = new FormData();
    fd.append('file', file);
    fd.append('replace_existing', replaceExisting ? 'true' : 'false');
    return request(`/api/social/friends/${id}/import-schedule-upload`, { method: 'POST', body: fd });
  },
  nudgeFriend: (id, message) =>
    request(`/api/social/friends/${id}/nudge`, { method: 'POST', body: { message } }),
  listFriendCircles: () => request('/api/social/circles'),
  createFriendCircle: (payload) => request('/api/social/circles', { method: 'POST', body: payload }),
  updateFriendCircle: (id, payload) => request(`/api/social/circles/${id}`, { method: 'PATCH', body: payload }),
  deleteFriendCircle: (id) => request(`/api/social/circles/${id}`, { method: 'DELETE' }),
  listFriendAssignments: () => request('/api/social/assignments'),
  createFriendAssignment: (payload) => request('/api/social/assignments', { method: 'POST', body: payload }),
  respondFriendAssignment: (id, payload) =>
    request(`/api/social/assignments/${id}/respond`, { method: 'PATCH', body: payload }),
  deleteFriendAssignment: (id) => request(`/api/social/assignments/${id}`, { method: 'DELETE' }),
  matchSchedules: (payload) => request('/api/social/match', { method: 'POST', body: payload }),
  scheduleMeetup: (payload) => request('/api/social/meetup', { method: 'POST', body: payload }),
  createStudyGroup: (payload) => request('/api/social/groups', { method: 'POST', body: payload }),
  deleteStudyGroup: (id) => request(`/api/social/groups/${id}`, { method: 'DELETE' }),
  createDeliverable: (groupId, payload) =>
    request(`/api/social/groups/${groupId}/deliverables`, { method: 'POST', body: payload }),
  updateDeliverable: (id, payload) =>
    request(`/api/social/deliverables/${id}`, { method: 'PATCH', body: payload }),
  deleteDeliverable: (id) => request(`/api/social/deliverables/${id}`, { method: 'DELETE' }),
  listStudyRooms: () => request('/api/social/rooms'),
  getStudyRoom: (id) => request(`/api/social/rooms/${id}`),
  createStudyRoom: (payload) => request('/api/social/rooms', { method: 'POST', body: payload }),
  deleteStudyRoom: (id) => request(`/api/social/rooms/${id}`, { method: 'DELETE' }),
  joinStudyRoom: (id, payload) => request(`/api/social/rooms/${id}/join`, { method: 'POST', body: payload }),
  controlRoomTimer: (id, payload) =>
    request(`/api/social/rooms/${id}/timer`, { method: 'POST', body: payload }),
  postRoomMessage: (id, payload) =>
    request(`/api/social/rooms/${id}/messages`, { method: 'POST', body: payload }),
  addRoomGoal: (id, payload) => request(`/api/social/rooms/${id}/goals`, { method: 'POST', body: payload }),
  toggleRoomGoal: (id, done) => request(`/api/social/goals/${id}`, { method: 'PATCH', body: { done } }),
  exportStudyPack: (payload) => request('/api/social/packs/export', { method: 'POST', body: payload }),
  importStudyPack: (token) => request('/api/social/packs/import', { method: 'POST', body: { token } }),

  // Gamification: Streaks, Coins, Quests, Shop, Lofi Pet, Achievements, Arcade & Wrapped
  gamificationOverview: () => request('/api/gamification/overview'),
  claimDailyCheckin: () => request('/api/gamification/checkin', { method: 'POST' }),
  claimQuest: (id) => request(`/api/gamification/quests/${id}/claim`, { method: 'POST' }),
  buyShopItem: (item_id) => request('/api/gamification/shop/buy', { method: 'POST', body: { item_id } }),
  equipItem: (category, item_id) =>
    request('/api/gamification/equip', { method: 'POST', body: { category, item_id } }),
  buyStreakFreeze: () => request('/api/gamification/streak-freeze', { method: 'POST' }),
  finishMinigame: (payload) =>
    request('/api/gamification/minigames/finish', { method: 'POST', body: payload }),
  recordGamificationActivity: (payload) =>
    request('/api/gamification/activity', { method: 'POST', body: payload }),
  claimSquadChallenge: () => request('/api/gamification/squad-challenge/claim', { method: 'POST' }),
  getWeeklyWrapped: () => request('/api/gamification/wrapped'),
};

export function connectSocialStream(onSocialEvent) {
  let es = null;
  let retryTimer = null;

  function open() {
    es = new EventSource('/api/social/stream');
    es.addEventListener('social', (ev) => {
      try {
        onSocialEvent(JSON.parse(ev.data));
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
