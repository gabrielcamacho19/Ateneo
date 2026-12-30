import { api } from './api.js';
import { playNotificationChime, playSfx } from './audio.js';
import { burstConfetti, celebrateRewardResult } from './fx.js';
import { avatarFrameClass, getPetEmoji } from './lofi_pet.js';
import {
  DAYS_ES,
  DAYS_SHORT_ES,
  PALETTE,
  PURPOSE_META,
  STATUS_META,
  closeModal,
  esc,
  formatDateShortEs,
  formatMinutesToDuration,
  initials,
  openModal,
  showToast,
  state,
  timeToMinutes,
} from './state.js';
import { VISIBILITY_META, renderMiniWeeklyGrid } from './ui_auth.js';

let roomTickTimer = null;

export function clearFriendsTimers() {
  if (roomTickTimer) {
    clearInterval(roomTickTimer);
    roomTickTimer = null;
  }
}

export async function renderFriendsView(container, app) {
  clearFriendsTimers();

  const social = state.social;
  if (!social) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div><p>Cargando espacio colaborativo…</p></div>`;
    return;
  }

  const profile = social.profile;
  const friends = social.friends || [];
  const groups = social.study_groups || [];
  const rooms = social.study_rooms || [];
  const circles = social.friend_circles || [];
  const assignments = social.assignments || [];
  const stMeta = STATUS_META[profile.status] || STATUS_META.disponible;
  const visMeta = VISIBILITY_META[profile.schedule_visibility] || VISIBILITY_META.friends;

  // Auto-select up to 2 favorite friends on first load
  if (state.selectedFriendIds === null) {
    const favs = friends.filter((f) => f.is_favorite).map((f) => f.id);
    state.selectedFriendIds = favs.length ? favs.slice(0, 2) : friends.slice(0, 2).map((f) => f.id);
  } else {
    state.selectedFriendIds = state.selectedFriendIds.filter((id) => friends.some((f) => f.id === id));
  }

  if (!state.activeRoomId && rooms.length) {
    state.activeRoomId = rooms[0].id;
  }

  const tab = state.socialTab || 'circulo';

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Amigos · Grupos y Huecos · Asignaciones (Socializar / Trabajo) · Salas en Vivo</span>
        <h1>Tu círculo universitario</h1>
      </div>
      <div class="page-actions">
        <button class="btn" id="btn-connect-user" type="button">Conectar @usuario</button>
        <button class="btn" id="btn-my-share-card" type="button">Compartir mi horario</button>
        <button class="btn" id="btn-import-friend-code" type="button">Importar código</button>
        <button class="btn btn-sage" id="btn-new-assignment-top" type="button">+ Asignar horario</button>
        <button class="btn btn-primary" id="btn-add-friend" type="button">+ Nuevo amigo</button>
      </div>
    </div>

    <!-- Compact Student Profile & Status Strip -->
    <section class="profile-strip">
      <div class="row-gap" style="min-width:0;flex:1">
        <div class="avatar-circle avatar-lg" style="background:${esc(profile.avatar_color)}">${esc(initials(profile.name))}</div>
        <div style="min-width:0">
          <div class="row-gap" style="flex-wrap:wrap">
            <strong style="font-size:1.05rem">${esc(profile.name)}</strong>
            ${profile.username ? `<span class="mono tag tag-accent">@${esc(profile.username)}</span>` : ''}
            <span class="mono tag">${esc(profile.friend_code)}</span>
            <span class="status-pill"><span class="status-dot" style="background:${stMeta.color}"></span>${esc(stMeta.label)}</span>
            <span class="tag">${esc(visMeta.short)}</span>
          </div>
          <p class="text-xs muted" style="margin-top:3px">
            ${esc(profile.major || 'Estudiante')}${profile.university ? ` · ${esc(profile.university)}` : ''}${profile.status_message ? ` — “${esc(profile.status_message)}”` : ''}
          </p>
        </div>
      </div>
      <div class="row-gap">
        <span class="tag tag-sage"><span class="live-beacon is-sage" style="width:7px;height:7px"></span> ${social.free_right_now.length} amigo(s) libre(s) ahora</span>
        <button class="btn btn-sm" id="btn-edit-profile" type="button">Perfil y privacidad</button>
      </div>
    </section>

    <!-- Sub-navigation Tabs -->
    <div class="row-between" style="margin-bottom:20px;flex-wrap:wrap;gap:10px">
      <div class="tabs-bar">
        <button class="tab-btn ${tab === 'circulo' ? 'active' : ''}" data-ftab="circulo" type="button">Círculo y Huecos (${friends.length})</button>
        <button class="tab-btn ${tab === 'asignaciones' ? 'active' : ''}" data-ftab="asignaciones" type="button">Asignaciones y Planes (${assignments.length})</button>
        <button class="tab-btn ${tab === 'salas' ? 'active' : ''}" data-ftab="salas" type="button">Salas en Vivo (${rooms.length})</button>
        <button class="tab-btn ${tab === 'grupos' ? 'active' : ''}" data-ftab="grupos" type="button">Proyectos en Equipo (${groups.length})</button>
        <button class="tab-btn ${tab === 'reto' ? 'active' : ''}" data-ftab="reto" type="button">Ranking y Packs</button>
      </div>
      ${circles.length ? `<span class="text-xs muted">${circles.length} grupo(s) de amigos guardado(s)</span>` : ''}
    </div>

    <div id="friends-tab-body"></div>
  `;

  container.querySelector('#btn-connect-user')?.addEventListener('click', () => openConnectUserModal(app));
  container.querySelector('#btn-my-share-card')?.addEventListener('click', () => openMyShareCardModal(app));
  container.querySelector('#btn-import-friend-code')?.addEventListener('click', () => openImportFriendModal(app));
  container.querySelector('#btn-add-friend')?.addEventListener('click', () => openFriendEditorModal(null, app));
  container.querySelector('#btn-edit-profile')?.addEventListener('click', () => openProfileModal(profile, app));
  container.querySelector('#btn-new-assignment-top')?.addEventListener('click', () =>
    openAssignmentModal(null, friends.filter((f) => (state.selectedFriendIds || []).includes(f.id)), app)
  );

  container.querySelectorAll('[data-ftab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.socialTab = btn.dataset.ftab;
      renderFriendsView(container, app);
    });
  });

  const body = container.querySelector('#friends-tab-body');
  if (tab === 'circulo') {
    await renderCircleAndMatchPane(body, app);
  } else if (tab === 'asignaciones') {
    renderAssignmentsPane(body, app);
  } else if (tab === 'salas') {
    renderLiveRoomsPane(body, app);
  } else if (tab === 'grupos') {
    renderGroupsPane(body, app);
  } else {
    renderLeaderboardAndPacksPane(body, app);
  }
}

// =============================================================================
// TAB 1: Friends Circle + Common Free Slots Finder + Overlay Timetable
// =============================================================================

