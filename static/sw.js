const CACHE_NAME = 'ateneo-shell-v5';
const SHELL_ASSETS = [
  '/',
  '/index.html',
  '/manifest.json',
  '/icons/icon.svg',
  '/icons/logo-badge.png',
  '/icons/icon-192.png',
  '/icons/favicon-64.png',
  '/css/styles.css',
  '/js/api.js',
  '/js/state.js',
  '/js/audio.js',
  '/js/fx.js',
  '/js/lofi_mixer.js',
  '/js/lofi_pet.js',
  '/js/ui_auth.js',
  '/js/ui_today.js',
  '/js/ui_schedule.js',
  '/js/ui_semesters.js',
  '/js/ui_voice.js',
  '/js/ui_courses.js',
  '/js/ui_catalog.js',
  '/js/ui_tasks.js',
  '/js/ui_study.js',
  '/js/ui_arcade.js',
  '/js/ui_rewards.js',
  '/js/ui_roulette.js',
  '/js/ui_friends.js',
  '/js/ui_sync.js',
  '/js/app.js'
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(SHELL_ASSETS)).catch(() => {})
  );
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  if (url.pathname.startsWith('/api/') || event.request.method !== 'GET') {
    return;
  }
  event.respondWith(
    fetch(event.request)
      .then((res) => {
        const clone = res.clone();
        caches.open(CACHE_NAME).then((c) => c.put(event.request, clone)).catch(() => {});
        return res;
      })
      .catch(() => caches.match(event.request))
  );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  event.waitUntil(
    self.clients.matchAll({ type: 'window', includeUncontrolled: true }).then((clients) => {
      if (clients.length > 0) {
        clients[0].focus();
        return;
      }
      return self.clients.openWindow('/');
    })
  );
});
