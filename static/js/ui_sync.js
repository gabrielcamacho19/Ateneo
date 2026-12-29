import { api } from './api.js';
import { playNotificationChime } from './audio.js';
import { esc, showToast, state } from './state.js';

export function renderSyncView(container, app) {
  const prefs = state.notifPrefs;
  const sync = state.syncInfo;
  const notifPerm = typeof Notification !== 'undefined' ? Notification.permission : 'unsupported';

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Sincronización Nativa · Escritorio, iOS y Android · Notificaciones Inteligentes</span>
        <h1>Calendario en todos tus dispositivos y alertas</h1>
      </div>
      <div class="page-actions">
        <button class="btn" id="btn-test-notif" type="button">Probar notificación ahora</button>
        <a class="btn btn-primary" href="/api/backup/export" download>Exportar respaldo JSON</a>
      </div>
    </div>

    <div class="today-grid">
      <!-- Left: Multi-platform Native Calendar Sync -->
      <section class="surface stack-md">
        <div>
          <h2>Sincronización con calendario nativo</h2>
          <p class="text-sm muted">Tu horario semanal, tus parciales dictados por voz y tus entregas se mantienen sincronizados en tiempo real vía estándar RFC 5545.</p>
        </div>

        ${
          sync
            ? `
          <div class="row-gap" style="align-items:center;padding:16px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
            ${sync.qr_svg ? `<div class="qr-frame">${sync.qr_svg}</div>` : ''}
            <div class="stack-sm" style="flex:1;min-width:200px">
              <h3>Escanea para suscribir tu celular</h3>
              <p class="text-xs muted">Escanea este código QR con tu iPhone o Android para agregar tu feed académico en vivo a Apple Calendar o Google Calendar.</p>
              <div class="row-gap" style="margin-top:4px">
                <a class="btn btn-sm btn-primary" href="${esc(sync.schedule_download_url)}" download>Descargar horario completo (.ics)</a>
                <a class="btn btn-sm" href="${esc(sync.webcal_url)}">Suscribir en Apple / Mac</a>
              </div>
            </div>
          </div>

          <div class="field">
            <label for="feed-url-input">URL de suscripción en vivo (Apple Calendar / Google Calendar / Outlook)</label>
            <div class="row-gap">
              <input class="input mono text-xs" id="feed-url-input" readonly value="${esc(sync.https_feed_url)}" style="flex:1">
              <button class="btn btn-sm" id="btn-copy-feed" type="button">Copiar enlace</button>
            </div>
          </div>

          <div class="stack-sm text-sm">
            <div style="padding:11px 13px;border:1px solid var(--border);border-radius:10px">
              <strong>iPhone / iPad / macOS (Apple Calendar)</strong>
              <p class="text-xs muted" style="margin-top:3px">Pulsa <em>Suscribir en Apple / Mac</em> o copia la URL en Calendario → Añadir calendario de suscripción. Cada nuevo parcial por voz se sincronizará solo.</p>
            </div>
            <div style="padding:11px 13px;border:1px solid var(--border);border-radius:10px">
              <strong>Android / Google Calendar</strong>
              <p class="text-xs muted" style="margin-top:3px">Usa el botón directo de Google Calendar en cada evento por voz, o en Google Calendar Web añade <em>Otros calendarios → Desde URL</em> con el enlace superior.</p>
            </div>
            <div style="padding:11px 13px;border:1px solid var(--border);border-radius:10px">
              <strong>Windows / Outlook / Thunderbird</strong>
              <p class="text-xs muted" style="margin-top:3px">Descarga el archivo <code>.ics</code> y haz doble clic, o suscríbete por URL en Outlook → Agregar calendario → Suscribirse desde la web.</p>
            </div>
          </div>
        `
            : `<p class="muted">Cargando enlaces de sincronización…</p>`
        }
      </section>

      <!-- Right: Notification Preferences -->
      <section class="surface stack-md">
        <div>
          <h2>Motor de notificaciones</h2>
          <p class="text-sm muted">Define con cuánta anticipación quieres recibir alertas antes de cada clase, parcial o entrega.</p>
        </div>

        <div class="row-between" style="padding:12px 14px;border-radius:10px;background:var(--bg-elevated);border:1px solid var(--border)">
          <div>
            <strong class="text-sm">Permiso de notificaciones del dispositivo</strong>
            <p class="text-xs muted">Estado actual: <span class="mono">${esc(notifPerm)}</span></p>
          </div>
          <button class="btn btn-sm btn-primary" id="btn-request-notif-perm" type="button">
            ${notifPerm === 'granted' ? 'Activadas ✓' : 'Activar permisos'}
          </button>
        </div>

        ${
          prefs
            ? `
          <form id="notif-prefs-form" class="stack-md">
            <label class="row-between" style="cursor:pointer">
              <span>Notificaciones automáticas activas</span>
              <input type="checkbox" id="pref-enabled" ${prefs.enabled ? 'checked' : ''}>
            </label>
            <label class="row-between" style="cursor:pointer">
              <span>Sonido sutil al recibir alerta</span>
              <input type="checkbox" id="pref-sound" ${prefs.sound_enabled ? 'checked' : ''}>
            </label>

            <div class="field">
              <label for="pref-class-leads">Anticipación para clases (minutos, separados por coma)</label>
              <input class="input mono" id="pref-class-leads" value="${esc(prefs.class_lead_minutes.join(', '))}" placeholder="15, 5">
            </div>
            <div class="field">
              <label for="pref-exam-leads">Anticipación para parciales y quizzes (minutos)</label>
              <input class="input mono" id="pref-exam-leads" value="${esc(prefs.exam_lead_minutes.join(', '))}" placeholder="1440, 120, 30">
              <span class="text-xs muted">Referencia: 1440 = 24 horas, 120 = 2 horas, 30 = 30 minutos.</span>
            </div>

            <div class="form-grid">
              <div class="field">
                <label for="pref-quiet-start">Modo No Molestar desde</label>
                <input class="input mono" type="time" id="pref-quiet-start" value="${esc(prefs.quiet_hours_start || '22:30')}">
              </div>
              <div class="field">
                <label for="pref-quiet-end">Hasta</label>
                <input class="input mono" type="time" id="pref-quiet-end" value="${esc(prefs.quiet_hours_end || '06:30')}">
              </div>
            </div>

            <div class="field">
              <label for="pref-tz">Zona horaria académica</label>
              <select class="select" id="pref-tz">
                ${[
                  ['America/Bogota', 'Colombia / Perú / Ecuador (America/Bogota · UTC-5)'],
                  ['America/Mexico_City', 'México (America/Mexico_City)'],
                  ['America/Argentina/Buenos_Aires', 'Argentina (Buenos Aires)'],
                  ['America/Santiago', 'Chile (Santiago)'],
                  ['Europe/Madrid', 'España (Europe/Madrid)'],
                  ['America/New_York', 'EE. UU. Este (America/New_York)'],
                ]
                  .map(([v, l]) => `<option value="${v}" ${prefs.timezone === v ? 'selected' : ''}>${l}</option>`)
                  .join('')}
              </select>
            </div>

            <button class="btn btn-primary" type="submit">Guardar preferencias de alertas</button>
          </form>
        `
            : ''
        }
      </section>
    </div>
  `;

  container.querySelector('#btn-copy-feed')?.addEventListener('click', async () => {
    const val = container.querySelector('#feed-url-input').value;
    try {
      await navigator.clipboard.writeText(val);
      showToast('URL de suscripción copiada', 'success');
    } catch {
      showToast('Selecciona y copia el enlace manualmente');
    }
  });

  container.querySelector('#btn-request-notif-perm')?.addEventListener('click', async () => {
    if (typeof Notification === 'undefined') {
      showToast('Este navegador no soporta la API de Notificaciones', 'error');
      return;
    }
    const perm = await Notification.requestPermission();
    showToast(
      perm === 'granted' ? 'Notificaciones del sistema activadas' : 'Permiso no concedido',
      perm === 'granted' ? 'success' : 'error'
    );
    renderSyncView(container, app);
  });

  container.querySelector('#btn-test-notif')?.addEventListener('click', async () => {
    try {
      await api.sendTestNotification();
      playNotificationChime();
      showToast('Notificación de prueba enviada en tiempo real', 'success');
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  container.querySelector('#notif-prefs-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const parseNums = (str) =>
      str
        .split(',')
        .map((x) => Number(x.trim()))
        .filter((n) => Number.isFinite(n) && n > 0);
    try {
      await api.updateNotificationPrefs({
        enabled: container.querySelector('#pref-enabled').checked,
        sound_enabled: container.querySelector('#pref-sound').checked,
        class_lead_minutes: parseNums(container.querySelector('#pref-class-leads').value),
        exam_lead_minutes: parseNums(container.querySelector('#pref-exam-leads').value),
        quiet_hours_start: container.querySelector('#pref-quiet-start').value,
        quiet_hours_end: container.querySelector('#pref-quiet-end').value,
        timezone: container.querySelector('#pref-tz').value,
      });
      showToast('Preferencias de notificaciones guardadas', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