async function renderCircleAndMatchPane(body, app) {
  const friends = state.social?.friends || [];
  const circles = state.social?.friend_circles || [];
  const selectedIds = state.selectedFriendIds || [];

  // Fetch fresh match computation whenever friends are selected
  let match = state.socialMatch;
  if (friends.length > 0 && selectedIds.length > 0) {
    try {
      match = await api.matchSchedules({
        friend_ids: selectedIds,
        min_minutes: state.socialMinMinutes || 60,
        include_sunday: false,
      });
      state.socialMatch = match;
    } catch {
      // fallback to existing
    }
  } else {
    match = null;
    state.socialMatch = null;
  }

  body.innerHTML = `
    <!-- Friend Groups ("Grupos de Amigos") Quick Bar -->
    <section class="circles-strip">
      <div class="row-gap" style="flex-wrap:wrap;flex:1">
        <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Grupos de amigos:</span>
        <button class="btn btn-xs ${!state.activeCircleId && selectedIds.length === friends.length && friends.length > 0 ? 'btn-primary' : ''}" id="btn-circle-all" type="button">
          Todos (${friends.length})
        </button>
        ${circles
          .map((c) => {
            const validIds = c.friend_ids.filter((id) => friends.some((f) => f.id === id));
            const isAct = state.activeCircleId === c.id;
            return `
              <div class="circle-pill-group ${isAct ? 'is-active' : ''}" style="--circle-color:${esc(c.color)}">
                <button class="circle-pill-main" data-pick-circle="${esc(c.id)}" type="button" title="${esc(c.description || c.name)}">
                  <span class="status-dot" style="background:${esc(c.color)}"></span>
                  <span>${esc(c.name)}</span>
                  <span class="mono text-xs muted">(${validIds.length})</span>
                </button>
                <button class="circle-pill-edit" data-edit-circle="${esc(c.id)}" type="button" title="Editar grupo">✎</button>
              </div>
            `;
          })
          .join('')}
      </div>
      <button class="btn btn-xs btn-primary" id="btn-new-circle" type="button">+ Crear grupo de amigos</button>
    </section>

    <div class="social-circle-grid">
      <!-- Left Column: Friends Directory -->
      <aside class="surface stack-md">
        <div class="row-between">
          <div>
            <h3>Tus amigos</h3>
            <p class="text-xs muted">Elige un amigo o grupo para ver huecos libres</p>
          </div>
          ${
            friends.length
              ? `<button class="btn btn-xs btn-ghost" id="btn-select-all-friends" type="button">${selectedIds.length === friends.length ? 'Limpiar' : 'Todos'}</button>`
              : ''
          }
        </div>

        <div class="stack-sm">
          ${
            friends.length
              ? friends
                  .map((f) => {
                    const checked = selectedIds.includes(f.id);
                    const st = STATUS_META[f.status] || STATUS_META.disponible;
                    return `
                  <article class="friend-card ${checked ? 'is-selected' : ''}">
                    <div class="row-between" style="align-items:flex-start">
                      <label class="row-gap" style="cursor:pointer;flex:1;min-width:0">
                        <input type="checkbox" data-toggle-friend="${esc(f.id)}" ${checked ? 'checked' : ''}>
                        <div class="avatar-circle ${avatarFrameClass(f.equipped_frame)}" style="background:${esc(f.avatar_color)}">${esc(initials(f.name))}</div>
                        <div style="min-width:0">
                          <div class="row-gap" style="gap:5px;flex-wrap:wrap">
                            <span style="font-weight:600;line-height:1.25">${esc(f.name)}</span>
                            <span class="tag mono" style="padding:1px 6px;font-size:0.67rem">Nv.${f.level || 1} ${getPetEmoji(f.pet_id)}</span>
                            ${f.linked_username ? `<span class="tag tag-accent" style="padding:1px 6px;font-size:0.68rem">@${esc(f.linked_username)} · En vivo</span>` : ''}
                          </div>
                          <div class="text-xs muted" style="display:flex;align-items:center;gap:5px;margin-top:2px">
                            <span class="status-dot" style="background:${st.color}"></span>
                            <span>${esc(st.label)}</span>
                            <span>· ${f.blocks.length} clases</span>
                          </div>
                        </div>
                      </label>
                      <button class="btn btn-xs btn-ghost" data-fav-friend="${esc(f.id)}" type="button" title="Favorito">${f.is_favorite ? '★' : '☆'}</button>
                    </div>
                    ${f.status_message ? `<p class="text-xs muted" style="margin-top:6px;padding-left:24px">“${esc(f.status_message)}”</p>` : ''}
                    <div class="row-between" style="margin-top:8px;padding-top:8px;border-top:1px dashed var(--border);flex-wrap:wrap;gap:6px">
                      <span class="mono text-xs muted">🔥 ${f.streak_days}d · ${formatMinutesToDuration(f.weekly_study_minutes)}</span>
                      <div class="row-gap" style="gap:4px">
                        <button class="btn btn-xs" data-view-friend-sched="${esc(f.id)}" type="button" title="Ver horario y huecos de ${esc(f.name)}">👁 Ver horario</button>
                        <button class="btn btn-xs btn-ghost" data-nudge-friend="${esc(f.id)}" type="button" title="¡No pierdas la racha hoy! 🔥">🔥</button>
                        <button class="btn btn-xs btn-ghost" data-edit-friend="${esc(f.id)}" type="button">Editar</button>
                      </div>
                    </div>
                  </article>
                `;
                  })
                  .join('')
              : `<div class="empty-state">
                   <p class="text-sm muted">Aún no tienes amigos agregados.</p>
                   <div class="row-gap">
                     <button class="btn btn-sm btn-primary" id="empty-connect-user" type="button">Buscar @usuario</button>
                     <button class="btn btn-sm" id="empty-add-friend" type="button">+ Agregar manual</button>
                   </div>
                 </div>`
          }
        </div>
      </aside>

      <!-- Right Column: Common Free Slots, Shared Courses & Visual Overlay Timetable -->
      <div class="stack-md">
        ${
          match
            ? `
          <!-- Top Recommended Free Slots -->
          <section class="surface stack-md">
            <div class="row-between">
              <div>
                <span class="tag tag-sage">${match.total_common_free_hours} h libres en común esta semana</span>
                <h2 style="margin-top:5px">¿Cuándo pueden verse o estudiar?</h2>
                <p class="text-xs muted">Cruzando tu horario con ${match.selected_friends.map((f) => esc(f.name)).join(', ')}</p>
              </div>
              <div class="row-gap">
                <label class="text-xs muted" for="sel-min-gap">Hueco mínimo:</label>
                <select class="select" id="sel-min-gap" style="width:auto;padding:5px 9px;font-size:0.82rem">
                  ${[45, 60, 90, 120]
                    .map((m) => `<option value="${m}" ${(state.socialMinMinutes || 60) === m ? 'selected' : ''}>${m} min</option>`)
                    .join('')}
                </select>
              </div>
            </div>

            <div class="slots-grid">
              ${
                match.top_recommendations.length
                  ? match.top_recommendations
                      .map((slot, idx) => {
                        const icon = slot.kind === 'almuerzo' ? '☕' : slot.kind === 'estudio' ? '📚' : '⚡';
                        const tagCls = slot.kind === 'almuerzo' ? 'tag-ochre' : slot.kind === 'estudio' ? 'tag-sage' : 'tag-accent';
                        return `
                      <div class="slot-card">
                        <div class="row-between">
                          <span class="tag ${tagCls}">${icon} ${esc(slot.day_name)}</span>
                          <span class="mono text-xs muted">${formatMinutesToDuration(slot.duration_minutes)}</span>
                        </div>
                        <div class="mono" style="font-size:1.12rem;font-weight:600;margin-top:4px">${esc(slot.start_time)} – ${esc(slot.end_time)}</div>
                        <p class="text-xs muted">${esc(slot.label)}</p>
                        <div class="row-gap" style="margin-top:auto">
                          <button class="btn btn-xs btn-sage" data-book-slot="${idx}" data-book-purpose="socializar" type="button" style="flex:1">☕ Socializar</button>
                          <button class="btn btn-xs btn-primary" data-book-slot="${idx}" data-book-purpose="trabajo" type="button" style="flex:1">💼 Trabajo</button>
                        </div>
                      </div>
                    `;
                      })
                      .join('')
                  : `<p class="text-sm muted">No hay huecos en común con ese mínimo de duración. Prueba bajando a 45 min o seleccionando menos amigos.</p>`
              }
            </div>

            ${
              match.shared_courses.length
                ? `
              <div style="border-top:1px solid var(--border);padding-top:12px">
                <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Materias y clases que comparten</span>
                <div class="chips-row" style="margin-top:8px">
                  ${match.shared_courses
                    .map(
                      (sc) => `
                    <span class="sem-chip" style="border-left:3px solid ${esc(sc.friend_color)}">
                      <span class="sem-chip-val">${esc(sc.course_name)}</span>
                      <span class="text-xs muted">con ${esc(sc.friend_name)} · ${esc(sc.slot_summary)}</span>
                    </span>
                  `
                    )
                    .join('')}
                </div>
              </div>
            `
                : ''
            }
          </section>
        `
            : `
          <section class="surface empty-state" style="padding:56px 24px">
            <h3>Selecciona al menos un amigo</h3>
            <p class="text-sm muted" style="max-width:420px">Marca uno o varios amigos en la lista de la izquierda para detectar al instante sus materias compartidas y los mejores huecos libres para almorzar o estudiar juntos.</p>
          </section>
        `
        }
      </div>
    </div>

    ${
      match
        ? `
      <!-- Panoramic Full-Width Weekly Overlay Matrix (Zero Horizontal Clipping + Parallel Lanes) -->
      <section class="surface stack-md" style="margin-top:20px">
        <div class="row-between">
          <div>
            <h3>Mapa semanal superpuesto</h3>
            <p class="text-xs muted">Tus clases (sólido), clases de amigos en carriles paralelos y huecos libres en común (verde salvia clicables).</p>
          </div>
          <div class="row-gap text-xs">
            <span class="tag tag-accent">Tus clases</span>
            <span class="tag">Clases de amigos</span>
            <span class="tag tag-sage">Hueco libre juntos</span>
          </div>
        </div>
        ${renderSocialOverlayGrid(state.schedule || [], match)}
      </section>
    `
        : ''
    }
  `;

  body.querySelector('#empty-add-friend')?.addEventListener('click', () => openFriendEditorModal(null, app));
  body.querySelector('#empty-connect-user')?.addEventListener('click', () => openConnectUserModal(app));
  body.querySelector('#btn-new-circle')?.addEventListener('click', () => openFriendCircleModal(null, app));
  body.querySelector('#btn-circle-all')?.addEventListener('click', () => {
    state.activeCircleId = null;
    state.selectedFriendIds = friends.map((f) => f.id);
    renderCircleAndMatchPane(body, app);
  });
  body.querySelectorAll('[data-pick-circle]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const c = circles.find((x) => x.id === btn.dataset.pickCircle);
      if (!c) return;
      state.activeCircleId = c.id;
      state.selectedFriendIds = c.friend_ids.filter((id) => friends.some((f) => f.id === id));
      renderCircleAndMatchPane(body, app);
    });
  });
  body.querySelectorAll('[data-edit-circle]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const c = circles.find((x) => x.id === btn.dataset.editCircle);
      if (c) openFriendCircleModal(c, app);
    });
  });

  body.querySelector('#btn-select-all-friends')?.addEventListener('click', () => {
    state.activeCircleId = null;
    if (selectedIds.length === friends.length) {
      state.selectedFriendIds = [];
    } else {
      state.selectedFriendIds = friends.map((f) => f.id);
    }
    renderCircleAndMatchPane(body, app);
  });

  body.querySelectorAll('[data-toggle-friend]').forEach((chk) => {
    chk.addEventListener('change', () => {
      state.activeCircleId = null;
      const fid = chk.dataset.toggleFriend;
      if (chk.checked) {
        if (!state.selectedFriendIds.includes(fid)) state.selectedFriendIds.push(fid);
      } else {
        state.selectedFriendIds = state.selectedFriendIds.filter((x) => x !== fid);
      }
      renderCircleAndMatchPane(body, app);
    });
  });

  body.querySelectorAll('[data-view-friend-sched]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const f = friends.find((x) => x.id === btn.dataset.viewFriendSched);
      if (f) openFriendScheduleModal(f, app);
    });
  });

  body.querySelectorAll('[data-fav-friend]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const f = friends.find((x) => x.id === btn.dataset.favFriend);
      if (!f) return;
      await api.updateFriend(f.id, { is_favorite: !f.is_favorite });
      await app.refreshAll();
    });
  });

  body.querySelectorAll('[data-nudge-friend]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const f = friends.find((x) => x.id === btn.dataset.nudgeFriend);
      if (!f) return;
      try {
        await api.nudgeFriend(f.id, `¡Mucho éxito hoy en tus clases, ${f.name}! 💪📚`);
        playNotificationChime();
        showToast(`Ánimo enviado a ${f.name}`, 'success');
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  body.querySelectorAll('[data-edit-friend]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const f = friends.find((x) => x.id === btn.dataset.editFriend);
      if (f) openFriendEditorModal(f, app);
    });
  });

  body.querySelector('#sel-min-gap')?.addEventListener('change', (e) => {
    state.socialMinMinutes = Number(e.target.value) || 60;
    renderCircleAndMatchPane(body, app);
  });

  body.querySelectorAll('[data-book-slot]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const slot = match.top_recommendations[Number(btn.dataset.bookSlot)];
      const purpose = btn.dataset.bookPurpose || (slot?.kind === 'almuerzo' ? 'socializar' : 'trabajo');
      if (slot) openAssignmentModal(slot, match.selected_friends, app, purpose);
    });
  });

  body.querySelectorAll('[data-overlay-slot]').forEach((el) => {
    el.addEventListener('click', () => {
      const slot = match.common_free_slots[Number(el.dataset.overlaySlot)];
      if (slot) openAssignmentModal(slot, match.selected_friends, app, slot.kind === 'almuerzo' ? 'socializar' : 'trabajo');
    });
  });
}

// =============================================================================
// TAB 2: Friend Schedule Assignments ("Asignaciones con Amigos": Socializar / Trabajo)
// =============================================================================

function renderAssignmentsPane(body, app) {
  const assignments = state.social?.assignments || [];
  const friends = state.social?.friends || [];
  const filter = state.assignmentFilter || 'all';
  const filtered = filter === 'all' ? assignments : assignments.filter((a) => a.purpose === filter);
  const incoming = filtered.filter((a) => a.is_incoming);
  const mine = filtered.filter((a) => !a.is_incoming);

  body.innerHTML = `
    <div class="row-between" style="margin-bottom:16px;flex-wrap:wrap;gap:10px">
      <div class="row-gap" style="flex-wrap:wrap">
        <button class="btn btn-xs ${filter === 'all' ? 'btn-primary' : ''}" data-afilt="all" type="button">Todos (${assignments.length})</button>
        <button class="btn btn-xs ${filter === 'socializar' ? 'btn-sage' : ''}" data-afilt="socializar" type="button">☕ Socializar (${assignments.filter((a) => a.purpose === 'socializar').length})</button>
        <button class="btn btn-xs ${filter === 'trabajo' ? 'btn-primary' : ''}" data-afilt="trabajo" type="button">💼 Trabajo en grupo (${assignments.filter((a) => a.purpose === 'trabajo').length})</button>
        <button class="btn btn-xs ${filter === 'estudio' ? 'btn-primary' : ''}" data-afilt="estudio" type="button">📚 Estudio (${assignments.filter((a) => a.purpose === 'estudio').length})</button>
      </div>
      <button class="btn btn-sm btn-primary" id="btn-new-assignment-pane" type="button">+ Asignar horario con amigos</button>
    </div>

    ${
      incoming.length
        ? `
      <div class="stack-sm" style="margin-bottom:20px">
        <span class="page-kicker">Invitaciones recibidas de tus amigos (${incoming.length})</span>
        <div class="courses-grid">
          ${incoming.map((a) => renderAssignmentCard(a, true)).join('')}
        </div>
      </div>
    `
        : ''
    }

    <div class="courses-grid">
      ${
        mine.length
          ? mine.map((a) => renderAssignmentCard(a, false)).join('')
          : !incoming.length
            ? `<div class="surface empty-state" style="grid-column:1/-1;padding:42px 24px">
                 <h3>Sin asignaciones de horario todavía</h3>
                 <p class="text-sm muted" style="max-width:460px">Asigna un horario a tus amigos o a un grupo para <strong>socializar</strong> (almuerzo, café, descanso) o para <strong>hacer un trabajo en grupo</strong>. Se agregará al calendario y horario semanal automáticamente.</p>
                 <button class="btn btn-primary" id="btn-empty-new-assign" type="button">+ Crear primera asignación</button>
               </div>`
            : ''
      }
    </div>
  `;

  body.querySelectorAll('[data-afilt]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.assignmentFilter = btn.dataset.afilt;
      renderAssignmentsPane(body, app);
    });
  });

  const openNew = () => openAssignmentModal(null, friends.filter((f) => (state.selectedFriendIds || []).includes(f.id)), app);
  body.querySelector('#btn-new-assignment-pane')?.addEventListener('click', openNew);
  body.querySelector('#btn-empty-new-assign')?.addEventListener('click', openNew);

  body.querySelectorAll('[data-resp-assign]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const id = btn.dataset.respAssign;
      const status = btn.dataset.respStatus;
      const participantName = btn.dataset.respParticipant || null;
      const addToSched = btn.dataset.respAdd === '1';
      try {
        await api.respondFriendAssignment(id, {
          status,
          participant_name: participantName,
          add_to_my_schedule: addToSched,
        });
        showToast(
          status === 'confirmado'
            ? addToSched
              ? '¡Confirmado y agregado a tu horario!'
              : 'Asistencia confirmada'
            : 'Estado actualizado',
          'success'
        );
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  body.querySelectorAll('[data-del-assign]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.deleteFriendAssignment(btn.dataset.delAssign);
        showToast('Asignación eliminada');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  body.querySelectorAll('[data-wa-assign]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const a = assignments.find((x) => x.id === btn.dataset.waAssign);
      if (!a) return;
      const pm = PURPOSE_META[a.purpose] || PURPOSE_META.socializar;
      const names = a.participants.map((p) => p.name).join(', ');
      const txt = `${pm.icon} *${a.title}* (${pm.label})\n🗓️ ${DAYS_ES[a.day_of_week]} ${a.event_date} · ${a.start_time}–${a.end_time}\n📍 ${a.location}\n👥 ${names}${a.notes ? `\n📝 ${a.notes}` : ''}\n\nCoordinado en Ateneo ✨`;
      window.open(`https://wa.me/?text=${encodeURIComponent(txt)}`, '_blank', 'noopener');
    });
  });
}

