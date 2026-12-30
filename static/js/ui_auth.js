import { api } from './api.js';
import { burstConfetti, enhanceViewMotion } from './fx.js';
import { DAYS_ES, closeModal, esc, formatMinutesToDuration, initials, openModal, showToast, state, timeToMinutes } from './state.js';

export const VISIBILITY_META = {
  friends: {
    label: 'Amigos ven materias y huecos',
    short: 'Visible a amigos',
    desc: 'Tus amigos pueden ver tus materias, salones y tus huecos libres para coordinar.',
  },
  busy_only: {
    label: 'Solo ocupado y huecos libres',
    short: 'Solo huecos',
    desc: 'Oculta los nombres de tus materias; tus amigos solo ven cuándo estás ocupado y tus huecos libres.',
  },
  private: {
    label: 'Privado (oculto)',
    short: 'Privado',
    desc: 'Nadie puede ver tu horario ni tus huecos automáticamente.',
  },
};

export function renderAuthGate(container, app) {
  const status = state.authStatus || {
    authenticated: false,
    user: null,
    has_accounts: false,
    has_local_default_data: false,
    registered_usernames: [],
  };
  const mode = state.authTab || (status.has_accounts ? 'login' : 'register');

  container.innerHTML = `
    <div class="auth-split-shell">
      <!-- Left: Cozy Lofi Campus Hero Showcase -->
      <section class="auth-showcase">
        <div class="row-between" style="flex-wrap:wrap;gap:10px">
          <div class="auth-hero-pill">
            <span class="live-beacon is-sage"></span>
            <span>Tu compañero de semestre · Hecho para estudiantes</span>
          </div>
          <span class="tag tag-ochre">🌅 Ambiente Lofi · Gratis y privado</span>
        </div>

        <div class="row-gap" style="gap:14px">
          <img src="/icons/logo-badge.png" alt="Ateneo" width="56" height="56" class="brand-mark" style="border-radius:16px">
          <div>
            <span class="page-kicker" style="color:var(--accent)">Tu espacio universitario definitivo</span>
            <h1 style="margin-top:4px">Domina tu semestre y <span class="gradient-text">cuadra tus huecos</span> sin estrés.</h1>
          </div>
        </div>

        <p class="muted" style="font-size:1.02rem;max-width:520px;line-height:1.6">
          Organiza tus clases, parciales y promedio en un ambiente cálido Lofi. Estudia con tu mascota, descansa en el Arcade, mantén tu racha y coordina planes con tu parche.
        </p>

        <div class="auth-float-grid">
          <div class="auth-feature-chip" style="--float-delay:0s">
            <span class="auth-feature-ico">📸</span>
            <div>
              <strong class="text-sm">Sube captura de tu horario</strong>
              <p class="text-xs muted" style="margin-top:2px">Pega una captura (Ctrl+V) o sube tu archivo y se arma solo en segundos.</p>
            </div>
          </div>
          <div class="auth-feature-chip" style="--float-delay:0.8s">
            <span class="auth-feature-ico" style="background:var(--sage-soft)">🤝</span>
            <div>
              <strong class="text-sm">Huecos libres con tu parche</strong>
              <p class="text-xs muted" style="margin-top:2px">Cruza horarios con amigos y cuadra espacios para almorzar o trabajar.</p>
            </div>
          </div>
          <div class="auth-feature-chip" style="--float-delay:1.6s">
            <span class="auth-feature-ico" style="background:var(--vermilion-soft)">🕹️</span>
            <div>
              <strong class="text-sm">Arcade, rachas y mascota Lofi</strong>
              <p class="text-xs muted" style="margin-top:2px">Estudia con beats cálidos, juega descansos de 2 min y gana recompensas.</p>
            </div>
          </div>
          <div class="auth-feature-chip" style="--float-delay:2.4s">
            <span class="auth-feature-ico" style="background:var(--ochre-soft)">🎙️</span>
            <div>
              <strong class="text-sm">Dicta parciales y simula notas</strong>
              <p class="text-xs muted" style="margin-top:2px">Envía tus fechas a tu calendario y calcula cuánto necesitas para pasar.</p>
            </div>
          </div>
        </div>
      </section>

      <!-- Right: Glassmorphic Login / Register Card -->
      <div class="auth-gate-card">
        <div>
          <span class="page-kicker">${mode === 'login' ? 'Acceso a tu cuenta' : 'Empieza en 15 segundos'}</span>
          <h2 style="font-size:1.55rem;margin-top:3px">${mode === 'login' ? '¡Qué bueno verte de vuelta!' : 'Crea tu perfil de estudiante'}</h2>
        </div>

        <div class="tabs-bar" style="width:100%">
          <button class="tab-btn ${mode === 'login' ? 'active' : ''}" id="auth-tab-login" type="button" style="flex:1">Iniciar sesión</button>
          <button class="tab-btn ${mode === 'register' ? 'active' : ''}" id="auth-tab-register" type="button" style="flex:1">Crear cuenta nueva</button>
        </div>

        <div id="auth-error-box" class="alert-banner alert-danger hidden" style="margin:0"></div>

        ${
          mode === 'login'
            ? `
          <form id="auth-login-form" class="stack-md">
            <div class="field">
              <label for="login-username">Usuario</label>
              <input class="input" id="login-username" required autocomplete="username" placeholder="ej. gabriel" autofocus>
            </div>
            <div class="field">
              <label for="login-password">Contraseña</label>
              <div class="row-gap">
                <input class="input" type="password" id="login-password" required autocomplete="current-password" placeholder="Tu contraseña" style="flex:1">
                <button class="btn btn-sm" type="button" id="toggle-login-pw" title="Mostrar / ocultar">👁</button>
              </div>
            </div>
            ${
              status.registered_usernames?.length
                ? `
              <div class="stack-sm">
                <span class="text-xs muted">Cuentas en este dispositivo (clic para rellenar):</span>
                <div class="row-gap" style="flex-wrap:wrap">
                  ${status.registered_usernames
                    .map((u) => `<button type="button" class="tag tag-accent" data-pick-user="${esc(u)}" style="cursor:pointer;border:none">@${esc(u)}</button>`)
                    .join('')}
                </div>
              </div>
            `
                : ''
            }
            <button class="btn btn-primary" type="submit" style="width:100%;padding:12px">Ingresar a Ateneo →</button>
          </form>
        `
            : `
          <form id="auth-register-form" class="stack-md">
            <div class="form-grid">
              <div class="field">
                <label for="reg-username">Usuario (único)</label>
                <input class="input mono" id="reg-username" required autocomplete="username" placeholder="ej. gabriel.c" pattern="[A-Za-z0-9._\\-]{3,32}">
              </div>
              <div class="field">
                <label for="reg-name">Nombre visible</label>
                <input class="input" id="reg-name" required placeholder="ej. Gabriel Camacho">
              </div>
              <div class="field">
                <label for="reg-password">Contraseña</label>
                <input class="input" type="password" id="reg-password" required minlength="4" autocomplete="new-password" placeholder="Mínimo 4 caracteres">
                <div class="pw-strength-bar"><div class="pw-strength-fill" id="reg-pw-fill"></div></div>
              </div>
              <div class="field">
                <label for="reg-password2">Confirmar contraseña</label>
                <input class="input" type="password" id="reg-password2" required minlength="4" autocomplete="new-password" placeholder="Repite la contraseña">
              </div>
              <div class="field">
                <label for="reg-univ">Universidad</label>
                <input class="input" id="reg-univ" value="Pontificia Universidad Javeriana" placeholder="Tu universidad">
              </div>
              <div class="field">
                <label for="reg-major">Carrera</label>
                <input class="input" id="reg-major" placeholder="ej. Ingeniería de Sistemas">
              </div>
            </div>

            ${
              !status.has_accounts && status.has_local_default_data
                ? `
              <label class="toggle-chip" style="border-radius:10px;padding:9px 12px">
                <input type="checkbox" id="reg-claim-local" checked>
                <span>Conservar mi horario y datos actuales dentro de esta nueva cuenta</span>
              </label>
            `
                : ''
            }

            <button class="btn btn-primary" type="submit" style="width:100%;padding:12px">Crear cuenta e ingresar ✨</button>
          </form>
        `
        }

        <div class="auth-gate-footer">
          <p class="text-xs muted">Tu cuenta, tus notas y tus horarios son privados, rápidos y solo tuyos.</p>
          <button class="btn btn-xs btn-ghost" id="btn-auth-guest-mode" type="button">Entrar sin cuenta →</button>
        </div>
      </div>
    </div>
  `;

  enhanceViewMotion(container);

  const pwInp = container.querySelector('#reg-password');
  const pwFill = container.querySelector('#reg-pw-fill');
  pwInp?.addEventListener('input', () => {
    const v = pwInp.value || '';
    let score = 0;
    if (v.length >= 4) score += 25;
    if (v.length >= 8) score += 25;
    if (/[A-Z]/.test(v) && /[a-z]/.test(v)) score += 25;
    if (/[0-9!@#$%^&*]/.test(v)) score += 25;
    pwFill.style.width = `${score}%`;
    pwFill.style.backgroundColor =
      score >= 75 ? 'var(--sage)' : score >= 50 ? 'var(--ochre)' : 'var(--vermilion)';
  });

  const errBox = container.querySelector('#auth-error-box');
  const showErr = (msg) => {
    errBox.textContent = msg;
    errBox.classList.remove('hidden');
  };

  container.querySelector('#auth-tab-login')?.addEventListener('click', () => {
    state.authTab = 'login';
    renderAuthGate(container, app);
  });
  container.querySelector('#auth-tab-register')?.addEventListener('click', () => {
    state.authTab = 'register';
    renderAuthGate(container, app);
  });

  container.querySelector('#toggle-login-pw')?.addEventListener('click', () => {
    const inp = container.querySelector('#login-password');
    inp.type = inp.type === 'password' ? 'text' : 'password';
  });

  container.querySelectorAll('[data-pick-user]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const inp = container.querySelector('#login-username');
      if (inp) {
        inp.value = btn.dataset.pickUser;
        container.querySelector('#login-password')?.focus();
      }
    });
  });

  container.querySelector('#btn-auth-guest-mode')?.addEventListener('click', async () => {
    sessionStorage.setItem('ateneo-guest-mode', '1');
    state.guestMode = true;
    await app.enterWorkspace();
  });

  container.querySelector('#auth-login-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    errBox.classList.add('hidden');
    try {
      const res = await api.login({
        username: container.querySelector('#login-username').value.trim(),
        password: container.querySelector('#login-password').value,
      });
      sessionStorage.removeItem('ateneo-guest-mode');
      state.guestMode = false;
      state.authUser = res.user;
      showToast(`¡Bienvenido de nuevo, ${res.user.display_name}!`, 'success');
      await app.enterWorkspace();
    } catch (err) {
      showErr(err.message);
    }
  });

  container.querySelector('#auth-register-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    errBox.classList.add('hidden');
    const pw = container.querySelector('#reg-password').value;
    const pw2 = container.querySelector('#reg-password2').value;
    if (pw !== pw2) {
      showErr('Las contraseñas no coinciden.');
      return;
    }
    try {
      const res = await api.register({
        username: container.querySelector('#reg-username').value.trim(),
        display_name: container.querySelector('#reg-name').value.trim(),
        password: pw,
        university: container.querySelector('#reg-univ').value.trim(),
        major: container.querySelector('#reg-major').value.trim(),
        claim_local_data: Boolean(container.querySelector('#reg-claim-local')?.checked),
      });
      sessionStorage.removeItem('ateneo-guest-mode');
      state.guestMode = false;
      state.authUser = res.user;
      burstConfetti({ count: 55 });
      showToast(`¡Cuenta @${res.user.username} creada! Bienvenido a Ateneo ✨`, 'success');
      await app.enterWorkspace();
    } catch (err) {
      showErr(err.message);
    }
  });
}

