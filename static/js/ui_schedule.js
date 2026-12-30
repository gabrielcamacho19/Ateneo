import { api } from './api.js';
import { burstConfetti } from './fx.js';
import {
  BLOCK_TYPE_LABELS,
  CATEGORY_LABELS,
  DAYS_ES,
  DAYS_SHORT_ES,
  PALETTE,
  closeModal,
  esc,
  formatMinutesToDuration,
  initials,
  openModal,
  showToast,
  state,
  timeToMinutes,
} from './state.js';

const START_HOUR = 6;
const END_HOUR = 22;
const PX_PER_HOUR = 56;

export function renderScheduleView(container, app) {
  const blocks = state.schedule || [];
  const todayWd = state.dashboard?.local_weekday || 1;
  const includeSunday = Boolean(state.scheduleIncludeSunday);
  const showEvents = Boolean(state.scheduleShowEvents);
  const showFreeGaps = Boolean(state.scheduleShowFreeGaps);
  const friends = state.social?.friends || [];
  const overlayFriend = friends.find((f) => f.id === state.scheduleOverlayFriendId) || null;
  const days = includeSunday ? [1, 2, 3, 4, 5, 6, 7] : [1, 2, 3, 4, 5, 6];

  if (!state.selectedMobileDay || (!includeSunday && state.selectedMobileDay === 7)) {
    state.selectedMobileDay = todayWd <= 6 || includeSunday ? todayWd : 1;
  }

  const totalHours = blocks.reduce((acc, b) => {
    return acc + Math.max(0, timeToMinutes(b.end_time) - timeToMinutes(b.start_time)) / 60;
  }, 0);

  // Dated events occurring in the next 7 days to optionally overlay on the timetable
  const weekEventsByDay = getUpcomingWeekEventsByDay(state.events || [], state.dashboard?.local_date);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Horario Semanal · ${blocks.length} bloques · ${totalHours.toFixed(1)} h/semana</span>
        <h1>Tu horario universitario</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-primary" id="btn-open-importer" type="button">Subir horario (Imagen / PDF)</button>
        <button class="btn" id="btn-add-block" type="button">+ Agregar clase</button>
        <button class="btn" id="btn-export-png" type="button">Guardar imagen PNG</button>
        <a class="btn" href="/api/calendar/schedule.ics" download>Exportar .ics</a>
        ${
          blocks.length
            ? `<button class="btn btn-danger-ghost" id="btn-clear-schedule" type="button" title="Eliminar todo el horario de este semestre">Eliminar horario</button>`
            : ''
        }
      </div>
    </div>

    ${renderPendingImportCard()}

    <!-- Interactive Timetable Controls Bar -->
    <div class="schedule-toolbar">
      <div class="row-gap">
        <label class="toggle-chip">
          <input type="checkbox" id="chk-show-gaps" ${showFreeGaps ? 'checked' : ''}>
          <span>✨ Resaltar mis huecos libres</span>
        </label>
        <label class="toggle-chip">
          <input type="checkbox" id="chk-show-events" ${showEvents ? 'checked' : ''}>
          <span>Mostrar parciales y eventos</span>
        </label>
        <label class="toggle-chip">
          <input type="checkbox" id="chk-include-sunday" ${includeSunday ? 'checked' : ''}>
          <span>Incluir domingo</span>
        </label>
      </div>
      <div class="row-gap">
        <label class="text-xs muted" for="sel-overlay-friend">Comparar con amigo:</label>
        <select class="select" id="sel-overlay-friend" style="width:auto;padding:5px 10px;font-size:0.82rem">
          <option value="">Solo mi horario</option>
          ${friends
            .map((f) => `<option value="${esc(f.id)}" ${overlayFriend?.id === f.id ? 'selected' : ''}>${esc(f.name)} (${f.blocks.length} clases)</option>`)
            .join('')}
        </select>
        <span class="text-xs muted" style="display:inline-flex;align-items:center">💡 Clic en cualquier hora vacía para agregar clase</span>
      </div>
    </div>

    <!-- Mobile Day Pills -->
    <div class="day-selector-mobile" id="mobile-day-pills" style="grid-template-columns:repeat(${days.length},minmax(0,1fr))">
      ${days
        .map(
          (d) => `
        <button class="day-pill ${state.selectedMobileDay === d ? 'active' : ''} ${d === todayWd ? 'is-today-pill' : ''}" data-mday="${d}" type="button" title="${DAYS_ES[d]}">
          ${DAYS_SHORT_ES[d]}
        </button>
      `
        )
        .join('')}
    </div>

    <!-- Mobile Single Day List (shown automatically via CSS <= 920px) -->
    <div class="stack-sm mobile-only-flex" id="mobile-day-list">
      ${renderMobileDayCards(blocks, state.selectedMobileDay)}
    </div>

    <!-- Desktop / Tablet Visual Time Grid -->
    <div class="timetable-wrap timetable-desktop-only">
      <div class="timetable-header" style="grid-template-columns:64px repeat(${days.length},minmax(0,1fr))">
        <div class="timetable-header-cell">Hora</div>
        ${days
          .map(
            (d) => `
          <div class="timetable-header-cell ${d === todayWd ? 'is-today' : ''}">
            ${DAYS_ES[d]}${d === todayWd ? ' · Hoy' : ''}
          </div>
        `
          )
          .join('')}
      </div>
      <div class="timetable-body" style="grid-template-columns:64px repeat(${days.length},minmax(0,1fr));height:${(END_HOUR - START_HOUR) * PX_PER_HOUR + 14}px">
        <div class="time-axis">
          ${Array.from({ length: END_HOUR - START_HOUR + 1 }, (_, i) => {
            const h = START_HOUR + i;
            const top = i * PX_PER_HOUR;
            const isLast = i === END_HOUR - START_HOUR;
            return `<div class="time-tick" style="top:${top}px;${isLast ? 'transform:translateY(-85%)' : ''}">${String(h).padStart(2, '0')}:00</div>`;
          }).join('')}
        </div>
        ${days
          .map((day) =>
            renderDayColumn(
              day,
              blocks,
              todayWd,
              state.dashboard?.local_time,
              showEvents ? weekEventsByDay[day] || [] : [],
              overlayFriend,
              showFreeGaps
            )
          )
          .join('')}
      </div>
    </div>

    ${
      blocks.length === 0
        ? `<div class="surface empty-state" style="margin-top:18px">
             <h3>Tu horario está vacío</h3>
             <p class="text-sm muted">Sube una captura de pantalla de tu portal universitario, un PDF, Excel o CSV para interpretarlo automáticamente.</p>
             <div class="row-gap">
               <button class="btn btn-primary" id="empty-open-importer" type="button">Subir mi horario</button>
               <button class="btn" id="empty-seed-demo" type="button">Cargar horario universitario de ejemplo</button>
             </div>
           </div>`
        : ''
    }
  `;

  container.querySelector('#chk-show-gaps')?.addEventListener('change', (e) => {
    state.scheduleShowFreeGaps = e.target.checked;
    renderScheduleView(container, app);
  });
  container.querySelector('#chk-show-events')?.addEventListener('change', (e) => {
    state.scheduleShowEvents = e.target.checked;
    renderScheduleView(container, app);
  });
  container.querySelector('#chk-include-sunday')?.addEventListener('change', (e) => {
    state.scheduleIncludeSunday = e.target.checked;
    renderScheduleView(container, app);
  });
  container.querySelector('#sel-overlay-friend')?.addEventListener('change', (e) => {
    state.scheduleOverlayFriendId = e.target.value;
    renderScheduleView(container, app);
  });

  container.querySelector('#btn-export-png')?.addEventListener('click', () => {
    exportScheduleAsPng(blocks, state.dashboard?.semester?.name || 'Horario Ateneo', days);
  });

  container.querySelectorAll('[data-mday]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.selectedMobileDay = Number(btn.dataset.mday);
      renderScheduleView(container, app);
    });
  });

  container.querySelector('#btn-open-importer')?.addEventListener('click', () => openScheduleImporterModal(app));
  container.querySelector('#empty-open-importer')?.addEventListener('click', () => openScheduleImporterModal(app));
  container.querySelector('#btn-clear-schedule')?.addEventListener('click', () =>
    openClearScheduleModal(app, state.dashboard?.semester)
  );
  container.querySelector('#empty-seed-demo')?.addEventListener('click', async () => {
    await api.seedDemo();
    showToast('Horario de ejemplo cargado', 'success');
    await app.refreshAll();
  });
  container.querySelector('#btn-add-block')?.addEventListener('click', () => openBlockEditorModal(null, app));

  container.querySelectorAll('[data-edit-block]').forEach((el) => {
    el.addEventListener('click', (e) => {
      if (e.target.closest('[data-quick-del-block]')) return;
      e.stopPropagation();
      const blk = blocks.find((b) => b.id === el.dataset.editBlock);
      if (blk) openBlockEditorModal(blk, app);
    });
  });

  container.querySelectorAll('[data-quick-del-block]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.stopPropagation();
      try {
        await api.deleteScheduleBlock(btn.dataset.quickDelBlock);
        showToast('Bloque eliminado del horario');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Click on highlighted free gap to schedule right in that exact window
  container.querySelectorAll('[data-my-gap]').forEach((el) => {
    el.addEventListener('click', (e) => {
      e.stopPropagation();
      openBlockEditorModal(null, app, {
        day_of_week: Number(el.dataset.gapDay),
        start_time: el.dataset.gapStart,
        end_time: el.dataset.gapEnd,
      });
    });
  });

  // Click on empty grid area to add a class right at that day & hour!
  container.querySelectorAll('.day-column[data-col-day]').forEach((col) => {
    col.addEventListener('click', (e) => {
      if (e.target.closest('.class-block') || e.target.closest('.event-overlay-block')) return;
      const rect = col.getBoundingClientRect();
      const relY = Math.max(0, e.clientY - rect.top);
      const rawHour = START_HOUR + Math.floor(relY / PX_PER_HOUR);
      const clampedStart = Math.max(START_HOUR, Math.min(END_HOUR - 2, rawHour));
      openBlockEditorModal(null, app, {
        day_of_week: Number(col.dataset.colDay),
        start_time: `${String(clampedStart).padStart(2, '0')}:00`,
        end_time: `${String(clampedStart + 2).padStart(2, '0')}:00`,
      });
    });
  });

  wirePendingImportHandlers(container, app);
}

function getUpcomingWeekEventsByDay(events, localDateStr) {
  const map = {};
  if (!localDateStr) return map;
  const start = new Date(`${localDateStr}T00:00:00`);
  const end = new Date(start.getTime() + 7 * 86400_000);
  for (const ev of events) {
    if (ev.completed || !ev.event_date) continue;
    const dt = new Date(`${ev.event_date}T00:00:00`);
    if (dt >= start && dt < end) {
      const wd = dt.getDay() === 0 ? 7 : dt.getDay();
      if (!map[wd]) map[wd] = [];
      map[wd].push(ev);
    }
  }
  return map;
}

function renderMobileDayCards(blocks, selectedDay) {
  const dayBlocks = blocks
    .filter((b) => b.day_of_week === selectedDay)
    .sort((a, b) => a.start_time.localeCompare(b.start_time));
  if (!dayBlocks.length) {
    return `<div class="surface empty-state"><p class="text-sm muted">Sin clases programadas el ${DAYS_ES[selectedDay]}.</p></div>`;
  }
  return dayBlocks
    .map(
      (b) => `
    <div class="timeline-item" data-edit-block="${esc(b.id)}" style="cursor:pointer">
      <div class="timeline-bar" style="background:${esc(b.color)}"></div>
      <div class="timeline-time">${esc(b.start_time)} – ${esc(b.end_time)}</div>
      <div class="timeline-main">
        <div class="timeline-title">${esc(b.title)}</div>
        <div class="timeline-meta">
          ${b.room ? `<span>${esc(b.room)}</span>` : ''}
          ${b.professor ? `<span>${esc(b.professor)}</span>` : ''}
          <span>${esc(BLOCK_TYPE_LABELS[b.block_type] || b.block_type)}</span>
        </div>
      </div>
      <button class="btn btn-xs btn-danger-ghost" data-quick-del-block="${esc(b.id)}" type="button" title="Eliminar bloque">✕</button>
    </div>
  `
    )
    .join('');
}

function assignScheduleLanes(items) {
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

  const out = [];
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
    for (const it of assigned) out.push({ ...it, totalLanes });
  }
  return out;
}

function renderDayColumn(day, blocks, todayWd, localTime, dayEvents, overlayFriend, showFreeGaps = false) {
  const dayBlocks = blocks.filter((b) => b.day_of_week === day);
  const hourLines = Array.from({ length: END_HOUR - START_HOUR }, (_, i) => {
    return `<div class="hour-line" style="top:${i * PX_PER_HOUR}px"></div>`;
  }).join('');

  // Optional personal free-gap highlights between 07:00 and 21:00
  let freeGapHtml = '';
  if (showFreeGaps && !overlayFriend) {
    const busy = dayBlocks
      .map((b) => [Math.max(7 * 60, timeToMinutes(b.start_time)), Math.min(21 * 60, timeToMinutes(b.end_time))])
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
    const gaps = [];
    let cur = 7 * 60;
    for (const [s, e] of merged) {
      if (s - cur >= 60) gaps.push([cur, s]);
      cur = Math.max(cur, e);
    }
    if (21 * 60 - cur >= 60) gaps.push([cur, 21 * 60]);

    const fmt = (m) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
    freeGapHtml = gaps
      .map(([gs, ge]) => {
        const top = ((gs - START_HOUR * 60) / 60) * PX_PER_HOUR + 2;
        const height = Math.max(28, ((ge - gs) / 60) * PX_PER_HOUR - 4);
        const sStr = fmt(gs);
        const eStr = fmt(ge);
        return `
          <div class="my-free-gap-block" data-my-gap="1" data-gap-day="${day}" data-gap-start="${sStr}" data-gap-end="${eStr}" style="top:${top}px;height:${height}px" title="Hueco libre ${sStr}–${eStr} (${formatMinutesToDuration(ge - gs)}) — clic para agendar">
            <span class="mono" style="font-size:0.68rem;font-weight:700">✨ Hueco · ${formatMinutesToDuration(ge - gs)}</span>
            <span class="mono" style="font-size:0.64rem;opacity:0.85">${sStr}–${eStr}</span>
          </div>
        `;
      })
      .join('');
  }

  let nowLine = '';
  if (day === todayWd && localTime) {
    const mins = timeToMinutes(localTime);
    if (mins >= START_HOUR * 60 && mins <= END_HOUR * 60) {
      const top = ((mins - START_HOUR * 60) / 60) * PX_PER_HOUR;
      nowLine = `<div class="now-time-line" style="top:${top}px"></div>`;
    }
  }

  // Pack user blocks + optional friend blocks cleanly into parallel lanes so nothing is hidden!
  const laneInputs = [];
  for (const b of dayBlocks) {
    const s = Math.max(START_HOUR * 60, timeToMinutes(b.start_time));
    const e = Math.min(END_HOUR * 60, timeToMinutes(b.end_time));
    if (e > s) laneInputs.push({ kind: 'me', s, e, block: b });
  }
  if (overlayFriend) {
    for (const b of overlayFriend.blocks.filter((x) => x.day_of_week === day)) {
      const s = Math.max(START_HOUR * 60, timeToMinutes(b.start_time));
      const e = Math.min(END_HOUR * 60, timeToMinutes(b.end_time));
      if (e > s) laneInputs.push({ kind: 'friend', s, e, block: b, friend: overlayFriend });
    }
  }

  const packedHtml = assignScheduleLanes(laneInputs)
    .map((it) => {
      const top = ((it.s - START_HOUR * 60) / 60) * PX_PER_HOUR + 2;
      const height = Math.max(30, ((it.e - it.s) / 60) * PX_PER_HOUR - 4);
      const wPct = 100 / it.totalLanes;
      const leftPct = it.lane * wPct;
      const posStyle =
        it.totalLanes > 1
          ? `top:${top}px;height:${height}px;left:calc(${leftPct}% + 3px);width:calc(${wPct}% - 6px);right:auto`
          : `top:${top}px;height:${height}px`;

      if (it.kind === 'friend') {
        return `
          <div class="overlay-friend-block" style="${posStyle};border-color:${esc(it.friend.avatar_color)};z-index:3" title="${esc(it.friend.name)}: ${esc(it.block.title)} (${esc(it.block.start_time)}–${esc(it.block.end_time)})">
            <span class="overlay-friend-badge" style="background:${esc(it.friend.avatar_color)}">${esc(initials(it.friend.name))}</span>
            <span class="overlay-block-text">${esc(it.block.title)}</span>
          </div>
        `;
      }

      const b = it.block;
      return `
        <div
          class="class-block"
          data-edit-block="${esc(b.id)}"
          style="${posStyle};background:${esc(b.color)}"
          title="${esc(b.title)} · ${esc(b.start_time)}–${esc(b.end_time)} · ${esc(b.room)}"
        >
          <span class="class-block-time">${esc(b.start_time)} – ${esc(b.end_time)}</span>
          <span class="class-block-title">${esc(b.title)}</span>
          ${b.room ? `<span class="class-block-room">${esc(b.room)}</span>` : ''}
        </div>
      `;
    })
    .join('');

  const eventCards = dayEvents
    .map((ev) => {
      const s = Math.max(START_HOUR * 60, timeToMinutes(ev.start_time));
      const e = Math.min(END_HOUR * 60, timeToMinutes(ev.end_time));
      const top = ((s - START_HOUR * 60) / 60) * PX_PER_HOUR + 2;
      const height = Math.max(30, ((e - s) / 60) * PX_PER_HOUR - 4);
      return `
        <div class="event-overlay-block" style="top:${top}px;height:${height}px;border-left-color:${esc(ev.color)}" title="${esc(ev.title)} (${esc(ev.event_date)} ${esc(ev.start_time)}–${esc(ev.end_time)})">
          <span class="mono" style="font-size:0.68rem;font-weight:700;color:var(--vermilion)">★ ${esc(CATEGORY_LABELS[ev.category] || ev.category)}</span>
          <strong style="font-size:0.76rem;line-height:1.18">${esc(ev.title)}</strong>
        </div>
      `;
    })
    .join('');

  return `<div class="day-column ${day === todayWd ? 'is-today' : ''}" data-col-day="${day}" style="cursor:crosshair">${hourLines}${freeGapHtml}${packedHtml}${eventCards}${nowLine}</div>`;
}

// =============================================================================
// High-Resolution Editorial PNG Schedule Card Exporter (HTML5 Canvas)
// =============================================================================

function exportScheduleAsPng(blocks, semesterName, days) {
  const W = 1920;
  const H = 1140;
  const canvas = document.createElement('canvas');
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext('2d');

  // Warm paper editorial background
  ctx.fillStyle = '#F6F4EE';
  ctx.fillRect(0, 0, W, H);

  // Header band
  ctx.fillStyle = '#181715';
  ctx.font = '600 42px Georgia, serif';
  ctx.fillText(`Ateneo · ${semesterName}`, 64, 78);

  const totalHours = blocks.reduce((acc, b) => acc + Math.max(0, timeToMinutes(b.end_time) - timeToMinutes(b.start_time)) / 60, 0);
  ctx.fillStyle = '#57534A';
  ctx.font = '500 20px "Segoe UI", sans-serif';
  ctx.fillText(`${blocks.length} bloques académicos · ${totalHours.toFixed(1)} horas semanales`, 64, 112);

  // Grid bounds
  const left = 118;
  const top = 148;
  const gridW = W - left - 56;
  const gridH = H - top - 52;
  const colW = gridW / days.length;
  const hours = END_HOUR - START_HOUR;
  const rowH = gridH / hours;

  // White card surface
  ctx.fillStyle = '#FFFFFF';
  ctx.strokeStyle = '#E4DFD3';
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.roundRect(left - 56, top - 44, gridW + 56, gridH + 44, 18);
  ctx.fill();
  ctx.stroke();

  // Day headers
  ctx.textAlign = 'center';
  ctx.font = '600 20px "Segoe UI", sans-serif';
  ctx.fillStyle = '#181715';
  days.forEach((d, idx) => {
    const cx = left + idx * colW + colW / 2;
    ctx.fillText(DAYS_ES[d], cx, top - 14);
    ctx.strokeStyle = '#EAE5D9';
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(left + idx * colW, top - 44);
    ctx.lineTo(left + idx * colW, top + gridH);
    ctx.stroke();
  });

  // Hour lines & ticks
  ctx.textAlign = 'right';
  ctx.font = '500 15px Consolas, monospace';
  for (let i = 0; i <= hours; i++) {
    const y = top + i * rowH;
    ctx.fillStyle = '#847E73';
    ctx.fillText(`${String(START_HOUR + i).padStart(2, '0')}:00`, left - 12, y + 5);
    ctx.strokeStyle = '#EFECE3';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(left, y);
    ctx.lineTo(left + gridW, y);
    ctx.stroke();
  }

  // Class blocks
  ctx.textAlign = 'left';
  for (const b of blocks) {
    const colIdx = days.indexOf(b.day_of_week);
    if (colIdx < 0) continue;
    const s = Math.max(START_HOUR * 60, timeToMinutes(b.start_time));
    const e = Math.min(END_HOUR * 60, timeToMinutes(b.end_time));
    const bx = left + colIdx * colW + 8;
    const bw = colW - 16;
    const by = top + ((s - START_HOUR * 60) / 60) * rowH + 3;
    const bh = Math.max(36, ((e - s) / 60) * rowH - 6);

    ctx.fillStyle = b.color || '#1E4D6B';
    ctx.beginPath();
    ctx.roundRect(bx, by, bw, bh, 11);
    ctx.fill();

    ctx.save();
    ctx.beginPath();
    ctx.roundRect(bx, by, bw, bh, 11);
    ctx.clip();

    ctx.fillStyle = 'rgba(255,255,255,0.9)';
    ctx.font = '600 14px Consolas, monospace';
    ctx.fillText(`${b.start_time} – ${b.end_time}`, bx + 12, by + 22);

    ctx.fillStyle = '#FFFFFF';
    ctx.font = '700 18px "Segoe UI", sans-serif';
    ctx.fillText(b.title, bx + 12, by + 46);

    if (b.room && bh > 62) {
      ctx.fillStyle = 'rgba(255,255,255,0.88)';
      ctx.font = '500 14px "Segoe UI", sans-serif';
      ctx.fillText(b.room, bx + 12, by + 68);
    }
    ctx.restore();
  }

  const a = document.createElement('a');
  a.download = `ateneo-horario-${semesterName.toLowerCase().replace(/\s+/g, '-')}.png`;
  a.href = canvas.toDataURL('image/png');
  a.click();
  showToast('Imagen HD del horario descargada', 'success');
}

function renderPendingImportCard() {
  const imp = state.pendingScheduleImport;
  if (!imp) return '';

  const formatLabels = {
    image_ocr_2d_grid: 'Lectura automática de imagen',
    image_ocr_text: 'Lectura automática de imagen',
    image_ocr_windows_2d_grid: 'Lectura automática de imagen',
    image_ocr_windows_text: 'Lectura automática de imagen',
    image_ocr_tesseract_2d_grid: 'Lectura automática de imagen',
    image_ocr_tesseract_text: 'Lectura automática de imagen',
    pdf_layout: 'Archivo PDF',
    pdf_ocr_fallback: 'Archivo PDF escaneado',
    spreadsheet_excel: 'Hoja de Excel (.xlsx)',
    spreadsheet_csv: 'Tabla CSV',
    icalendar_ics: 'Calendario .ics',
    pasted_text: 'Texto copiado',
  };
  const targetSemName = state.pendingImportSemesterName || state.dashboard?.semester?.name || 'Semestre actual';

  return `
    <section class="surface stack-md" id="import-review-panel" style="margin-bottom:22px;border-color:var(--accent)">
      <div class="row-between">
        <div>
          <div class="row-gap">
            <span class="tag tag-accent">${esc(formatLabels[imp.source_format] || imp.source_format)}</span>
            <span class="tag tag-sage">Destino: ${esc(targetSemName)}</span>
          </div>
          <h2 style="margin-top:6px">Revisión del horario interpretado</h2>
          <p class="text-sm muted">
            ${imp.stats.total_blocks} bloques · ${imp.stats.unique_subjects} materias · ${imp.stats.total_weekly_hours} h/semana · confianza media ${Math.round(imp.stats.avg_confidence * 100)}%
          </p>
        </div>
        <button class="btn btn-sm btn-ghost" id="btn-discard-import" type="button">Descartar</button>
      </div>

      ${
        state.pendingImportImageUrl
          ? `<div class="ocr-preview-strip">
               <img src="${esc(state.pendingImportImageUrl)}" alt="Vista previa del horario subido" class="ocr-preview-thumb">
               <div class="stack-sm" style="flex:1">
                 <strong class="text-sm">Imagen interpretada localmente dentro de Ateneo</strong>
                 <p class="text-xs muted">Compara visualmente tu captura con la tabla editable de abajo y ajusta cualquier hora o salón antes de confirmar.</p>
               </div>
             </div>`
          : ''
      }

      ${imp.warnings.map((w) => `<div class="alert-banner alert-warn">${esc(w)}</div>`).join('')}
      ${
        imp.stats.conflict_count > 0
          ? `<div class="alert-banner alert-danger">Se detectaron ${imp.stats.conflict_count} cruce(s) de horario entre clases. Puedes editar las franjas antes de importar.</div>`
          : ''
      }

      <div class="review-table-wrap">
        <table class="data-table">
          <thead>
            <tr>
              <th>Día</th>
              <th>Inicio</th>
              <th>Fin</th>
              <th>Materia / Clase</th>
              <th>Salón</th>
              <th>Tipo</th>
              <th>Conf.</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            ${imp.blocks
              .map(
                (b, idx) => `
              <tr data-imp-row="${idx}">
                <td>
                  <select class="select" data-imp-field="day_of_week" style="padding:5px 8px;min-width:105px">
                    ${[1, 2, 3, 4, 5, 6, 7]
                      .map((d) => `<option value="${d}" ${b.day_of_week === d ? 'selected' : ''}>${DAYS_ES[d]}</option>`)
                      .join('')}
                  </select>
                </td>
                <td><input class="input mono" data-imp-field="start_time" value="${esc(b.start_time)}" style="padding:5px 7px;width:78px"></td>
                <td><input class="input mono" data-imp-field="end_time" value="${esc(b.end_time)}" style="padding:5px 7px;width:78px"></td>
                <td>
                  <input class="input" data-imp-field="title" value="${esc(b.title)}" style="padding:5px 8px;min-width:170px">
                  ${b.conflict_warning ? `<div class="text-xs" style="color:var(--vermilion);margin-top:3px">⚠ ${esc(b.conflict_warning)}</div>` : ''}
                </td>
                <td><input class="input" data-imp-field="room" value="${esc(b.room)}" style="padding:5px 8px;width:130px" placeholder="Salón"></td>
                <td>
                  <select class="select" data-imp-field="block_type" style="padding:5px 7px">
                    ${Object.entries(BLOCK_TYPE_LABELS)
                      .map(([k, v]) => `<option value="${k}" ${b.block_type === k ? 'selected' : ''}>${v}</option>`)
                      .join('')}
                  </select>
                </td>
                <td class="mono text-xs">${Math.round(b.confidence * 100)}%</td>
                <td><button class="btn btn-xs btn-danger-ghost" data-imp-remove="${idx}" type="button">✕</button></td>
              </tr>
            `
              )
              .join('')}
          </tbody>
        </table>
      </div>

      <div class="row-between">
        <label class="row-gap text-sm" style="cursor:pointer">
          <input type="checkbox" id="chk-replace-schedule">
          <span>Reemplazar mi horario actual (en lugar de combinar)</span>
        </label>
        <div class="row-gap">
          <button class="btn btn-primary" id="btn-confirm-import" type="button">
            Confirmar e importar ${imp.blocks.length} clases
          </button>
        </div>
      </div>
    </section>
  `;
}

function wirePendingImportHandlers(container, app) {
  const imp = state.pendingScheduleImport;
  if (!imp) return;

  container.querySelector('#btn-discard-import')?.addEventListener('click', () => {
    state.pendingScheduleImport = null;
    if (state.pendingImportImageUrl) {
      URL.revokeObjectURL(state.pendingImportImageUrl);
      state.pendingImportImageUrl = null;
    }
    state.pendingImportSemesterId = null;
    state.pendingImportSemesterName = null;
    renderScheduleView(container, app);
  });

  container.querySelectorAll('[data-imp-remove]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const idx = Number(btn.dataset.impRemove);
      imp.blocks.splice(idx, 1);
      imp.stats.total_blocks = imp.blocks.length;
      renderScheduleView(container, app);
    });
  });

  container.querySelectorAll('[data-imp-row] [data-imp-field]').forEach((el) => {
    el.addEventListener('change', () => {
      const idx = Number(el.closest('[data-imp-row]').dataset.impRow);
      const field = el.dataset.impField;
      imp.blocks[idx][field] = field === 'day_of_week' ? Number(el.value) : el.value;
    });
  });

  container.querySelector('#btn-confirm-import')?.addEventListener('click', async () => {
    const replace_existing = Boolean(container.querySelector('#chk-replace-schedule')?.checked);
    try {
      const payload = {
        semester_id: state.pendingImportSemesterId || undefined,
        replace_existing,
        blocks: imp.blocks.map((b) => ({
          title: b.title,
          course_code: b.course_code || null,
          day_of_week: Number(b.day_of_week),
          start_time: b.start_time,
          end_time: b.end_time,
          room: b.room || null,
          professor: b.professor || null,
          block_type: b.block_type || 'clase',
          color: b.color || null,
        })),
      };
      const added = await api.importScheduleBulk(payload);
      state.pendingScheduleImport = null;
      if (state.pendingImportImageUrl) {
        URL.revokeObjectURL(state.pendingImportImageUrl);
        state.pendingImportImageUrl = null;
      }
      state.pendingImportSemesterId = null;
      state.pendingImportSemesterName = null;
      burstConfetti({ count: 50 });
      showToast(`¡Se importaron ${added.length} bloques a tu horario! ✨`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

export function openClearScheduleModal(app, semester = null) {
  const sem = semester || state.dashboard?.semester;
  const semName = sem?.name || 'el semestre actual';
  const m = openModal(
    `Eliminar horario · ${semName}`,
    `
    <div class="stack-md">
      <div class="alert-banner alert-warn" style="margin:0">
        Vas a eliminar todos los bloques de clase del horario de <strong>${esc(semName)}</strong>. Puedes volver a subirlo o agregarlo cuando quieras.
      </div>
      <label class="toggle-chip" style="border-radius:10px;padding:10px 12px">
        <input type="checkbox" id="chk-clear-courses">
        <span>Eliminar también las materias y notas asociadas a este semestre</span>
      </label>
      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-clear">Cancelar</button>
        <button class="btn btn-vermilion" type="button" id="btn-confirm-clear">Sí, eliminar horario</button>
      </div>
    </div>
    `
  );
  m.querySelector('#btn-cancel-clear')?.addEventListener('click', closeModal);
  m.querySelector('#btn-confirm-clear')?.addEventListener('click', async () => {
    const includeCourses = Boolean(m.querySelector('#chk-clear-courses')?.checked);
    try {
      const res = await api.clearSchedule(sem?.id || null, includeCourses);
      closeModal();
      showToast(
        `Horario eliminado (${res.deleted_blocks} bloque(s)${res.deleted_courses ? ` y ${res.deleted_courses} materia(s)` : ''})`,
        'success'
      );
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

export function openScheduleImporterModal(app, opts = {}) {
  const semesters = state.semesters || [];
  const targetSemId = opts.semesterId || state.dashboard?.semester?.id || '';

  const body = openModal(
    'Importar tu horario universitario',
    `
    <div class="stack-md">
      <div class="alert-banner alert-success" style="margin:0">
        <strong>✨ Rápido y privado:</strong> sube una captura de pantalla de tu horario, un PDF o un Excel y Ateneo organiza tus materias y salones en segundos.
      </div>

      ${
        semesters.length
          ? `
        <div class="field">
          <label for="imp-target-semester">Semestre de destino</label>
          <select class="select" id="imp-target-semester">
            ${semesters
              .map(
                (s) => `<option value="${esc(s.id)}" ${s.id === targetSemId ? 'selected' : ''}>${esc(s.name)}${s.is_active ? ' (Activo)' : ''}</option>`
              )
              .join('')}
          </select>
        </div>
      `
          : ''
      }

      <div class="tabs-bar">
        <button class="tab-btn active" id="imp-tab-file" type="button">Subir imagen / archivo (PNG, JPG, PDF, Excel)</button>
        <button class="tab-btn" id="imp-tab-text" type="button">Pegar texto del portal</button>
      </div>

      <div id="imp-pane-file" class="stack-md">
        <div class="dropzone" id="schedule-dropzone">
          <p style="font-weight:600;font-size:1rem">Arrastra una imagen de tu horario aquí, haz clic o presiona <kbd>Ctrl+V</kbd></p>
          <p class="text-sm muted" style="margin-top:4px">
            Detectamos columnas de días, eje vertical de horas, materias, salones y profesores automáticamente.
          </p>
          <div class="dropzone-formats">
            <span class="tag tag-accent">Captura PNG / JPG / WebP</span>
            <span class="tag">Pegar captura (Ctrl+V)</span>
            <span class="tag">PDF Universitario</span>
            <span class="tag">Excel .xlsx / .csv</span>
            <span class="tag">Calendario .ics</span>
          </div>
          <input type="file" id="schedule-file-input" class="hidden" accept="image/*,.png,.jpg,.jpeg,.webp,.pdf,.xlsx,.xls,.ods,.csv,.tsv,.ics,.txt">
        </div>
        <div id="imp-file-status" class="text-sm muted"></div>
      </div>

      <div id="imp-pane-text" class="stack-md hidden">
        <div class="field">
          <label for="schedule-paste-text">Pega tu horario copiado desde Banner, PeopleSoft, SIU o una tabla</label>
          <textarea id="schedule-paste-text" class="textarea mono" rows="7" placeholder="Lunes | 07:00 - 09:00 | Cálculo Diferencial | Salón 302&#10;Martes y Jueves 14:00-16:00 Álgebra Lineal Edificio 67 Salón 210"></textarea>
        </div>
        <div class="row-between">
          <button class="btn btn-sm btn-ghost" id="btn-fill-sample-schedule" type="button">Insertar ejemplo universitario</button>
          <button class="btn btn-primary" id="btn-parse-pasted-text" type="button">Analizar texto</button>
        </div>
      </div>
    </div>
    `,
    { wide: true }
  );

  const tabFile = body.querySelector('#imp-tab-file');
  const tabText = body.querySelector('#imp-tab-text');
  const paneFile = body.querySelector('#imp-pane-file');
  const paneText = body.querySelector('#imp-pane-text');

  tabFile.addEventListener('click', () => {
    tabFile.classList.add('active');
    tabText.classList.remove('active');
    paneFile.classList.remove('hidden');
    paneText.classList.add('hidden');
  });
  tabText.addEventListener('click', () => {
    tabText.classList.add('active');
    tabFile.classList.remove('active');
    paneText.classList.remove('hidden');
    paneFile.classList.add('hidden');
  });

  const dz = body.querySelector('#schedule-dropzone');
  const fileInput = body.querySelector('#schedule-file-input');
  const statusEl = body.querySelector('#imp-file-status');

  const getChosenSemester = () => {
    const sel = body.querySelector('#imp-target-semester');
    const id = sel?.value || opts.semesterId || state.dashboard?.semester?.id || null;
    const found = semesters.find((s) => s.id === id);
    return { id, name: found?.name || opts.semesterName || state.dashboard?.semester?.name || null };
  };

  const handleFile = async (file) => {
    if (!file) return;
    statusEl.innerHTML = `<div class="row-gap"><div class="spinner" style="width:18px;height:18px"></div><span>Leyendo <strong>${esc(file.name)}</strong> y organizando tus materias…</span></div>`;
    try {
      const result = await api.parseScheduleUpload(file);
      const target = getChosenSemester();
      if (state.pendingImportImageUrl) {
        URL.revokeObjectURL(state.pendingImportImageUrl);
        state.pendingImportImageUrl = null;
      }
      if (file.type?.startsWith('image/') || /\.(png|jpe?g|webp|bmp)$/i.test(file.name || '')) {
        state.pendingImportImageUrl = URL.createObjectURL(file);
      }
      state.pendingScheduleImport = result;
      state.pendingImportSemesterId = target.id;
      state.pendingImportSemesterName = target.name;
      window.removeEventListener('paste', onModalPaste);
      closeModal();
      showToast(`Interpretación lista: ${result.stats.total_blocks} bloque(s) detectado(s)`, 'success');
      if (state.route !== 'horario') {
        app.navigate('horario');
      } else {
        app.renderCurrent();
      }
    } catch (err) {
      statusEl.innerHTML = `<div class="alert-banner alert-danger">${esc(err.message)}</div>`;
    }
  };

  // Allow Ctrl+V pasting screenshots directly into the modal!
  const onModalPaste = (e) => {
    if (document.getElementById('modal-backdrop')?.classList.contains('hidden')) {
      window.removeEventListener('paste', onModalPaste);
      return;
    }
    const items = e.clipboardData?.items || [];
    for (const item of items) {
      if (item.type?.startsWith('image/')) {
        const blob = item.getAsFile();
        if (blob) {
          e.preventDefault();
          const imgFile = new File([blob], 'captura-horario.png', { type: blob.type || 'image/png' });
          handleFile(imgFile);
          return;
        }
      }
    }
  };
  window.addEventListener('paste', onModalPaste);

  dz.addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', () => handleFile(fileInput.files[0]));
  dz.addEventListener('dragover', (e) => {
    e.preventDefault();
    dz.classList.add('dragover');
  });
  dz.addEventListener('dragleave', () => dz.classList.remove('dragover'));
  dz.addEventListener('drop', (e) => {
    e.preventDefault();
    dz.classList.remove('dragover');
    handleFile(e.dataTransfer.files[0]);
  });

  body.querySelector('#btn-fill-sample-schedule').addEventListener('click', () => {
    body.querySelector('#schedule-paste-text').value =
      'Lunes y Miércoles 07:00-09:00 MAT-1210 Cálculo Diferencial Salón 302 Prof. Mora\n' +
      'Lunes 10:00-12:00 ISIS-1221 Estructuras de Datos Edificio 51 Salón 301\n' +
      'Martes y Jueves 11:00-13:00 FIS-1102 Física Mecánica Salón 205\n' +
      'Jueves 14:00-16:00 Laboratorio Estructuras de Datos Lab 404\n' +
      'Viernes 09:00-11:00 Laboratorio Física Mecánica Lab 2';
  });

  body.querySelector('#btn-parse-pasted-text').addEventListener('click', async () => {
    const text = body.querySelector('#schedule-paste-text').value.trim();
    if (!text) return;
    try {
      const result = await api.parseScheduleText(text);
      const target = getChosenSemester();
      state.pendingScheduleImport = result;
      state.pendingImportSemesterId = target.id;
      state.pendingImportSemesterName = target.name;
      window.removeEventListener('paste', onModalPaste);
      closeModal();
      showToast(`Se detectaron ${result.stats.total_blocks} bloques horarios`, 'success');
      if (state.route !== 'horario') {
        app.navigate('horario');
      } else {
        app.renderCurrent();
      }
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

export function openBlockEditorModal(block, app, prefill = {}) {
  const isEdit = Boolean(block);
  const b = block || {
    title: '',
    course_code: '',
    day_of_week: prefill.day_of_week || 1,
    start_time: prefill.start_time || '09:00',
    end_time: prefill.end_time || '11:00',
    room: '',
    professor: '',
    block_type: 'clase',
    color: PALETTE[0],
    notes: '',
  };

  const body = openModal(
    isEdit ? `Editar clase: ${b.title}` : 'Agregar clase al horario',
    `
    <form id="block-editor-form" class="stack-md">
      ${
        !isEdit
          ? `
        <div class="catalog-ac-box">
          <label for="blk-puj-ac" class="text-xs muted" style="font-weight:600;display:block;margin-bottom:5px">Buscar asignatura oficial en Catálogo PUJ</label>
          <input class="input" id="blk-puj-ac" placeholder="Ej. Estructuras de Datos, Cálculo, Física, 004181…" autocomplete="off" style="padding:7px 10px;font-size:0.85rem">
          <div class="catalog-ac-list hidden" id="blk-puj-ac-list"></div>
        </div>
      `
          : ''
      }
      <div class="form-grid">
        <div class="field span-2">
          <label for="blk-title">Título de la materia / clase</label>
          <input class="input" id="blk-title" required value="${esc(b.title)}" placeholder="ej. Cálculo Diferencial">
        </div>
        <div class="field">
          <label for="blk-day">Día</label>
          <select class="select" id="blk-day">
            ${[1, 2, 3, 4, 5, 6, 7]
              .map((d) => `<option value="${d}" ${b.day_of_week === d ? 'selected' : ''}>${DAYS_ES[d]}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="blk-type">Tipo de sesión</label>
          <select class="select" id="blk-type">
            ${Object.entries(BLOCK_TYPE_LABELS)
              .map(([k, v]) => `<option value="${k}" ${b.block_type === k ? 'selected' : ''}>${v}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="blk-start">Hora de inicio</label>
          <input class="input mono" type="time" id="blk-start" required value="${esc(b.start_time)}">
        </div>
        <div class="field">
          <label for="blk-end">Hora de fin</label>
          <input class="input mono" type="time" id="blk-end" required value="${esc(b.end_time)}">
        </div>
        <div class="field">
          <label for="blk-room">Salón / Edificio</label>
          <input class="input" id="blk-room" value="${esc(b.room)}" placeholder="ej. Edificio 67 · Salón 302">
        </div>
        <div class="field">
          <label for="blk-prof">Profesor</label>
          <input class="input" id="blk-prof" value="${esc(b.professor)}" placeholder="ej. Dr. Andrés Mora">
        </div>
        <div class="field">
          <label for="blk-code">Código / NRC</label>
          <input class="input mono" id="blk-code" value="${esc(b.course_code)}" placeholder="ej. MAT-1210">
        </div>
        <div class="field">
          <label>Color en el horario</label>
          <div class="row-gap" id="blk-color-picker">
            ${PALETTE.map(
              (c) => `
              <button type="button" data-color="${c}" style="width:24px;height:24px;border-radius:50%;border:2px solid ${c === b.color ? 'var(--ink)' : 'transparent'};background:${c};cursor:pointer"></button>
            `
            ).join('')}
          </div>
          <input type="hidden" id="blk-color" value="${esc(b.color)}">
        </div>
      </div>

      <div class="row-between" style="padding-top:10px;border-top:1px solid var(--border)">
        ${isEdit ? `<button class="btn btn-danger-ghost" id="btn-delete-block" type="button">Eliminar clase</button>` : '<span></span>'}
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-block">Cancelar</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Guardar cambios' : 'Agregar al horario'}</button>
        </div>
      </div>
    </form>
    `
  );

  body.querySelectorAll('#blk-color-picker [data-color]').forEach((btn) => {
    btn.addEventListener('click', () => {
      body.querySelector('#blk-color').value = btn.dataset.color;
      body.querySelectorAll('#blk-color-picker [data-color]').forEach((x) => {
        x.style.borderColor = x === btn ? 'var(--ink)' : 'transparent';
      });
    });
  });

  body.querySelector('#btn-cancel-block').addEventListener('click', closeModal);

  const blkAcInp = body.querySelector('#blk-puj-ac');
  const blkAcList = body.querySelector('#blk-puj-ac-list');
  if (blkAcInp && blkAcList) {
    let blkTimer = null;
    blkAcInp.addEventListener('input', () => {
      const q = blkAcInp.value.trim();
      clearTimeout(blkTimer);
      if (q.length < 2) {
        blkAcList.classList.add('hidden');
        return;
      }
      blkTimer = setTimeout(async () => {
        try {
          const res = await api.searchCatalog({ q, open_only: true, page_size: 6 });
          if (!res.items.length) {
            blkAcList.classList.add('hidden');
            return;
          }
          blkAcList.classList.remove('hidden');
          blkAcList.innerHTML = res.items
            .map(
              (it, i) => `
            <button type="button" class="catalog-ac-item" data-bac-idx="${i}">
              <div style="min-width:0">
                <strong>${esc(it.name)}</strong>
                <div class="text-xs muted">ID ${esc(it.course_id)} · ${esc(it.acad_org)}</div>
              </div>
              <span class="mono tag tag-accent">${it.credits} cr.</span>
            </button>
          `
            )
            .join('');
          blkAcList.querySelectorAll('[data-bac-idx]').forEach((btn) => {
            btn.addEventListener('click', () => {
              const chosen = res.items[Number(btn.dataset.bacIdx)];
              body.querySelector('#blk-title').value = chosen.name;
              body.querySelector('#blk-code').value = chosen.course_id;
              blkAcInp.value = `${chosen.course_id} · ${chosen.name}`;
              blkAcList.classList.add('hidden');
            });
          });
        } catch {
          // ignore
        }
      }, 150);
    });
  }

  body.querySelector('#btn-delete-block')?.addEventListener('click', async () => {
    try {
      await api.deleteScheduleBlock(b.id);
      closeModal();
      showToast('Bloque eliminado del horario');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelector('#block-editor-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const payload = {
      semester_id: prefill.semester_id || block?.semester_id || undefined,
      title: body.querySelector('#blk-title').value.trim(),
      course_code: body.querySelector('#blk-code').value.trim(),
      day_of_week: Number(body.querySelector('#blk-day').value),
      start_time: body.querySelector('#blk-start').value,
      end_time: body.querySelector('#blk-end').value,
      room: body.querySelector('#blk-room').value.trim(),
      professor: body.querySelector('#blk-prof').value.trim(),
      block_type: body.querySelector('#blk-type').value,
      color: body.querySelector('#blk-color').value,
    };
    try {
      if (isEdit) {
        await api.updateScheduleBlock(b.id, payload);
        showToast('Clase actualizada', 'success');
      } else {
        await api.createScheduleBlock(payload);
        showToast('Clase agregada a tu horario', 'success');
      }
      closeModal();
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