function renderAssignmentCard(a, isIncoming) {
  const pm = PURPOSE_META[a.purpose] || PURPOSE_META.socializar;
  return `
    <article class="course-card assignment-card">
      <div class="course-card-band" style="background:${esc(a.color || pm.color)}"></div>
      <div class="course-card-body">
        <div class="row-between">
          <div class="row-gap" style="flex-wrap:wrap">
            <span class="tag ${pm.tagCls}">${pm.icon} ${esc(pm.label)}</span>
            ${a.recurrence === 'weekly' ? `<span class="tag">↻ Semanal</span>` : ''}
            ${a.add_to_schedule ? `<span class="tag tag-accent">En horario</span>` : ''}
            ${isIncoming ? `<span class="tag tag-vermilion">De ${esc(a.creator_name)}</span>` : ''}
          </div>
          <span class="mono text-xs muted">${esc(formatDateShortEs(a.event_date))}</span>
        </div>

        <h3 style="font-size:1.1rem;margin-top:4px">${esc(a.title)}</h3>
        <div class="mono text-sm" style="font-weight:600;color:var(--ink)">
          ${esc(DAYS_ES[a.day_of_week])} · ${esc(a.start_time)} – ${esc(a.end_time)}
        </div>
        <div class="text-xs muted">📍 ${esc(a.location || 'Campus')}</div>
        ${a.notes ? `<p class="text-xs muted">${esc(a.notes)}</p>` : ''}

        <div class="stack-sm" style="padding-top:8px;border-top:1px dashed var(--border)">
          <span class="text-xs muted" style="font-weight:600">Participantes (clic para confirmar asistencia):</span>
          <div class="row-gap" style="flex-wrap:wrap">
            ${a.participants
              .map((p) => {
                const stIcon = p.status === 'confirmado' ? '✓' : p.status === 'rechazado' ? '✕' : '⏳';
                const stCls = p.status === 'confirmado' ? 'tag-sage' : p.status === 'rechazado' ? 'tag-vermilion' : '';
                const nextSt = p.status === 'confirmado' ? 'pendiente' : 'confirmado';
                return `
                  <button type="button" class="tag participant-chip ${stCls}" data-resp-assign="${esc(a.id)}" data-resp-status="${nextSt}" data-resp-participant="${esc(p.name)}" data-resp-add="0" title="Cambiar estado de ${esc(p.name)}">
                    <span class="status-dot" style="background:${esc(p.avatar_color)}"></span>
                    ${esc(p.name)} ${stIcon}
                  </button>
                `;
              })
              .join('')}
          </div>
        </div>

        <div class="row-between" style="padding-top:10px;margin-top:auto;border-top:1px solid var(--border);flex-wrap:wrap;gap:6px">
          ${
            isIncoming
              ? `
            <div class="row-gap">
              <button class="btn btn-xs btn-sage" data-resp-assign="${esc(a.id)}" data-resp-status="confirmado" data-resp-add="1" type="button">✓ Confirmar y agregar a mi horario</button>
              <button class="btn btn-xs btn-danger-ghost" data-resp-assign="${esc(a.id)}" data-resp-status="rechazado" data-resp-add="0" type="button">No puedo</button>
            </div>
          `
              : `
            <div class="row-gap">
              <button class="btn btn-xs" data-wa-assign="${esc(a.id)}" type="button">Invitar WhatsApp</button>
              ${a.event_id ? `<a class="btn btn-xs" href="/api/calendar/event/${esc(a.event_id)}.ics" download>.ics</a>` : ''}
            </div>
            <button class="btn btn-xs btn-danger-ghost" data-del-assign="${esc(a.id)}" type="button">Eliminar</button>
          `
          }
        </div>
      </div>
    </article>
  `;
}

function assignOverlapLanes(items) {
  const sorted = [...items].sort((a, b) => a.s - b.s || b.e - a.e);
  const clusters = [];
  let current = [];
  let clusterEnd = -1;

  for (const it of sorted) {
    if (!current.length || it.s < clusterEnd) {
      current.push(it);
      clusterEnd = Math.max(clusterEnd, it.e);
    } else {
      clusters.push(current);
      current = [it];
      clusterEnd = it.e;
    }
  }
  if (current.length) clusters.push(current);

  const positioned = [];
  for (const cluster of clusters) {
    const laneEnds = [];
    const assigned = [];
    for (const it of cluster) {
      let lane = laneEnds.findIndex((end) => end <= it.s);
      if (lane === -1) {
        lane = laneEnds.length;
        laneEnds.push(it.e);
      } else {
        laneEnds[lane] = it.e;
      }
      assigned.push({ ...it, lane });
    }
    const totalLanes = Math.max(1, laneEnds.length);
    for (const it of assigned) {
      positioned.push({ ...it, totalLanes });
    }
  }
  return positioned;
}

function renderSocialOverlayGrid(myBlocks, match) {
  const START_H = 7;
  const END_H = 21;
  const PX_H = 40;
  const totalH = (END_H - START_H) * PX_H;

  return `
    <div class="timetable-wrap" style="overflow-x:auto">
      <div style="min-width:700px">
        <div class="timetable-header" style="grid-template-columns:56px repeat(6,minmax(0,1fr))">
          <div class="timetable-header-cell">Hora</div>
          ${[1, 2, 3, 4, 5, 6].map((d) => `<div class="timetable-header-cell">${DAYS_ES[d]}</div>`).join('')}
        </div>
        <div class="timetable-body" style="grid-template-columns:56px repeat(6,minmax(0,1fr));height:${totalH + 14}px">
          <div class="time-axis">
            ${Array.from({ length: END_H - START_H + 1 }, (_, i) => {
              const h = START_H + i;
              const isLast = i === END_H - START_H;
              return `<div class="time-tick" style="top:${i * PX_H}px;${isLast ? 'transform:translateY(-85%)' : ''}">${String(h).padStart(2, '0')}:00</div>`;
            }).join('')}
          </div>
          ${[1, 2, 3, 4, 5, 6]
            .map((day) => {
              const lines = Array.from({ length: END_H - START_H }, (_, i) => `<div class="hour-line" style="top:${i * PX_H}px"></div>`).join('');

              // Free common windows (clickable green zones)
              const freeHtml = match.common_free_slots
                .map((slot, idx) => ({ slot, idx }))
                .filter(({ slot }) => slot.day_of_week === day)
                .map(({ slot, idx }) => {
                  const s = Math.max(START_H * 60, timeToMinutes(slot.start_time));
                  const e = Math.min(END_H * 60, timeToMinutes(slot.end_time));
                  const top = ((s - START_H * 60) / 60) * PX_H + 1;
                  const height = Math.max(22, ((e - s) / 60) * PX_H - 2);
                  return `
                    <div class="overlay-free-slot" data-overlay-slot="${idx}" style="top:${top}px;height:${height}px" title="Libre juntos: ${esc(slot.start_time)}–${esc(slot.end_time)} (${formatMinutesToDuration(slot.duration_minutes)}) — clic para agendar">
                      <span>${slot.kind === 'almuerzo' ? '☕' : '✓'} ${esc(slot.start_time)}–${esc(slot.end_time)}</span>
                    </div>
                  `;
                })
                .join('');

              // Combine my blocks + selected friends' blocks into side-by-side non-overlapping lanes
              const rawBusy = [];
              for (const b of myBlocks.filter((x) => x.day_of_week === day)) {
                const s = Math.max(START_H * 60, timeToMinutes(b.start_time));
                const e = Math.min(END_H * 60, timeToMinutes(b.end_time));
                if (e > s) rawBusy.push({ isMe: true, s, e, block: b });
              }
              for (const f of match.selected_friends) {
                for (const b of f.blocks.filter((x) => x.day_of_week === day)) {
                  const s = Math.max(START_H * 60, timeToMinutes(b.start_time));
                  const e = Math.min(END_H * 60, timeToMinutes(b.end_time));
                  if (e > s) rawBusy.push({ isMe: false, s, e, block: b, friend: f });
                }
              }

              const busyHtml = assignOverlapLanes(rawBusy)
                .map((it) => {
                  const top = ((it.s - START_H * 60) / 60) * PX_H + 2;
                  const height = Math.max(24, ((it.e - it.s) / 60) * PX_H - 4);
                  const wPct = 100 / it.totalLanes;
                  const leftPct = it.lane * wPct;
                  const posStyle = `top:${top}px;height:${height}px;left:calc(${leftPct}% + 2px);width:calc(${wPct}% - 4px);right:auto`;
                  if (it.isMe) {
                    return `
                      <div class="overlay-my-block" style="${posStyle};background:${esc(it.block.color)}" title="Tú: ${esc(it.block.title)} (${esc(it.block.start_time)}–${esc(it.block.end_time)})">
                        <strong>${esc(it.block.title)}</strong>
                      </div>
                    `;
                  }
                  return `
                    <div class="overlay-friend-block" style="${posStyle};border-color:${esc(it.friend.avatar_color)}" title="${esc(it.friend.name)}: ${esc(it.block.title)} (${esc(it.block.start_time)}–${esc(it.block.end_time)})">
                      <span class="overlay-friend-badge" style="background:${esc(it.friend.avatar_color)}">${esc(initials(it.friend.name))}</span>
                      <span class="overlay-block-text">${esc(it.block.title)}</span>
                    </div>
                  `;
                })
                .join('');

              return `<div class="day-column">${lines}${freeHtml}${busyHtml}</div>`;
            })
            .join('')}
        </div>
      </div>
    </div>
  `;
}

// =============================================================================
// TAB 2: Live Synchronized Study Rooms (Real-time Pomodoro + Chat + Goals)
// =============================================================================

function renderLiveRoomsPane(body, app) {
  const rooms = state.social?.study_rooms || [];
  const activeRoom = rooms.find((r) => r.id === state.activeRoomId) || rooms[0] || null;
  const profile = state.social?.profile;
  const net = state.networkInfo;

  if (activeRoom) {
    state.activeRoomId = activeRoom.id;
  }

  body.innerHTML = `
    <div class="row-between" style="margin-bottom:16px">
      <div class="row-gap">
        ${rooms
          .map(
            (r) => `
          <button class="btn btn-sm ${activeRoom?.id === r.id ? 'btn-primary' : ''}" data-select-room="${esc(r.id)}" type="button">
            <span class="status-dot" style="background:${r.timer_state === 'focus' ? '#52A880' : r.timer_state === 'break' ? '#D9A255' : '#847E73'}"></span>
            ${esc(r.name)} <span class="mono text-xs" style="opacity:0.8">(${esc(r.code)})</span>
          </button>
        `
          )
          .join('')}
      </div>
      <div class="row-gap">
        <button class="btn btn-sm btn-primary" id="btn-create-room" type="button">+ Nueva sala en vivo</button>
      </div>
    </div>

    ${
      activeRoom
        ? renderActiveStudyRoom(activeRoom, profile, net)
        : `<div class="surface empty-state">
             <h3>Crea tu primera sala de estudio con amigos</h3>
             <p class="text-sm muted">Sincroniza un Pomodoro en vivo en todos los dispositivos conectados en tu Wi-Fi, chatea y compartan metas por bloque.</p>
             <button class="btn btn-primary" id="btn-create-room-empty" type="button">+ Crear sala de estudio</button>
           </div>`
    }
  `;

  body.querySelector('#btn-create-room')?.addEventListener('click', () => openCreateRoomModal(app));
  body.querySelector('#btn-create-room-empty')?.addEventListener('click', () => openCreateRoomModal(app));
  body.querySelectorAll('[data-select-room]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.activeRoomId = btn.dataset.selectRoom;
      renderLiveRoomsPane(body, app);
    });
  });

  if (!activeRoom) return;

  // Live 1-second smooth timer ticker synced to server `timer_remaining_secs`
  let localRemaining = activeRoom.timer_remaining_secs;
  const totalDur = Math.max(1, activeRoom.timer_duration_secs);
  const radius = 84;
  const circ = 2 * Math.PI * radius;

  const paintRoomClock = () => {
    const mm = String(Math.floor(Math.max(0, localRemaining) / 60)).padStart(2, '0');
    const ss = String(Math.max(0, localRemaining) % 60).padStart(2, '0');
    const dEl = document.getElementById('room-timer-digits');
    const cEl = document.getElementById('room-timer-circle');
    if (dEl) dEl.textContent = `${mm}:${ss}`;
    if (cEl) {
      const pct = Math.max(0, Math.min(1, 1 - localRemaining / totalDur));
      cEl.style.strokeDashoffset = String(circ * (1 - pct));
    }
  };
  paintRoomClock();

  if (activeRoom.timer_state !== 'idle') {
    roomTickTimer = setInterval(() => {
      if (localRemaining > 0) {
        localRemaining -= 1;
        paintRoomClock();
        if (localRemaining === 0) {
          playNotificationChime();
          showToast(`¡Bloque de sala "${activeRoom.name}" completado!`, 'success');
        }
      }
    }, 1000);
  }

  // Room timer controls
  body.querySelectorAll('[data-room-timer]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        const action = btn.dataset.roomTimer;
        const mins = btn.dataset.roomMins ? Number(btn.dataset.roomMins) : undefined;
        await api.controlRoomTimer(activeRoom.id, {
          action,
          duration_minutes: mins,
          actor_name: profile?.name,
        });
        if (action === 'start_focus') playNotificationChime();
        await app.refreshSocialOnly();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Invite QR modal
  body.querySelector('#btn-room-invite-qr')?.addEventListener('click', () => {
    const lanUrl = net?.lan_url || window.location.origin;
    const roomUrl = `${lanUrl.replace(/\/$/, '')}/#amigos`;
    openModal(
      `Invitar amigos a ${activeRoom.name}`,
      `
      <div class="stack-md" style="align-items:center;text-align:center">
        <span class="mono tag tag-accent" style="font-size:0.95rem;padding:6px 14px">${esc(activeRoom.code)}</span>
        ${net?.lan_qr_svg ? `<div class="qr-frame">${net.lan_qr_svg}</div>` : ''}
        <p class="text-sm muted" style="max-width:420px">
          Si iniciaste Ateneo con <code class="mono">--host 0.0.0.0</code>, tus amigos en el mismo Wi-Fi pueden escanear este QR para entrar a la sala con el mismo Pomodoro sincronizado en tiempo real.
        </p>
        <div class="row-gap" style="width:100%">
          <input class="input mono text-xs" readonly value="${esc(roomUrl)}" style="flex:1">
          <button class="btn btn-sm btn-primary" id="btn-copy-room-url" type="button">Copiar URL</button>
        </div>
      </div>
      `
    );
    document.getElementById('btn-copy-room-url')?.addEventListener('click', async () => {
      await navigator.clipboard.writeText(roomUrl).catch(() => {});
      showToast('Enlace de sala copiado', 'success');
    });
  });

  // Join as participant / guest
  body.querySelector('#btn-join-room-guest')?.addEventListener('click', () => {
    const m = openModal(
      'Sumar participante a la sala',
      `
      <form id="join-room-form" class="stack-md">
        <div class="field">
          <label for="jr-name">Nombre del participante</label>
          <input class="input" id="jr-name" required placeholder="ej. Camila Torres">
        </div>
        <div class="field">
          <label for="jr-goal">Meta para este bloque</label>
          <input class="input" id="jr-goal" placeholder="ej. Terminar ejercicios de dinámica">
        </div>
        <div class="row-between">
          <span></span>
          <button class="btn btn-primary" type="submit">Unir a la sala</button>
        </div>
      </form>
      `
    );
    m.querySelector('#join-room-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      await api.joinStudyRoom(activeRoom.id, {
        name: m.querySelector('#jr-name').value.trim(),
        goal: m.querySelector('#jr-goal').value.trim(),
      });
      closeModal();
      await app.refreshSocialOnly();
    });
  });

  body.querySelector('#btn-delete-room')?.addEventListener('click', async () => {
    await api.deleteStudyRoom(activeRoom.id);
    state.activeRoomId = null;
    showToast('Sala eliminada');
    await app.refreshSocialOnly();
  });

  // Add goal
  body.querySelector('#room-goal-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const inp = body.querySelector('#room-goal-input');
    const text = inp.value.trim();
    if (!text) return;
    await api.addRoomGoal(activeRoom.id, { owner_name: profile?.name, text });
    inp.value = '';
    await app.refreshSocialOnly();
  });

  // Toggle goal
  body.querySelectorAll('[data-toggle-rgoal]').forEach((chk) => {
    chk.addEventListener('change', async () => {
      await api.toggleRoomGoal(chk.dataset.toggleRgoal, chk.checked);
      await app.refreshSocialOnly();
    });
  });

  // Quick reactions
  body.querySelectorAll('[data-room-react]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      await api.postRoomMessage(activeRoom.id, {
        sender_name: profile?.name,
        sender_color: profile?.avatar_color,
        kind: 'reaction',
        body: btn.dataset.roomReact,
      });
      await app.refreshSocialOnly();
    });
  });

  // Send chat message
  body.querySelector('#room-chat-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const inp = body.querySelector('#room-chat-input');
    const text = inp.value.trim();
    if (!text) return;
    await api.postRoomMessage(activeRoom.id, {
      sender_name: profile?.name,
      sender_color: profile?.avatar_color,
      kind: 'chat',
      body: text,
    });
    inp.value = '';
    await app.refreshSocialOnly();
  });

  const msgBox = body.querySelector('#room-chat-scroll');
  if (msgBox) msgBox.scrollTop = msgBox.scrollHeight;
}