export function openAccountModal(app) {
  const user = state.authUser;
  const profile = state.social?.profile;
  if (!user) {
    // In guest mode, open login/register directly
    sessionStorage.removeItem('ateneo-guest-mode');
    state.guestMode = false;
    app.showAuthGate();
    return;
  }

  const vis = profile?.schedule_visibility || user.schedule_visibility || 'friends';
  const shareLink = `${window.location.origin}/#ver-horario/${encodeURIComponent(user.username)}`;

  const m = openModal(
    `Mi cuenta · @${user.username}`,
    `
    <div class="stack-md">
      <div class="row-gap" style="padding:14px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
        <div class="avatar-circle avatar-lg" style="background:${esc(user.avatar_color)}">${esc(initials(user.display_name))}</div>
        <div style="flex:1;min-width:0">
          <div class="row-gap">
            <strong>${esc(user.display_name)}</strong>
            <span class="mono tag tag-accent">@${esc(user.username)}</span>
            <span class="mono tag">${esc(user.friend_code)}</span>
          </div>
          <p class="text-xs muted" style="margin-top:3px">${esc(user.major || 'Estudiante')}${user.university ? ` · ${esc(user.university)}` : ''}</p>
        </div>
      </div>

      <div class="stack-sm">
        <label class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.04em">Privacidad de mi horario para amigos</label>
        <select class="select" id="acc-visibility">
          ${Object.entries(VISIBILITY_META)
            .map(([k, v]) => `<option value="${k}" ${vis === k ? 'selected' : ''}>${v.label}</option>`)
            .join('')}
        </select>
        <p class="text-xs muted" id="acc-vis-desc">${esc(VISIBILITY_META[vis]?.desc || '')}</p>
      </div>

      <div class="field">
        <label>Enlace directo para que tus amigos vean tu horario y huecos</label>
        <div class="row-gap">
          <input class="input mono text-xs" readonly value="${esc(shareLink)}" style="flex:1">
          <button class="btn btn-sm btn-primary" id="btn-copy-pub-link" type="button">Copiar</button>
        </div>
      </div>

      <form id="change-pw-form" class="stack-sm" style="padding-top:12px;border-top:1px solid var(--border)">
        <strong class="text-sm">Cambiar contraseña</strong>
        <div class="form-grid">
          <div class="field">
            <label for="cpw-cur">Contraseña actual</label>
            <input class="input" type="password" id="cpw-cur" required>
          </div>
          <div class="field">
            <label for="cpw-new">Nueva contraseña</label>
            <input class="input" type="password" id="cpw-new" required minlength="4">
          </div>
        </div>
        <div class="row-between">
          <button class="btn btn-sm" type="submit">Actualizar contraseña</button>
          <button class="btn btn-sm btn-vermilion" id="btn-acc-logout" type="button">Cerrar sesión / Cambiar cuenta</button>
        </div>
      </form>
    </div>
    `
  );

  m.querySelector('#acc-visibility')?.addEventListener('change', async (e) => {
    const val = e.target.value;
    m.querySelector('#acc-vis-desc').textContent = VISIBILITY_META[val]?.desc || '';
    try {
      await api.updateProfile({ schedule_visibility: val });
      state.authUser.schedule_visibility = val;
      showToast('Privacidad del horario actualizada', 'success');
      await app.refreshSocialOnly();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  m.querySelector('#btn-copy-pub-link')?.addEventListener('click', async () => {
    await navigator.clipboard.writeText(shareLink).catch(() => {});
    showToast('Enlace público del horario copiado', 'success');
  });

  m.querySelector('#change-pw-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      await api.changePassword({
        current_password: m.querySelector('#cpw-cur').value,
        new_password: m.querySelector('#cpw-new').value,
      });
      m.querySelector('#cpw-cur').value = '';
      m.querySelector('#cpw-new').value = '';
      showToast('Contraseña actualizada correctamente', 'success');
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  m.querySelector('#btn-acc-logout')?.addEventListener('click', async () => {
    closeModal();
    await app.logout();
  });
}

// =============================================================================
// Public Friend Schedule Viewer Modal (#ver-horario/<code_or_username>)
// =============================================================================

export async function openPublicScheduleModal(codeOrUsername, app) {
  try {
    const data = await api.getPublicSchedule(codeOrUsername);
    const u = data.user;
    const blocks = data.blocks || [];
    const freeSlots = data.free_slots || [];

    const m = openModal(
      `Horario de ${u.display_name} (@${u.username})`,
      `
      <div class="stack-md">
        <div class="row-between" style="padding:12px 14px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
          <div class="row-gap">
            <div class="avatar-circle" style="background:${esc(u.avatar_color)}">${esc(initials(u.display_name))}</div>
            <div>
              <strong>${esc(u.display_name)}</strong>
              <div class="text-xs muted">${esc(data.semester_name)} · ${blocks.length} bloques · ${esc(u.major || '')}</div>
            </div>
          </div>
          <button class="btn btn-sm btn-primary" id="btn-pub-connect" type="button">+ Agregar a mis amigos</button>
        </div>

        ${renderMiniWeeklyGrid(blocks)}

        <div class="stack-sm">
          <strong class="text-sm">Huecos libres de ${esc(u.display_name)} esta semana</strong>
          <div class="chips-row">
            ${freeSlots
              .slice(0, 12)
              .map(
                (s) => `<span class="tag tag-sage">${esc(s.day_name)} ${esc(s.start_time)}–${esc(s.end_time)} (${formatMinutesToDuration(s.duration_minutes)})</span>`
              )
              .join('') || `<span class="text-xs muted">Sin huecos detectados.</span>`}
          </div>
        </div>
      </div>
      `,
      { wide: true }
    );

    m.querySelector('#btn-pub-connect')?.addEventListener('click', async () => {
      try {
        const fr = await api.connectUserFriend(u.username || u.friend_code);
        closeModal();
        showToast(`${fr.name} conectado a tu círculo con horario en vivo`, 'success');
        await app.refreshSocialOnly();
        app.navigate('amigos');
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  } catch (err) {
    showToast(err.message, 'error');
  }
}

export function renderMiniWeeklyGrid(blocks, { days = [1, 2, 3, 4, 5, 6] } = {}) {
  const START_H = 7;
  const END_H = 21;
  const PX_H = 34;
  const totalH = (END_H - START_H) * PX_H;

  return `
    <div class="timetable-wrap" style="overflow-x:auto">
      <div style="min-width:640px">
        <div class="timetable-header" style="grid-template-columns:52px repeat(${days.length},minmax(0,1fr))">
          <div class="timetable-header-cell">Hora</div>
          ${days.map((d) => `<div class="timetable-header-cell">${DAYS_ES[d]}</div>`).join('')}
        </div>
        <div class="timetable-body" style="grid-template-columns:52px repeat(${days.length},minmax(0,1fr));height:${totalH + 10}px">
          <div class="time-axis">
            ${Array.from({ length: END_H - START_H + 1 }, (_, i) => {
              const h = START_H + i;
              const isFirst = i === 0;
              const isLast = i === END_H - START_H;
              const tStyle = isFirst ? 'transform:translateY(2px)' : isLast ? 'transform:translateY(-85%)' : '';
              return `<div class="time-tick" style="top:${i * PX_H}px;${tStyle}">${String(h).padStart(2, '0')}:00</div>`;
            }).join('')}
          </div>
          ${days
            .map((day) => {
              const lines = Array.from({ length: END_H - START_H }, (_, i) => `<div class="hour-line" style="top:${i * PX_H}px"></div>`).join('');
              const cards = blocks
                .filter((b) => b.day_of_week === day)
                .map((b) => {
                  const s = Math.max(START_H * 60, timeToMinutes(b.start_time));
                  const e = Math.min(END_H * 60, timeToMinutes(b.end_time));
                  if (e <= s) return '';
                  const top = ((s - START_H * 60) / 60) * PX_H + 1;
                  const height = Math.max(22, ((e - s) / 60) * PX_H - 3);
                  return `
                    <div class="overlay-my-block" style="top:${top}px;height:${height}px;background:${esc(b.color || '#1E4D6B')}" title="${esc(b.title)} · ${esc(b.start_time)}–${esc(b.end_time)}${b.room ? ` · ${esc(b.room)}` : ''}">
                      <div class="mono" style="font-size:0.64rem;opacity:0.9">${esc(b.start_time)}–${esc(b.end_time)}</div>
                      <strong>${esc(b.title)}</strong>
                    </div>
                  `;
                })
                .join('');
              return `<div class="day-column">${lines}${cards}</div>`;
            })
            .join('')}
        </div>
      </div>
    </div>
  `;
}