function renderActiveStudyRoom(room, profile) {
  const radius = 84;
  const circ = 2 * Math.PI * radius;
  const stateLabel =
    room.timer_state === 'focus'
      ? { cls: 'tag-sage', text: 'ENFOQUE EN VIVO' }
      : room.timer_state === 'break'
        ? { cls: 'tag-ochre', text: 'DESCANSO GRUPAL' }
        : { cls: '', text: 'LISTA PARA INICIAR' };

  return `
    <div class="study-room-grid">
      <!-- Left: Synced Pomodoro + Participants + Goals -->
      <div class="stack-md">
        <section class="surface stack-md">
          <div class="row-between">
            <div>
              <div class="row-gap">
                <span class="tag ${stateLabel.cls}">${stateLabel.text}</span>
                <span class="mono text-xs muted">${esc(room.code)} · ${esc(room.course_name)}</span>
              </div>
              <h2 style="margin-top:5px">${esc(room.name)}</h2>
            </div>
            <div class="row-gap">
              <button class="btn btn-xs" id="btn-room-invite-qr" type="button">Invitar QR Wi-Fi</button>
              <button class="btn btn-xs btn-danger-ghost" id="btn-delete-room" type="button">Cerrar sala</button>
            </div>
          </div>

          <div class="timer-face" style="padding:14px 10px">
            <div class="timer-ring-wrap" style="width:192px;height:192px">
              <svg width="192" height="192" viewBox="0 0 192 192">
                <circle cx="96" cy="96" r="${radius}" fill="none" stroke="var(--surface-subtle)" stroke-width="8"/>
                <circle id="room-timer-circle" cx="96" cy="96" r="${radius}" fill="none" stroke="${room.timer_state === 'break' ? 'var(--ochre)' : 'var(--sage)'}" stroke-width="8" stroke-linecap="round" stroke-dasharray="${circ}" stroke-dashoffset="0"/>
              </svg>
              <span class="timer-digits" id="room-timer-digits" style="font-size:2.45rem">25:00</span>
            </div>

            <div class="row-gap" style="justify-content:center">
              ${
                room.timer_state === 'idle'
                  ? `
                <button class="btn btn-sage btn-sm" data-room-timer="start_focus" data-room-mins="25" type="button">▶ Enfoque 25m</button>
                <button class="btn btn-primary btn-sm" data-room-timer="start_focus" data-room-mins="50" type="button">▶ Profundo 50m</button>
                <button class="btn btn-sm" data-room-timer="start_break" data-room-mins="5" type="button">☕ Descanso 5m</button>
              `
                  : `
                <button class="btn btn-vermilion btn-sm" data-room-timer="pause" type="button">⏸ Pausar</button>
                <button class="btn btn-sm" data-room-timer="start_break" data-room-mins="5" type="button">☕ Pasar a descanso</button>
                <button class="btn btn-sm btn-ghost" data-room-timer="reset" data-room-mins="25" type="button">Reiniciar</button>
              `
              }
            </div>
          </div>

          <!-- Participants -->
          <div style="border-top:1px solid var(--border);padding-top:14px">
            <div class="row-between" style="margin-bottom:8px">
              <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">En la sala (${room.participants.length})</span>
              <button class="btn btn-xs btn-ghost" id="btn-join-room-guest" type="button">+ Sumar amigo</button>
            </div>
            <div class="stack-sm">
              ${room.participants
                .map(
                  (p) => `
                <div class="row-between" style="padding:8px 10px;border-radius:9px;background:var(--bg-elevated);border:1px solid var(--border)">
                  <div class="row-gap">
                    <div class="avatar-circle avatar-sm" style="background:${esc(p.avatar_color)}">${esc(initials(p.name))}</div>
                    <div>
                      <div class="text-sm" style="font-weight:600">${esc(p.name)}</div>
                      <div class="text-xs muted">${esc(p.goal)}</div>
                    </div>
                  </div>
                  <span class="tag ${p.status === 'enfocado' ? 'tag-sage' : p.status === 'descanso' ? 'tag-ochre' : ''}">${esc(p.status)}</span>
                </div>
              `
                )
                .join('')}
            </div>
          </div>
        </section>

        <!-- Session Goals Checklist -->
        <section class="surface stack-md">
          <div class="row-between">
            <h3>Metas de esta sesión</h3>
            <span class="mono text-xs muted">${room.goals.filter((g) => g.done).length}/${room.goals.length} completadas</span>
          </div>
          <div class="checklist">
            ${
              room.goals.length
                ? room.goals
                    .map(
                      (g) => `
                  <label style="padding:7px 9px;border-radius:8px;background:var(--bg-elevated);border:1px solid var(--border)">
                    <input type="checkbox" ${g.done ? 'checked' : ''} data-toggle-rgoal="${esc(g.id)}">
                    <span style="flex:1">${esc(g.text)}</span>
                    <span class="tag">${esc(g.owner_name)}</span>
                  </label>
                `
                    )
                    .join('')
                : `<p class="text-xs muted">Agrega una meta concreta para mantener el foco del grupo.</p>`
            }
          </div>
          <form id="room-goal-form" class="row-gap">
            <input class="input" id="room-goal-input" placeholder="¿Qué vas a terminar en este bloque?" style="flex:1">
            <button class="btn btn-sm btn-primary" type="submit">Agregar meta</button>
          </form>
        </section>
      </div>

      <!-- Right: Real-time Room Chat + Quick Reactions -->
      <section class="surface stack-md room-chat-panel">
        <div class="row-between">
          <div>
            <h3>Chat en vivo de la sala</h3>
            <p class="text-xs muted">Sincronizado en tiempo real por SSE · escribe como ${esc(profile?.name || 'Tú')}</p>
          </div>
        </div>

        <div class="room-chat-messages" id="room-chat-scroll">
          ${room.messages
            .map((m) => {
              if (m.kind === 'system') {
                return `<div class="chat-system">${esc(m.body)}</div>`;
              }
              if (m.kind === 'reaction') {
                return `<div class="chat-reaction"><strong>${esc(m.sender_name)}</strong> reaccionó ${esc(m.body)}</div>`;
              }
              return `
                <div class="chat-msg">
                  <div class="avatar-circle avatar-sm" style="background:${esc(m.sender_color)}">${esc(initials(m.sender_name))}</div>
                  <div class="chat-bubble">
                    <div class="row-between">
                      <strong class="text-xs">${esc(m.sender_name)}</strong>
                      <span class="mono text-xs muted">${esc(m.created_at.slice(11, 16))}</span>
                    </div>
                    <p class="text-sm" style="margin-top:3px">${esc(m.body)}</p>
                  </div>
                </div>
              `;
            })
            .join('')}
        </div>

        <div class="row-gap" style="justify-content:center;padding:6px 0;border-top:1px solid var(--border)">
          <span class="text-xs muted">Reacción rápida:</span>
          ${['🔥', '💡', '☕', '🎯', '👏', '💪']
            .map((em) => `<button class="btn btn-xs" data-room-react="${em}" type="button">${em}</button>`)
            .join('')}
        </div>

        <form id="room-chat-form" class="row-gap">
          <input class="input" id="room-chat-input" placeholder="Comparte una duda, fórmula o avance…" autocomplete="off" style="flex:1">
          <button class="btn btn-primary btn-sm" type="submit">Enviar</button>
        </form>
      </section>
    </div>
  `;
}

// =============================================================================
// TAB 3: Collaborative Study Groups & Team Projects
// =============================================================================

function renderGroupsPane(body, app) {
  const groups = state.social?.study_groups || [];
  const friends = state.social?.friends || [];

  body.innerHTML = `
    <div class="row-between" style="margin-bottom:16px">
      <p class="text-sm muted">Coordina proyectos universitarios, divide entregables por integrante y comparte el resumen por WhatsApp.</p>
      <button class="btn btn-primary btn-sm" id="btn-new-group" type="button">+ Nuevo equipo / proyecto</button>
    </div>

    <div class="courses-grid">
      ${
        groups.length
          ? groups
              .map(
                (g) => `
            <article class="course-card">
              <div class="course-card-band" style="background:${esc(g.color)}"></div>
              <div class="course-card-body">
                <div class="row-between">
                  <div>
                    <span class="tag tag-accent">${esc(g.course_name || 'Proyecto')}</span>
                    <h3 style="font-size:1.12rem;margin-top:5px">${esc(g.name)}</h3>
                  </div>
                  <span class="mono grade-pill-big" style="font-size:1.05rem">${Math.round(g.progress_percent)}%</span>
                </div>

                ${g.description ? `<p class="text-xs muted">${esc(g.description)}</p>` : ''}

                <div class="progress-track">
                  <div class="progress-fill" style="width:${g.progress_percent}%;background:${esc(g.color)}"></div>
                </div>

                <div class="row-gap text-xs muted">
                  ${g.due_date ? `<span class="mono">📅 Entrega: ${esc(formatDateShortEs(g.due_date))}</span>` : ''}
                  ${g.meeting_spot ? `<span>📍 ${esc(g.meeting_spot)}</span>` : ''}
                </div>

                <div class="row-gap">
                  ${g.member_names
                    .map((m) => `<span class="tag">${esc(m)}</span>`)
                    .join('')}
                </div>

                <div class="checklist" style="margin-top:4px">
                  ${
                    g.deliverables.length
                      ? g.deliverables
                          .map(
                            (d) => `
                        <label style="padding:7px 9px;border-radius:8px;background:var(--bg-elevated);border:1px solid var(--border)">
                          <input type="checkbox" ${d.done ? 'checked' : ''} data-toggle-deliv="${esc(d.id)}">
                          <span style="flex:1">${esc(d.title)}</span>
                          <span class="tag"><span class="status-dot" style="background:${esc(d.assignee_color)}"></span>${esc(d.assignee_name)}</span>
                          <button class="btn btn-xs btn-danger-ghost" data-del-deliv="${esc(d.id)}" type="button" title="Eliminar">✕</button>
                        </label>
                      `
                          )
                          .join('')
                      : `<p class="text-xs muted">Sin entregables todavía.</p>`
                  }
                </div>

                <form class="row-gap" data-add-deliv-form="${esc(g.id)}" style="padding-top:8px;border-top:1px dashed var(--border)">
                  <input class="input" data-deliv-title placeholder="Nuevo entregable…" style="flex:1;padding:6px 9px;font-size:0.84rem" required>
                  <select class="select" data-deliv-assignee style="width:120px;padding:6px 8px;font-size:0.82rem">
                    ${g.member_names.map((m) => `<option value="${esc(m)}">${esc(m)}</option>`).join('')}
                    ${friends
                      .filter((f) => !g.member_names.includes(f.name))
                      .map((f) => `<option value="${esc(f.name)}">${esc(f.name)}</option>`)
                      .join('')}
                  </select>
                  <button class="btn btn-xs btn-primary" type="submit">+</button>
                </form>

                <div class="row-between" style="padding-top:8px;border-top:1px solid var(--border)">
                  <button class="btn btn-xs" data-share-group-wa="${esc(g.id)}" type="button">Copiar resumen WhatsApp</button>
                  <button class="btn btn-xs btn-danger-ghost" data-del-group="${esc(g.id)}" type="button">Eliminar grupo</button>
                </div>
              </div>
            </article>
          `
              )
              .join('')
          : `<div class="surface empty-state" style="grid-column:1/-1">
               <h3>Sin proyectos grupales aún</h3>
               <p class="text-sm muted">Crea un equipo para dividir entregables con tus compañeros.</p>
             </div>`
      }
    </div>
  `;

  body.querySelector('#btn-new-group')?.addEventListener('click', () => openCreateGroupModal(app));

  body.querySelectorAll('[data-toggle-deliv]').forEach((chk) => {
    chk.addEventListener('change', async () => {
      await api.updateDeliverable(chk.dataset.toggleDeliv, { done: chk.checked });
      await app.refreshSocialOnly();
    });
  });

  body.querySelectorAll('[data-del-deliv]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.preventDefault();
      e.stopPropagation();
      await api.deleteDeliverable(btn.dataset.delDeliv);
      await app.refreshSocialOnly();
    });
  });

  body.querySelectorAll('[data-add-deliv-form]').forEach((form) => {
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      const gid = form.dataset.addDelivForm;
      const title = form.querySelector('[data-deliv-title]').value.trim();
      const assignee = form.querySelector('[data-deliv-assignee]').value;
      if (!title) return;
      await api.createDeliverable(gid, { title, assignee_name: assignee });
      showToast('Entregable agregado al equipo', 'success');
      await app.refreshSocialOnly();
    });
  });

  body.querySelectorAll('[data-del-group]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      await api.deleteStudyGroup(btn.dataset.delGroup);
      showToast('Grupo eliminado');
      await app.refreshSocialOnly();
    });
  });

  body.querySelectorAll('[data-share-group-wa]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const g = groups.find((x) => x.id === btn.dataset.shareGroupWa);
      if (!g) return;
      const lines = [
        `📌 *${g.name}* (${g.course_name}) — Avance ${Math.round(g.progress_percent)}%`,
        g.due_date ? `📅 Entrega: ${g.due_date}` : null,
        g.meeting_spot ? `📍 Punto: ${g.meeting_spot}` : null,
        '',
        ...g.deliverables.map((d) => `${d.done ? '✅' : '⬜'} ${d.title} — _${d.assignee_name}_`),
      ].filter((x) => x !== null);
      await navigator.clipboard.writeText(lines.join('\n')).catch(() => {});
      showToast('Resumen del equipo copiado para WhatsApp', 'success');
    });
  });
}

// =============================================================================
// TAB 4: Weekly Focus Leaderboard & Shareable Study Packs (Notes + Flashcards)
// =============================================================================

function renderLeaderboardAndPacksPane(body, app) {
  const board = state.social?.leaderboard || [];
  const maxMins = Math.max(60, ...board.map((x) => x.weekly_study_minutes));
  const courses = state.courses || [];
  const squad = state.gamification?.squad_challenge;

  body.innerHTML = `
    <div class="stack-lg">
      ${
        squad
          ? `
        <section class="squad-challenge-card">
          <div class="row-between" style="flex-wrap:wrap;gap:12px">
            <div class="row-gap" style="gap:12px">
              <span style="font-size:2rem">🎁</span>
              <div>
                <div class="row-gap" style="gap:8px;flex-wrap:wrap">
                  <strong style="font-size:1.05rem">${esc(squad.title)}</strong>
                  <span class="tag tag-ochre mono">+${squad.reward_coins} 🪙 · +${squad.reward_xp} XP</span>
                </div>
                <p class="text-xs muted" style="margin-top:3px">${esc(squad.description)}</p>
              </div>
            </div>
            <div>
              ${
                squad.claimed
                  ? '<span class="tag tag-sage">✓ Cofre semanal reclamado</span>'
                  : squad.completed
                    ? '<button class="btn btn-primary" id="btn-claim-squad-chest" type="button">🎁 Abrir Cofre del Parche</button>'
                    : `<span class="tag tag-accent mono">${formatMinutesToDuration(squad.current_minutes)} / ${formatMinutesToDuration(squad.target_minutes)}</span>`
              }
            </div>
          </div>
          <div class="row-between" style="gap:12px;margin-top:10px">
            <div class="progress-track" style="flex:1;height:10px">
              <div class="progress-fill" style="width:${squad.progress_pct}%;background:${squad.completed ? 'var(--gradient-gold)' : 'var(--gradient-sage)'}"></div>
            </div>
            <span class="mono text-xs muted">${squad.progress_pct}% · ${squad.participants_count} integrantes</span>
          </div>
        </section>
      `
          : ''
      }

      <div class="today-grid">
        <!-- Left: Weekly Study Leaderboard, Pets & Streaks -->
        <section class="surface stack-md">
          <div class="section-head">
            <div>
              <h2>Reto semanal con amigos</h2>
              <p class="text-sm muted">Minutos de estudio enfocado, nivel, mascota y racha de tu parche.</p>
            </div>
          </div>

          <div class="stack-sm">
            ${board
              .map((entry) => {
                const medal = entry.rank === 1 ? '🥇' : entry.rank === 2 ? '🥈' : entry.rank === 3 ? '🥉' : `#${entry.rank}`;
                const pct = Math.min(100, Math.round((entry.weekly_study_minutes / maxMins) * 100));
                const petE = getPetEmoji(entry.pet_id);
                const fCls = avatarFrameClass(entry.equipped_frame);
                return `
                  <div class="leader-row ${entry.is_me ? 'is-me' : ''}">
                    <div class="row-between" style="gap:8px;flex-wrap:wrap">
                      <div class="row-gap">
                        <span style="font-size:1.1rem;width:26px;text-align:center">${medal}</span>
                        <div class="avatar-circle avatar-sm ${fCls}" style="background:${esc(entry.avatar_color)}">${esc(initials(entry.name))}</div>
                        <div>
                          <div class="row-gap" style="gap:6px">
                            <strong class="text-sm">${esc(entry.name)}</strong>
                            <span class="tag mono" style="font-size:0.68rem">Nv.${entry.level || 1} ${petE}</span>
                          </div>
                          <div class="text-xs muted">🔥 Racha ${entry.streak_days} día(s)</div>
                        </div>
                      </div>
                      <div class="row-gap">
                        <span class="mono tag tag-accent">${formatMinutesToDuration(entry.weekly_study_minutes)}</span>
                        ${
                          !entry.is_me
                            ? `<button class="btn btn-xs" data-lb-nudge="${esc(entry.id)}" type="button" title="Enviar ánimo de racha">🔥 Ánimo</button>`
                            : ''
                        }
                      </div>
                    </div>
                    <div class="progress-track" style="margin-top:8px">
                      <div class="progress-fill" style="width:${pct}%;background:${esc(entry.avatar_color)}"></div>
                    </div>
                  </div>
                `;
              })
              .join('')}
          </div>
        </section>

        <!-- Right: Shareable Study Packs (Notes + Flashcards) -->
        <section class="surface stack-md">
          <div>
            <h2>Intercambiar packs de estudio</h2>
            <p class="text-sm muted">Comparte tus apuntes y tarjetas de memoria con un amigo en un solo código, o importa los suyos al instante.</p>
          </div>

        <form id="export-pack-form" class="stack-sm" style="padding:14px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
          <strong class="text-sm">Crear pack para compartir</strong>
          <div class="stack-sm">
            <div class="field">
              <label for="pack-course-sel">Materia</label>
              <select class="select" id="pack-course-sel">
                <option value="">Todas mis materias</option>
                ${courses.map((c) => `<option value="${esc(c.name)}">${esc(c.name)}</option>`).join('')}
              </select>
            </div>
            <div class="field">
              <label for="pack-title-inp">Título del pack</label>
              <input class="input" id="pack-title-inp" placeholder="ej. Pack Parcial 2 Cálculo">
            </div>
          </div>
          <button class="btn btn-primary btn-sm" type="submit">Generar código de pack</button>
          <div id="export-pack-result"></div>
        </form>

        <form id="import-pack-form" class="stack-sm" style="padding:14px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
          <strong class="text-sm">Importar pack de un amigo</strong>
          <textarea class="textarea mono text-xs" id="import-pack-token" rows="3" placeholder="Pega aquí el código ATENEOPACK1:... que te compartió tu amigo"></textarea>
          <button class="btn btn-sage btn-sm" type="submit">Importar apuntes y tarjetas</button>
        </form>
      </section>
      </div>
    </div>
  `;

  body.querySelector('#btn-claim-squad-chest')?.addEventListener('click', async () => {
    try {
      const res = await api.claimSquadChallenge();
      state.gamification = res.overview;
      burstConfetti({ count: 70 });
      celebrateRewardResult(res);
      showToast(`🎁 ¡Cofre del Parche abierto! +${res.delta_coins} 🪙 · +${res.delta_xp} XP`, 'success');
      app.renderCurrent();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelectorAll('[data-lb-nudge]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      await api.nudgeFriend(btn.dataset.lbNudge, '¡No pierdas la racha hoy! 🔥 Te espero en una sala Lofi');
      playSfx('check');
      playNotificationChime();
      showToast('¡Toque de racha enviado! 🔥', 'success');
    });
  });

  body.querySelector('#export-pack-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const course_name = body.querySelector('#pack-course-sel').value;
    const title = body.querySelector('#pack-title-inp').value.trim();
    try {
      const res = await api.exportStudyPack({
        title: title || undefined,
        course_name: course_name || undefined,
      });
      const out = body.querySelector('#export-pack-result');
      out.innerHTML = `
        <div class="stack-sm" style="margin-top:8px">
          <div class="alert-banner alert-success" style="margin:0">
            Pack listo: <strong>${res.payload.notes.length} apunte(s)</strong> y <strong>${res.payload.flashcards.length} flashcard(s)</strong>.
          </div>
          <div class="row-gap">
            <input class="input mono text-xs" readonly value="${esc(res.token)}" id="generated-pack-code" style="flex:1">
            <button class="btn btn-xs btn-primary" id="btn-copy-pack-code" type="button">Copiar</button>
          </div>
        </div>
      `;
      out.querySelector('#btn-copy-pack-code')?.addEventListener('click', async () => {
        await navigator.clipboard.writeText(res.token).catch(() => {});
        showToast('Código del pack copiado', 'success');
      });
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelector('#import-pack-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const token = body.querySelector('#import-pack-token').value.trim();
    if (!token) return;
    try {
      const res = await api.importStudyPack(token);
      body.querySelector('#import-pack-token').value = '';
      showToast(
        `Importado "${res.title}" de ${res.author_name}: ${res.notes_imported} apuntes y ${res.flashcards_imported} flashcards`,
        'success'
      );
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

// =============================================================================
// Modals: Share Card, Import Friend, Friend Editor, Meetup, Profile, Group, Room
// =============================================================================

async function openMyShareCardModal(app) {
  try {
    const card = await api.getShareCard();
    const prof = state.social?.profile;
    const vis = prof?.schedule_visibility || 'friends';
    const pubId = prof?.username || card.payload.friend_code;
    const directViewUrl = `${window.location.origin}/#ver-horario/${encodeURIComponent(pubId)}`;
    const m = openModal(
      'Compartir mi horario y huecos con amigos',
      `
      <div class="stack-md">
        <div class="row-gap" style="align-items:center;padding:16px;border-radius:12px;background:var(--bg-elevated);border:1px solid var(--border)">
          ${card.qr_svg ? `<div class="qr-frame">${card.qr_svg}</div>` : ''}
          <div class="stack-sm" style="flex:1;min-width:200px;align-items:flex-start">
            <div class="row-gap" style="flex-wrap:wrap">
              ${prof?.username ? `<span class="mono tag tag-accent">@${esc(prof.username)}</span>` : ''}
              <span class="mono tag">${esc(card.payload.friend_code)}</span>
            </div>
            <h3>${esc(card.payload.name)}</h3>
            <p class="text-xs muted">${card.payload.blocks.length} bloques de horario incluidos · ${esc(card.payload.major)}</p>
            <p class="text-xs muted">Tus amigos pueden conectarse contigo buscando tu <strong>@usuario</strong> o abriendo tu enlace directo para ver tus huecos libres.</p>
          </div>
        </div>

        <div class="field">
          <label for="share-vis-sel">¿Qué pueden ver tus amigos de tu horario?</label>
          <select class="select" id="share-vis-sel">
            ${Object.entries(VISIBILITY_META)
              .map(([k, v]) => `<option value="${k}" ${vis === k ? 'selected' : ''}>${v.label}</option>`)
              .join('')}
          </select>
        </div>

        <div class="field">
          <label>Enlace directo de solo lectura (horario + huecos libres)</label>
          <div class="row-gap">
            <input class="input mono text-xs" readonly value="${esc(directViewUrl)}" style="flex:1">
            <button class="btn btn-sm btn-sage" id="btn-copy-direct-url" type="button">Copiar enlace</button>
          </div>
        </div>

        <div class="field">
          <label>Código portable de horario (funciona incluso sin servidor compartido)</label>
          <div class="row-gap">
            <input class="input mono text-xs" id="my-share-token-inp" readonly value="${esc(card.token)}" style="flex:1">
            <button class="btn btn-sm btn-primary" id="btn-copy-share-token" type="button">Copiar código</button>
          </div>
        </div>
        <div class="row-between">
          <a class="btn btn-sm" href="https://wa.me/?text=${encodeURIComponent(`¡Mira mi horario y nuestros huecos libres en Ateneo!\n\nEnlace: ${directViewUrl}\nCódigo: ${card.token}`)}" target="_blank" rel="noopener">Enviar por WhatsApp</a>
          <button class="btn btn-sm" id="btn-close-share" type="button">Cerrar</button>
        </div>
      </div>
      `,
      { wide: true }
    );
    m.querySelector('#share-vis-sel')?.addEventListener('change', async (e) => {
      await api.updateProfile({ schedule_visibility: e.target.value });
      showToast('Privacidad del horario guardada', 'success');
      if (app) await app.refreshSocialOnly();
    });
    m.querySelector('#btn-close-share')?.addEventListener('click', closeModal);
    m.querySelector('#btn-copy-direct-url')?.addEventListener('click', async () => {
      await navigator.clipboard.writeText(directViewUrl).catch(() => {});
      showToast('Enlace directo copiado', 'success');
    });
    m.querySelector('#btn-copy-share-token')?.addEventListener('click', async () => {
      await navigator.clipboard.writeText(card.token).catch(() => {});
      showToast('Código ATENEO1 copiado al portapapeles', 'success');
    });
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function openImportFriendModal(app) {
  const m = openModal(
    'Importar amigo desde código o enlace',
    `
    <form id="import-friend-form" class="stack-md">
      <p class="text-sm muted">Pega el código <code class="mono">ATENEO1:...</code> o enlace compartido por tu amigo para importar automáticamente su perfil y horario semanal completo.</p>
      <div class="field">
        <label for="imp-friend-token">Código compartido</label>
        <textarea class="textarea mono text-xs" id="imp-friend-token" rows="4" required placeholder="ATENEO1:eyJ2ZXJzaW9uIjox..."></textarea>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-imp-fr">Cancelar</button>
          <button class="btn btn-primary" type="submit">Importar amigo y horario</button>
        </div>
      </div>
    </form>
    `
  );
  m.querySelector('#btn-cancel-imp-fr').addEventListener('click', closeModal);
  m.querySelector('#import-friend-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const fr = await api.importFriendToken(m.querySelector('#imp-friend-token').value.trim());
      closeModal();
      if (state.selectedFriendIds && !state.selectedFriendIds.includes(fr.id)) {
        state.selectedFriendIds.push(fr.id);
      }
      showToast(`${fr.name} agregado con ${fr.blocks.length} bloques de horario`, 'success');
      await app.refreshSocialOnly();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openFriendEditorModal(friend, app) {
  const isEdit = Boolean(friend);
  const f = friend || {
    name: '',
    major: '',
    university: '',
    avatar_color: PALETTE[2],
    status: 'disponible',
    status_message: '',
    blocks: [],
  };
  const blocksText = (f.blocks || [])
    .map((b) => `${DAYS_ES[b.day_of_week]} ${b.start_time}-${b.end_time} ${b.title}${b.room ? ` ${b.room}` : ''}`)
    .join('\n');

  const m = openModal(
    isEdit ? `Editar amigo: ${f.name}` : 'Agregar nuevo amigo',
    `
    <form id="friend-editor-form" class="stack-md">
      <div class="form-grid">
        <div class="field">
          <label for="fr-name">Nombre</label>
          <input class="input" id="fr-name" required value="${esc(f.name)}" placeholder="ej. Santiago Gómez">
        </div>
        <div class="field">
          <label for="fr-major">Carrera</label>
          <input class="input" id="fr-major" value="${esc(f.major)}" placeholder="ej. Ingeniería Industrial">
        </div>
        <div class="field">
          <label for="fr-status">Estado actual</label>
          <select class="select" id="fr-status">
            ${Object.entries(STATUS_META)
              .map(([k, v]) => `<option value="${k}" ${f.status === k ? 'selected' : ''}>${v.label}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="fr-msg">Frase de estado</label>
          <input class="input" id="fr-msg" value="${esc(f.status_message)}" placeholder="ej. En la cafetería estudiando">
        </div>
        <div class="field span-2">
          <label>Color de avatar</label>
          <div class="row-gap" id="fr-colors">
            ${PALETTE.map(
              (c) => `<button type="button" data-fcolor="${c}" style="width:24px;height:24px;border-radius:50%;border:2px solid ${c === f.avatar_color ? 'var(--ink)' : 'transparent'};background:${c};cursor:pointer"></button>`
            ).join('')}
          </div>
          <input type="hidden" id="fr-color" value="${esc(f.avatar_color)}">
        </div>
        <div class="field span-2">
          <label for="fr-sched-text">Horario del amigo (una línea por clase — o sube una captura de imagen abajo)</label>
          <textarea class="textarea mono text-xs" id="fr-sched-text" rows="5" placeholder="Lunes y Miércoles 07:00-09:00 Cálculo Diferencial Salón 302&#10;Martes 10:00-12:00 Programación Lab 401">${esc(blocksText)}</textarea>
        </div>
        <div class="field span-2">
          <label for="fr-sched-img">O subir captura / archivo del horario de este amigo (imagen, PDF o Excel)</label>
          <input class="input" type="file" id="fr-sched-img" accept="image/*,.png,.jpg,.jpeg,.webp,.pdf,.xlsx,.csv,.ics">
        </div>
      </div>

      <div class="row-between" style="padding-top:10px;border-top:1px solid var(--border)">
        ${isEdit ? `<button class="btn btn-danger-ghost" id="btn-del-friend" type="button">Eliminar amigo</button>` : '<span></span>'}
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-fr">Cancelar</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Guardar cambios' : 'Crear amigo'}</button>
        </div>
      </div>
    </form>
    `,
    { wide: true }
  );

  m.querySelectorAll('[data-fcolor]').forEach((btn) => {
    btn.addEventListener('click', () => {
      m.querySelector('#fr-color').value = btn.dataset.fcolor;
      m.querySelectorAll('[data-fcolor]').forEach((x) => {
        x.style.borderColor = x === btn ? 'var(--ink)' : 'transparent';
      });
    });
  });

  m.querySelector('#btn-cancel-fr').addEventListener('click', closeModal);
  m.querySelector('#btn-del-friend')?.addEventListener('click', async () => {
    await api.deleteFriend(f.id);
    closeModal();
    showToast('Amigo eliminado');
    await app.refreshSocialOnly();
  });

  m.querySelector('#friend-editor-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const basePayload = {
      name: m.querySelector('#fr-name').value.trim(),
      major: m.querySelector('#fr-major').value.trim(),
      status: m.querySelector('#fr-status').value,
      status_message: m.querySelector('#fr-msg').value.trim(),
      avatar_color: m.querySelector('#fr-color').value,
    };
    const schedText = m.querySelector('#fr-sched-text').value.trim();

    try {
      let saved;
      if (isEdit) {
        saved = await api.updateFriend(f.id, basePayload);
      } else {
        saved = await api.createFriend(basePayload);
        if (state.selectedFriendIds) state.selectedFriendIds.push(saved.id);
      }
      const imgFile = m.querySelector('#fr-sched-img')?.files?.[0];
      if (imgFile) {
        await api.importFriendScheduleUpload(saved.id, imgFile, true);
      } else if (schedText) {
        await api.importFriendScheduleText(saved.id, schedText, true);
      }
      closeModal();
      showToast(isEdit ? 'Amigo actualizado' : `${saved.name} agregado a tu círculo`, 'success');
      await app.refreshSocialOnly();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openMeetupModal(slot, friends, app) {
  const defaultTitle =
    slot.kind === 'almuerzo'
      ? `Almuerzo con ${friends.map((f) => f.name.split(' ')[0]).join(' y ')}`
      : `Sesión de estudio con ${friends.map((f) => f.name.split(' ')[0]).join(' y ')}`;

  const m = openModal(
    `Agendar quedada · ${slot.day_name} ${slot.start_time}–${slot.end_time}`,
    `
    <form id="meetup-form" class="stack-md">
      <div class="alert-banner alert-success" style="margin:0">
        Todos libres (${slot.participant_names.join(', ')}) · ${formatMinutesToDuration(slot.duration_minutes)} disponibles.
      </div>
      <div class="form-grid">
        <div class="field span-2">
          <label for="mt-title">Plan / Título</label>
          <input class="input" id="mt-title" required value="${esc(defaultTitle)}">
        </div>
        <div class="field">
          <label for="mt-start">Inicio</label>
          <input class="input mono" type="time" id="mt-start" required value="${esc(slot.start_time)}">
        </div>
        <div class="field">
          <label for="mt-end">Fin</label>
          <input class="input mono" type="time" id="mt-end" required value="${esc(slot.end_time)}">
        </div>
        <div class="field span-2">
          <label for="mt-loc">Punto de encuentro</label>
          <input class="input" id="mt-loc" value="${slot.kind === 'almuerzo' ? 'Cafetería Central' : 'Biblioteca · Sala Grupal'}" placeholder="ej. Biblioteca Central piso 2">
        </div>
        <div class="field span-2">
          <label for="mt-notes">Notas</label>
          <input class="input" id="mt-notes" placeholder="ej. Traer apuntes de derivadas o portátil">
        </div>
      </div>
      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-mt">Cancelar</button>
        <button class="btn btn-sage" type="submit">Confirmar y generar invitación</button>
      </div>
    </form>
    `
  );

  m.querySelector('#btn-cancel-mt').addEventListener('click', closeModal);
  m.querySelector('#meetup-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const res = await api.scheduleMeetup({
        title: m.querySelector('#mt-title').value.trim(),
        day_of_week: slot.day_of_week,
        start_time: m.querySelector('#mt-start').value,
        end_time: m.querySelector('#mt-end').value,
        location: m.querySelector('#mt-loc').value.trim(),
        notes: m.querySelector('#mt-notes').value.trim(),
        friend_ids: friends.map((f) => f.id),
      });
      await app.refreshAll();
      m.innerHTML = `
        <div class="stack-md">
          <div class="alert-banner alert-success" style="margin:0">
            <strong>¡Quedada agendada en Ateneo!</strong> Comparte la invitación al grupo en 1 clic:
          </div>
          <pre class="mono text-xs" style="white-space:pre-wrap;padding:12px;border-radius:10px;background:var(--bg-elevated);border:1px solid var(--border);margin:0">${esc(res.whatsapp_text)}</pre>
          <div class="sync-platforms-grid">
            <a class="btn btn-sm btn-sage" href="${esc(res.whatsapp_url)}" target="_blank" rel="noopener">Enviar por WhatsApp</a>
            <button class="btn btn-sm" id="btn-copy-wa-text" type="button">Copiar texto</button>
            <a class="btn btn-sm btn-primary" href="${esc(res.calendar_links.ics_download_url)}" download>Descargar .ics</a>
            <a class="btn btn-sm" href="${esc(res.calendar_links.google_calendar_url)}" target="_blank" rel="noopener">Google Calendar</a>
          </div>
        </div>
      `;
      m.querySelector('#btn-copy-wa-text')?.addEventListener('click', async () => {
        await navigator.clipboard.writeText(res.whatsapp_text).catch(() => {});
        showToast('Invitación copiada', 'success');
      });
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openProfileModal(profile, app) {
  const m = openModal(
    'Tu perfil académico y estado',
    `
    <form id="profile-form" class="stack-md">
      <div class="form-grid">
        <div class="field">
          <label for="pr-name">Tu nombre</label>
          <input class="input" id="pr-name" required value="${esc(profile.name)}">
        </div>
        <div class="field">
          <label for="pr-univ">Universidad / Facultad</label>
          <input class="input" id="pr-univ" value="${esc(profile.university)}">
        </div>
        <div class="field">
          <label for="pr-major">Carrera</label>
          <input class="input" id="pr-major" value="${esc(profile.major)}">
        </div>
        <div class="field">
          <label for="pr-goal">Meta semanal de estudio (minutos)</label>
          <input class="input mono" type="number" min="60" max="4200" step="30" id="pr-goal" value="${profile.weekly_goal_minutes}">
        </div>
        <div class="field">
          <label for="pr-status">Estado visible</label>
          <select class="select" id="pr-status">
            ${Object.entries(STATUS_META)
              .map(([k, v]) => `<option value="${k}" ${profile.status === k ? 'selected' : ''}>${v.label}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="pr-msg">Mensaje de estado</label>
          <input class="input" id="pr-msg" value="${esc(profile.status_message)}">
        </div>
        <div class="field span-2">
          <label for="pr-vis">Visibilidad de mi horario para amigos</label>
          <select class="select" id="pr-vis">
            ${Object.entries(VISIBILITY_META)
              .map(([k, v]) => `<option value="${k}" ${(profile.schedule_visibility || 'friends') === k ? 'selected' : ''}>${v.label}</option>`)
              .join('')}
          </select>
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-pr">Cancelar</button>
          <button class="btn btn-primary" type="submit">Guardar perfil</button>
        </div>
      </div>
    </form>
    `
  );
  m.querySelector('#btn-cancel-pr').addEventListener('click', closeModal);
  m.querySelector('#profile-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    await api.updateProfile({
      name: m.querySelector('#pr-name').value.trim(),
      university: m.querySelector('#pr-univ').value.trim(),
      major: m.querySelector('#pr-major').value.trim(),
      weekly_goal_minutes: Number(m.querySelector('#pr-goal').value) || 300,
      status: m.querySelector('#pr-status').value,
      status_message: m.querySelector('#pr-msg').value.trim(),
      schedule_visibility: m.querySelector('#pr-vis').value,
    });
    closeModal();
    showToast('Perfil actualizado', 'success');
    await app.refreshAll();
  });
}

function openCreateRoomModal(app) {
  const courses = state.courses || [];
  const friends = state.social?.friends || [];
  const m = openModal(
    'Crear sala de estudio en vivo',
    `
    <form id="new-room-form" class="stack-md">
      <div class="field">
        <label for="rm-name">Nombre de la sala</label>
        <input class="input" id="rm-name" required placeholder="ej. Repaso nocturno de Física">
      </div>
      <div class="form-grid">
        <div class="field">
          <label for="rm-course">Materia principal</label>
          <select class="select" id="rm-course">
            <option value="Estudio general">Estudio general</option>
            ${courses.map((c) => `<option value="${esc(c.name)}">${esc(c.name)}</option>`).join('')}
          </select>
        </div>
        <div class="field">
          <label for="rm-mins">Bloque Pomodoro inicial (min)</label>
          <select class="select" id="rm-mins">
            <option value="25" selected>25 minutos</option>
            <option value="50">50 minutos (Deep Work)</option>
            <option value="45">45 minutos</option>
          </select>
        </div>
      </div>
      <div class="field">
        <label>Invitar amigos a la sala</label>
        <div class="row-gap">
          ${friends
            .map(
              (f) => `
            <label class="tag" style="cursor:pointer">
              <input type="checkbox" value="${esc(f.id)}" name="rm-inv" checked> ${esc(f.name)}
            </label>
          `
            )
            .join('')}
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-rm">Cancelar</button>
          <button class="btn btn-primary" type="submit">Crear sala</button>
        </div>
      </div>
    </form>
    `
  );
  m.querySelector('#btn-cancel-rm').addEventListener('click', closeModal);
  m.querySelector('#new-room-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const invited = Array.from(m.querySelectorAll('input[name="rm-inv"]:checked')).map((x) => x.value);
    const created = await api.createStudyRoom({
      name: m.querySelector('#rm-name').value.trim(),
      course_name: m.querySelector('#rm-course').value,
      duration_minutes: Number(m.querySelector('#rm-mins').value) || 25,
      invited_friends: invited,
    });
    state.activeRoomId = created.id;
    closeModal();
    showToast(`Sala ${created.code} lista`, 'success');
    await app.refreshSocialOnly();
  });
}

function openCreateGroupModal(app) {
  const courses = state.courses || [];
  const friends = state.social?.friends || [];
  const m = openModal(
    'Nuevo proyecto o grupo de estudio',
    `
    <form id="new-grp-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="grp-name">Nombre del equipo / proyecto</label>
          <input class="input" id="grp-name" required placeholder="ej. Proyecto Final Compiladores">
        </div>
        <div class="field">
          <label for="grp-course">Materia</label>
          <select class="select" id="grp-course">
            <option value="Proyecto universitario">Proyecto universitario</option>
            ${courses.map((c) => `<option value="${esc(c.name)}">${esc(c.name)}</option>`).join('')}
          </select>
        </div>
        <div class="field">
          <label for="grp-due">Fecha de entrega</label>
          <input class="input mono" type="date" id="grp-due">
        </div>
        <div class="field span-2">
          <label for="grp-spot">Lugar de reunión habitual</label>
          <input class="input" id="grp-spot" placeholder="ej. Biblioteca Central · Sala 3">
        </div>
        <div class="field span-2">
          <label for="grp-desc">Descripción</label>
          <textarea class="textarea" id="grp-desc" rows="2"></textarea>
        </div>
        <div class="field span-2">
          <label>Integrantes</label>
          <div class="row-gap">
            <span class="tag tag-accent">Yo</span>
            ${friends
              .map(
                (f) => `
              <label class="tag" style="cursor:pointer">
                <input type="checkbox" value="${esc(f.name)}" name="grp-mem"> ${esc(f.name)}
              </label>
            `
              )
              .join('')}
          </div>
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-grp">Cancelar</button>
          <button class="btn btn-primary" type="submit">Crear equipo</button>
        </div>
      </div>
    </form>
    `
  );
  m.querySelector('#btn-cancel-grp').addEventListener('click', closeModal);
  m.querySelector('#new-grp-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const members = ['Yo', ...Array.from(m.querySelectorAll('input[name="grp-mem"]:checked')).map((x) => x.value)];
    await api.createStudyGroup({
      name: m.querySelector('#grp-name').value.trim(),
      course_name: m.querySelector('#grp-course').value,
      due_date: m.querySelector('#grp-due').value || null,
      meeting_spot: m.querySelector('#grp-spot').value.trim(),
      description: m.querySelector('#grp-desc').value.trim(),
      member_names: members,
    });
    closeModal();
    showToast('Equipo de proyecto creado', 'success');
    await app.refreshSocialOnly();
  });
}

// =============================================================================
// New Modals: Connect Registered User, Friend Schedule Viewer, Friend Circle,
// and Friend Schedule Assignment ("Socializar" / "Trabajo en grupo" / "Estudio")
// =============================================================================

async function openConnectUserModal(app) {
  const m = openModal(
    'Conectar con amigos registrados en Ateneo',
    `
    <div class="stack-md">
      <p class="text-sm muted">Busca un compañero por su <strong>@usuario</strong>, nombre o código <code class="mono">ATENEO-XXXX</code>. Al conectarse, sus horarios se sincronizan automáticamente en vivo (respetando su privacidad) para encontrar huecos libres.</p>
      <div class="row-gap">
        <input class="input" id="cu-search-inp" placeholder="Buscar @usuario, nombre o carrera…" style="flex:1" autofocus>
        <button class="btn btn-primary btn-sm" id="cu-direct-connect" type="button">Conectar exacto</button>
      </div>
      <div id="cu-results" class="stack-sm">
        <p class="text-xs muted">Cargando cuentas registradas…</p>
      </div>
    </div>
    `
  );

  const resBox = m.querySelector('#cu-results');
  const inp = m.querySelector('#cu-search-inp');

  const loadList = async (q = '') => {
    try {
      const users = await api.searchUsers(q);
      if (!users.length) {
        resBox.innerHTML = `<div class="empty-state" style="padding:20px"><p class="text-sm muted">No se encontraron otras cuentas registradas${q ? ` para “${esc(q)}”` : ''}. Pide a tus amigos que creen su cuenta con usuario y contraseña o importa su código ATENEO1.</p></div>`;
        return;
      }
      resBox.innerHTML = users
        .map(
          (u) => `
        <div class="row-between" style="padding:10px 12px;border-radius:10px;border:1px solid var(--border);background:var(--bg-elevated)">
          <div class="row-gap">
            <div class="avatar-circle avatar-sm" style="background:${esc(u.avatar_color)}">${esc(initials(u.display_name))}</div>
            <div>
              <div class="row-gap" style="gap:6px">
                <strong class="text-sm">${esc(u.display_name)}</strong>
                <span class="mono tag tag-accent">@${esc(u.username)}</span>
              </div>
              <div class="text-xs muted">${esc(u.major || 'Estudiante')} · ${u.schedule_visibility === 'private' ? 'Horario privado' : `${u.blocks_count} clases visibles`}</div>
            </div>
          </div>
          ${
            u.already_friend
              ? `<span class="tag tag-sage">✓ Conectado</span>`
              : `<button class="btn btn-xs btn-primary" data-cu-add="${esc(u.username)}" type="button">Conectar</button>`
          }
        </div>
      `
        )
        .join('');
      resBox.querySelectorAll('[data-cu-add]').forEach((btn) => {
        btn.addEventListener('click', async () => {
          try {
            const fr = await api.connectUserFriend(btn.dataset.cuAdd);
            if (state.selectedFriendIds && !state.selectedFriendIds.includes(fr.id)) {
              state.selectedFriendIds.push(fr.id);
            }
            showToast(`¡${fr.name} conectado con horario en vivo!`, 'success');
            await app.refreshSocialOnly();
            loadList(inp.value.trim());
          } catch (err) {
            showToast(err.message, 'error');
          }
        });
      });
    } catch (err) {
      resBox.innerHTML = `<div class="alert-banner alert-danger">${esc(err.message)}</div>`;
    }
  };

  let timer = null;
  inp.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(() => loadList(inp.value.trim()), 180);
  });

  m.querySelector('#cu-direct-connect')?.addEventListener('click', async () => {
    const val = inp.value.trim();
    if (!val) return;
    try {
      const fr = await api.connectUserFriend(val);
      if (state.selectedFriendIds && !state.selectedFriendIds.includes(fr.id)) {
        state.selectedFriendIds.push(fr.id);
      }
      closeModal();
      showToast(`¡${fr.name} conectado con horario en vivo!`, 'success');
      await app.refreshSocialOnly();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  loadList('');
}

function openFriendScheduleModal(friend, app) {
  const blocks = friend.blocks || [];
  // Compute friend's individual free gaps (07:00 - 21:00) Mon-Sat
  const freeByDay = [];
  for (let d = 1; d <= 6; d++) {
    const busy = blocks
      .filter((b) => b.day_of_week === d)
      .map((b) => [Math.max(420, timeToMinutes(b.start_time)), Math.min(1260, timeToMinutes(b.end_time))])
      .filter(([s, e]) => e > s)
      .sort((a, b) => a[0] - b[0]);
    const merged = [];
    for (const [s, e] of busy) {
      if (merged.length && s <= merged[merged.length - 1][1]) {
        merged[merged.length - 1][1] = Math.max(merged[merged.length - 1][1], e);
      } else {
        merged.push([s, e]);
      }
    }
    let cur = 420;
    for (const [s, e] of merged) {
      if (s - cur >= 60) freeByDay.push({ day: d, s: cur, e: s });
      cur = Math.max(cur, e);
    }
    if (1260 - cur >= 60) freeByDay.push({ day: d, s: cur, e: 1260 });
  }
  const fmtM = (m) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;

  const m = openModal(
    `Horario de ${friend.name}${friend.linked_username ? ` (@${friend.linked_username})` : ''}`,
    `
    <div class="stack-md">
      <div class="row-between" style="flex-wrap:wrap;gap:10px">
        <div class="row-gap">
          <div class="avatar-circle" style="background:${esc(friend.avatar_color)}">${esc(initials(friend.name))}</div>
          <div>
            <strong>${esc(friend.name)}</strong>
            <div class="text-xs muted">${esc(friend.major || 'Estudiante')} · ${blocks.length} bloques${friend.schedule_visibility === 'busy_only' ? ' · Modo solo disponibilidad' : ''}</div>
          </div>
        </div>
        <div class="row-gap">
          <button class="btn btn-sm btn-sage" id="btn-fs-assign" type="button">+ Asignar horario con ${esc(friend.name.split(' ')[0])}</button>
          <button class="btn btn-sm btn-primary" id="btn-fs-match" type="button">Cruzar huecos conmigo</button>
        </div>
      </div>

      ${
        friend.schedule_visibility === 'private'
          ? `<div class="alert-banner alert-warn" style="margin:0">${esc(friend.name)} tiene su horario configurado como privado.</div>`
          : blocks.length
            ? renderMiniWeeklyGrid(blocks)
            : `<div class="empty-state" style="padding:28px"><p class="text-sm muted">Este amigo aún no tiene bloques de horario cargados.</p></div>`
      }

      ${
        friend.schedule_visibility !== 'private'
          ? `
        <div class="stack-sm">
          <strong class="text-sm">Huecos libres de ${esc(friend.name.split(' ')[0])} (≥ 1 h)</strong>
          <div class="chips-row">
            ${freeByDay
              .slice(0, 12)
              .map(
                (g) => `<span class="tag tag-sage">${DAYS_SHORT_ES[g.day]} ${fmtM(g.s)}–${fmtM(g.e)}</span>`
              )
              .join('')}
          </div>
        </div>
      `
          : ''
      }
    </div>
    `,
    { wide: true }
  );

  m.querySelector('#btn-fs-assign')?.addEventListener('click', () => {
    closeModal();
    openAssignmentModal(null, [friend], app, 'socializar');
  });
  m.querySelector('#btn-fs-match')?.addEventListener('click', () => {
    state.activeCircleId = null;
    state.selectedFriendIds = [friend.id];
    state.socialTab = 'circulo';
    closeModal();
    app.renderCurrent();
  });
}

function openFriendCircleModal(circle, app) {
  const isEdit = Boolean(circle);
  const friends = state.social?.friends || [];
  const c = circle || {
    name: '',
    description: '',
    color: PALETTE[1],
    friend_ids: state.selectedFriendIds || [],
  };

  const m = openModal(
    isEdit ? `Editar grupo: ${c.name}` : 'Crear grupo de amigos (para ver huecos juntos)',
    `
    <form id="circle-form" class="stack-md">
      <div class="field">
        <label for="fc-name">Nombre del grupo</label>
        <input class="input" id="fc-name" required value="${esc(c.name)}" placeholder="ej. Parche de Ingeniería, Grupo Almuerzo, Equipo Cálculo">
      </div>
      <div class="field">
        <label for="fc-desc">Descripción (opcional)</label>
        <input class="input" id="fc-desc" value="${esc(c.description)}" placeholder="ej. Amigos con los que almuerzo o estudio">
      </div>
      <div class="field">
        <label>Color identificador</label>
        <div class="row-gap" id="fc-colors">
          ${PALETTE.map(
            (col) => `<button type="button" data-ccol="${col}" style="width:24px;height:24px;border-radius:50%;border:2px solid ${col === c.color ? 'var(--ink)' : 'transparent'};background:${col};cursor:pointer"></button>`
          ).join('')}
        </div>
        <input type="hidden" id="fc-color" value="${esc(c.color)}">
      </div>
      <div class="field">
        <label>Amigos que pertenecen a este grupo</label>
        <div class="stack-sm">
          ${
            friends.length
              ? friends
                  .map(
                    (f) => `
                  <label class="toggle-chip" style="border-radius:10px;padding:8px 11px">
                    <input type="checkbox" name="fc-member" value="${esc(f.id)}" ${c.friend_ids.includes(f.id) ? 'checked' : ''}>
                    <span class="avatar-dot-inline" style="background:${esc(f.avatar_color)}">${esc(initials(f.name))}</span>
                    <span>${esc(f.name)}</span>
                    <span class="text-xs muted" style="margin-left:auto">${f.blocks.length} clases</span>
                  </label>
                `
                  )
                  .join('')
              : `<p class="text-xs muted">Primero agrega amigos a tu círculo.</p>`
          }
        </div>
      </div>
      <div class="row-between" style="padding-top:10px;border-top:1px solid var(--border)">
        ${isEdit ? `<button class="btn btn-danger-ghost" id="btn-del-circle" type="button">Eliminar grupo</button>` : '<span></span>'}
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-circle">Cancelar</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Guardar cambios' : 'Crear grupo'}</button>
        </div>
      </div>
    </form>
    `
  );

  m.querySelectorAll('[data-ccol]').forEach((btn) => {
    btn.addEventListener('click', () => {
      m.querySelector('#fc-color').value = btn.dataset.ccol;
      m.querySelectorAll('[data-ccol]').forEach((x) => {
        x.style.borderColor = x === btn ? 'var(--ink)' : 'transparent';
      });
    });
  });

  m.querySelector('#btn-cancel-circle')?.addEventListener('click', closeModal);
  m.querySelector('#btn-del-circle')?.addEventListener('click', async () => {
    await api.deleteFriendCircle(c.id);
    if (state.activeCircleId === c.id) state.activeCircleId = null;
    closeModal();
    showToast('Grupo de amigos eliminado');
    await app.refreshSocialOnly();
  });

  m.querySelector('#circle-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const memberIds = Array.from(m.querySelectorAll('input[name="fc-member"]:checked')).map((x) => x.value);
    const payload = {
      name: m.querySelector('#fc-name').value.trim(),
      description: m.querySelector('#fc-desc').value.trim(),
      color: m.querySelector('#fc-color').value,
      friend_ids: memberIds,
    };
    try {
      const saved = isEdit
        ? await api.updateFriendCircle(c.id, payload)
        : await api.createFriendCircle(payload);
      state.activeCircleId = saved.id;
      state.selectedFriendIds = saved.friend_ids;
      closeModal();
      showToast(isEdit ? 'Grupo actualizado' : `Grupo "${saved.name}" creado`, 'success');
      await app.refreshSocialOnly();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openAssignmentModal(slot, preselectedFriends, app, initialPurpose = 'socializar') {
  const allFriends = state.social?.friends || [];
  const circles = state.social?.friend_circles || [];
  const preIds = (preselectedFriends || []).map((f) => f.id);
  const firstNames = (preselectedFriends || []).map((f) => f.name.split(' ')[0]).join(' y ');

  const buildDefaultTitle = (purpose) => {
    if (purpose === 'trabajo') return firstNames ? `Trabajo en grupo con ${firstNames}` : 'Sesión de trabajo en grupo';
    if (purpose === 'estudio') return firstNames ? `Estudio conjunto con ${firstNames}` : 'Sesión de estudio conjunto';
    return firstNames ? `Encuentro / Almuerzo con ${firstNames}` : 'Tiempo para socializar con amigos';
  };

  const m = openModal(
    slot ? `Asignar horario · ${slot.day_name} ${slot.start_time}–${slot.end_time}` : 'Asignar horario con amigos',
    `
    <form id="assignment-form" class="stack-md">
      ${
        slot
          ? `<div class="alert-banner alert-success" style="margin:0">
               Hueco libre verificado (${esc(slot.participant_names.join(', '))}) · ${formatMinutesToDuration(slot.duration_minutes)} disponibles.
             </div>`
          : ''
      }

      <div class="field">
        <label>¿Para qué es este horario?</label>
        <div class="purpose-selector" id="as-purpose-group">
          ${Object.entries(PURPOSE_META)
            .map(
              ([k, v]) => `
            <button type="button" class="purpose-pill ${initialPurpose === k ? 'active' : ''}" data-purpose-val="${k}">
              <span>${v.icon}</span> <strong>${esc(v.label)}</strong>
            </button>
          `
            )
            .join('')}
        </div>
        <input type="hidden" id="as-purpose" value="${esc(initialPurpose)}">
      </div>

      <div class="form-grid">
        <div class="field span-2">
          <label for="as-title">Título del encuentro / actividad</label>
          <input class="input" id="as-title" required value="${esc(buildDefaultTitle(initialPurpose))}">
        </div>
        <div class="field">
          <label for="as-day">Día de la semana</label>
          <select class="select" id="as-day">
            ${[1, 2, 3, 4, 5, 6, 7]
              .map((d) => `<option value="${d}" ${(slot?.day_of_week || 1) === d ? 'selected' : ''}>${DAYS_ES[d]}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="as-recur">Frecuencia</label>
          <select class="select" id="as-recur">
            <option value="once" selected>Una sola vez (próxima fecha)</option>
            <option value="weekly">Repetir cada semana</option>
          </select>
        </div>
        <div class="field">
          <label for="as-start">Hora inicio</label>
          <input class="input mono" type="time" id="as-start" required value="${esc(slot?.start_time || '12:00')}">
        </div>
        <div class="field">
          <label for="as-end">Hora fin</label>
          <input class="input mono" type="time" id="as-end" required value="${esc(slot?.end_time || '13:30')}">
        </div>
        <div class="field span-2">
          <label for="as-loc">Lugar / Punto de encuentro</label>
          <input class="input" id="as-loc" value="${initialPurpose === 'socializar' ? 'Cafetería Central' : 'Biblioteca · Sala Grupal'}" placeholder="ej. Cafetería, Biblioteca piso 2, Google Meet">
        </div>
        <div class="field span-2">
          <label for="as-notes">Detalles / qué llevar</label>
          <input class="input" id="as-notes" placeholder="ej. Traer portátil para el informe o almorzar juntos">
        </div>
      </div>

      <div class="field">
        <div class="row-between">
          <label>Amigos invitados</label>
          ${
            circles.length
              ? `<div class="row-gap">
                   ${circles.map((c) => `<button type="button" class="btn btn-xs btn-ghost" data-as-circle="${esc(c.id)}">Grupo: ${esc(c.name)}</button>`).join('')}
                 </div>`
              : ''
          }
        </div>
        <div class="row-gap" style="flex-wrap:wrap" id="as-friends-checks">
          ${allFriends
            .map(
              (f) => `
            <label class="toggle-chip" style="padding:5px 10px">
              <input type="checkbox" name="as-fid" value="${esc(f.id)}" ${preIds.includes(f.id) ? 'checked' : ''}>
              <span>${esc(f.name)}</span>
            </label>
          `
            )
            .join('')}
        </div>
        <div id="as-conflict-box" class="alert-banner alert-warn hidden" style="margin-top:6px"></div>
      </div>

      <label class="toggle-chip" style="border-radius:10px;padding:9px 12px">
        <input type="checkbox" id="as-add-sched" checked>
        <span>Poner este bloque en mi horario semanal (y notificar a los amigos vinculados)</span>
      </label>

      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-as">Cancelar</button>
        <button class="btn btn-primary" type="submit">Asignar horario y generar invitación</button>
      </div>
    </form>
    `,
    { wide: true }
  );

  // Conflict check against selected friends' schedules in real time
  const checkConflicts = () => {
    const day = Number(m.querySelector('#as-day').value);
    const s = timeToMinutes(m.querySelector('#as-start').value);
    const e = timeToMinutes(m.querySelector('#as-end').value);
    const checkedIds = Array.from(m.querySelectorAll('input[name="as-fid"]:checked')).map((x) => x.value);
    const conflicts = [];
    for (const fid of checkedIds) {
      const f = allFriends.find((x) => x.id === fid);
      if (!f) continue;
      for (const b of f.blocks) {
        if (b.day_of_week !== day) continue;
        const bs = timeToMinutes(b.start_time);
        const be = timeToMinutes(b.end_time);
        if (s < be && bs < e) {
          conflicts.push(`${f.name} tiene "${b.title}" (${b.start_time}–${b.end_time})`);
        }
      }
    }
    const box = m.querySelector('#as-conflict-box');
    if (conflicts.length) {
      box.textContent = `⚠ Cruce detectado: ${conflicts.slice(0, 3).join(' · ')}`;
      box.classList.remove('hidden');
    } else {
      box.classList.add('hidden');
    }
  };

  m.querySelectorAll('#as-purpose-group [data-purpose-val]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const val = btn.dataset.purposeVal;
      m.querySelector('#as-purpose').value = val;
      m.querySelectorAll('#as-purpose-group [data-purpose-val]').forEach((x) =>
        x.classList.toggle('active', x === btn)
      );
      const locInp = m.querySelector('#as-loc');
      if (locInp.value === 'Cafetería Central' || locInp.value === 'Biblioteca · Sala Grupal') {
        locInp.value = val === 'socializar' ? 'Cafetería Central' : 'Biblioteca · Sala Grupal';
      }
      const titleInp = m.querySelector('#as-title');
      if (
        titleInp.value.startsWith('Encuentro / Almuerzo') ||
        titleInp.value.startsWith('Tiempo para socializar') ||
        titleInp.value.startsWith('Trabajo en grupo') ||
        titleInp.value.startsWith('Sesión de')
      ) {
        titleInp.value = buildDefaultTitle(val);
      }
    });
  });

  m.querySelectorAll('[data-as-circle]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const c = circles.find((x) => x.id === btn.dataset.asCircle);
      if (!c) return;
      m.querySelectorAll('input[name="as-fid"]').forEach((chk) => {
        chk.checked = c.friend_ids.includes(chk.value);
      });
      checkConflicts();
    });
  });

  ['#as-day', '#as-start', '#as-end'].forEach((sel) =>
    m.querySelector(sel)?.addEventListener('change', checkConflicts)
  );
  m.querySelectorAll('input[name="as-fid"]').forEach((chk) => chk.addEventListener('change', checkConflicts));
  checkConflicts();

  m.querySelector('#btn-cancel-as')?.addEventListener('click', closeModal);
  m.querySelector('#assignment-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const purpose = m.querySelector('#as-purpose').value;
    const friendIds = Array.from(m.querySelectorAll('input[name="as-fid"]:checked')).map((x) => x.value);
    try {
      const res = await api.createFriendAssignment({
        title: m.querySelector('#as-title').value.trim(),
        purpose,
        day_of_week: Number(m.querySelector('#as-day').value),
        start_time: m.querySelector('#as-start').value,
        end_time: m.querySelector('#as-end').value,
        location: m.querySelector('#as-loc').value.trim(),
        notes: m.querySelector('#as-notes').value.trim(),
        recurrence: m.querySelector('#as-recur').value,
        friend_ids: friendIds,
        add_to_schedule: Boolean(m.querySelector('#as-add-sched').checked),
      });
      burstConfetti({ count: 44 });
      await app.refreshAll();
      m.innerHTML = `
        <div class="stack-md">
          <div class="alert-banner alert-success" style="margin:0">
            <strong>¡Horario asignado con amigos!</strong> Ya aparece en tu horario y en <em>Asignaciones y Planes</em>. Comparte la invitación:
          </div>
          <pre class="mono text-xs" style="white-space:pre-wrap;padding:12px;border-radius:10px;background:var(--bg-elevated);border:1px solid var(--border);margin:0">${esc(res.whatsapp_text)}</pre>
          <div class="sync-platforms-grid">
            <a class="btn btn-sm btn-sage" href="${esc(res.whatsapp_url)}" target="_blank" rel="noopener">Enviar por WhatsApp</a>
            <button class="btn btn-sm" id="btn-copy-as-wa" type="button">Copiar invitación</button>
            <a class="btn btn-sm btn-primary" href="${esc(res.calendar_links.ics_download_url)}" download>Descargar .ics</a>
            <a class="btn btn-sm" href="${esc(res.calendar_links.google_calendar_url)}" target="_blank" rel="noopener">Google Calendar</a>
          </div>
        </div>
      `;
      m.querySelector('#btn-copy-as-wa')?.addEventListener('click', async () => {
        await navigator.clipboard.writeText(res.whatsapp_text).catch(() => {});
        showToast('Invitación copiada', 'success');
      });
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
