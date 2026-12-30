import { api } from './api.js';
import {
  DAYS_ES,
  DAYS_SHORT_ES,
  closeModal,
  esc,
  openModal,
  showToast,
  state,
  timeToMinutes,
} from './state.js';
import { openBlockEditorModal, openClearScheduleModal, openScheduleImporterModal } from './ui_schedule.js';

export async function renderSemestersView(container, app) {
  let summaries = state.semesterSummaries || [];
  try {
    summaries = await api.listSemesterSummaries();
    state.semesterSummaries = summaries;
  } catch {
    // use cached
  }

  const activeId = state.dashboard?.semester?.id;
  if (!state.previewSemesterId || !summaries.some((s) => s.semester.id === state.previewSemesterId)) {
    state.previewSemesterId = activeId || summaries[0]?.semester.id || null;
  }

  const previewSum = summaries.find((s) => s.semester.id === state.previewSemesterId) || summaries[0] || null;
  let previewBlocks = [];
  if (previewSum) {
    try {
      previewBlocks = await api.listSemesterSchedule(previewSum.semester.id);
    } catch {
      previewBlocks = [];
    }
  }

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Archivo Académico · ${summaries.length} semestre(s) guardado(s)</span>
        <h1>Horarios por Semestre</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-primary" id="btn-sem-new" type="button">+ Nuevo semestre</button>
      </div>
    </div>

    <div class="semesters-cards-grid">
      ${summaries
        .map((sum) => {
          const s = sum.semester;
          const isAct = s.id === activeId;
          const isPrev = previewSum?.semester.id === s.id;
          const maxDay = Math.max(1, ...sum.days_counts.slice(0, 6));
          return `
            <article class="semester-card ${isPrev ? 'is-selected' : ''} ${isAct ? 'is-active-sem' : ''}" data-select-sem-card="${esc(s.id)}">
              <div class="row-between">
                <div>
                  <div class="row-gap">
                    <h3>${esc(s.name)}</h3>
                    ${isAct ? `<span class="tag tag-sage">Activo</span>` : ''}
                  </div>
                  <div class="mono text-xs muted" style="margin-top:3px">${esc(s.start_date)} → ${esc(s.end_date)} · Escala 0–${s.grade_scale_max}</div>
                </div>
                <span class="mono tag tag-accent">${sum.weekly_hours.toFixed(1)} h/sem</span>
              </div>

              <div class="sem-mini-metrics">
                <div><strong class="mono">${sum.block_count}</strong><span class="text-xs muted">clases</span></div>
                <div><strong class="mono">${sum.course_count}</strong><span class="text-xs muted">materias</span></div>
                <div><strong class="mono">${sum.total_credits}</strong><span class="text-xs muted">créditos</span></div>
                <div><strong class="mono">${sum.event_count}</strong><span class="text-xs muted">eventos</span></div>
              </div>

              <div class="sem-mini-bars" title="Distribución de clases de Lunes a Sábado">
                ${[0, 1, 2, 3, 4, 5]
                  .map((i) => {
                    const cnt = sum.days_counts[i] || 0;
                    const hPct = cnt === 0 ? 12 : Math.round((cnt / maxDay) * 100);
                    return `
                      <div class="sem-bar-col">
                        <div class="sem-bar-track"><div class="sem-bar-fill" style="height:${hPct}%;opacity:${cnt ? 1 : 0.2}"></div></div>
                        <span class="mono text-xs muted">${DAYS_SHORT_ES[i + 1]}</span>
                      </div>
                    `;
                  })
                  .join('')}
              </div>

              <div class="row-gap" style="flex-wrap:wrap;padding-top:10px;border-top:1px solid var(--border)">
                <button class="btn btn-xs ${isPrev ? 'btn-primary' : ''}" data-preview-sem="${esc(s.id)}" type="button">Ver horario</button>
                ${
                  !isAct
                    ? `<button class="btn btn-xs btn-sage" data-activate-sem="${esc(s.id)}" type="button">Activar</button>`
                    : ''
                }
                <button class="btn btn-xs" data-upload-sem="${esc(s.id)}" type="button">Subir imagen / archivo</button>
                <button class="btn btn-xs btn-ghost" data-dup-sem="${esc(s.id)}" type="button">Duplicar</button>
                <button class="btn btn-xs btn-danger-ghost" data-clear-sem="${esc(s.id)}" type="button" title="Vaciar todas las clases de este semestre">Vaciar</button>
                <button class="btn btn-xs btn-danger-ghost" data-delete-sem="${esc(s.id)}" type="button" title="Eliminar semestre completo">Eliminar</button>
              </div>
            </article>
          `;
        })
        .join('')}
    </div>

    ${
      previewSum
        ? `
      <section class="surface stack-md" style="margin-top:22px">
        <div class="row-between" style="flex-wrap:wrap;gap:12px">
          <div>
            <span class="page-kicker">Vista de horario del periodo seleccionado</span>
            <h2>${esc(previewSum.semester.name)} · ${previewBlocks.length} bloque(s) · ${previewSum.weekly_hours.toFixed(1)} h/semana</h2>
          </div>
          <div class="row-gap" style="flex-wrap:wrap">
            <button class="btn btn-sm btn-primary" id="btn-prev-upload" type="button">Subir imagen / PDF a este semestre</button>
            <button class="btn btn-sm" id="btn-prev-add-block" type="button">+ Agregar clase</button>
            ${
              previewSum.semester.id !== activeId
                ? `<button class="btn btn-sm btn-sage" id="btn-prev-activate" type="button">Activar este semestre</button>`
                : `<button class="btn btn-sm" id="btn-prev-open-main" type="button">Abrir en vista Horario →</button>`
            }
            ${
              previewBlocks.length
                ? `<button class="btn btn-sm btn-danger-ghost" id="btn-prev-clear" type="button">Eliminar horario completo</button>`
                : ''
            }
          </div>
        </div>

        ${
          previewBlocks.length
            ? renderSemesterPreviewGrid(previewBlocks)
            : `<div class="empty-state" style="padding:36px 20px">
                 <h3>Este semestre todavía no tiene horario</h3>
                 <p class="text-sm muted">Sube una captura de pantalla de tu horario, un PDF, Excel o agrega tus clases manualmente en segundos.</p>
                 <div class="row-gap">
                   <button class="btn btn-primary" id="btn-empty-sem-upload" type="button">Subir imagen o archivo</button>
                   <button class="btn" id="btn-empty-sem-add" type="button">+ Agregar primera clase</button>
                 </div>
               </div>`
        }
      </section>
    `
        : ''
    }
  `;

  container.querySelector('#btn-sem-new')?.addEventListener('click', () => openCreateSemesterModal(app));

  container.querySelectorAll('[data-preview-sem]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      state.previewSemesterId = btn.dataset.previewSem;
      renderSemestersView(container, app);
    });
  });

  container.querySelectorAll('[data-select-sem-card]').forEach((card) => {
    card.addEventListener('click', (e) => {
      if (e.target.closest('button')) return;
      state.previewSemesterId = card.dataset.selectSemCard;
      renderSemestersView(container, app);
    });
  });

  container.querySelectorAll('[data-activate-sem]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.stopPropagation();
      await api.activateSemester(btn.dataset.activateSem);
      showToast('Semestre activado', 'success');
      await app.refreshAll();
    });
  });

  container.querySelectorAll('[data-upload-sem]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const s = summaries.find((x) => x.semester.id === btn.dataset.uploadSem)?.semester;
      openScheduleImporterModal(app, { semesterId: s?.id, semesterName: s?.name });
    });
  });

  container.querySelectorAll('[data-dup-sem]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const s = summaries.find((x) => x.semester.id === btn.dataset.dupSem)?.semester;
      if (s) openDuplicateSemesterModal(s, app);
    });
  });

  container.querySelectorAll('[data-clear-sem]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const s = summaries.find((x) => x.semester.id === btn.dataset.clearSem)?.semester;
      if (s) openClearScheduleModal(app, s);
    });
  });

  container.querySelectorAll('[data-delete-sem]').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const s = summaries.find((x) => x.semester.id === btn.dataset.deleteSem)?.semester;
      if (s) openDeleteSemesterModal(s, app);
    });
  });

  if (previewSum) {
    const s = previewSum.semester;
    container.querySelector('#btn-prev-upload')?.addEventListener('click', () =>
      openScheduleImporterModal(app, { semesterId: s.id, semesterName: s.name })
    );
    container.querySelector('#btn-empty-sem-upload')?.addEventListener('click', () =>
      openScheduleImporterModal(app, { semesterId: s.id, semesterName: s.name })
    );
    container.querySelector('#btn-prev-add-block')?.addEventListener('click', () =>
      openBlockEditorModal(null, app, { semester_id: s.id })
    );
    container.querySelector('#btn-empty-sem-add')?.addEventListener('click', () =>
      openBlockEditorModal(null, app, { semester_id: s.id })
    );
    container.querySelector('#btn-prev-activate')?.addEventListener('click', async () => {
      await api.activateSemester(s.id);
      showToast(`Semestre "${s.name}" activado`, 'success');
      await app.refreshAll();
    });
    container.querySelector('#btn-prev-open-main')?.addEventListener('click', () => app.navigate('horario'));
    container.querySelector('#btn-prev-clear')?.addEventListener('click', () => openClearScheduleModal(app, s));

    container.querySelectorAll('[data-sem-edit-block]').forEach((el) => {
      el.addEventListener('click', () => {
        const blk = previewBlocks.find((b) => b.id === el.dataset.semEditBlock);
        if (blk) openBlockEditorModal(blk, app);
      });
    });
  }
}

function renderSemesterPreviewGrid(blocks) {
  const START_H = 6;
  const END_H = 22;
  const PX_H = 42;
  const hasSunday = blocks.some((b) => b.day_of_week === 7);
  const days = hasSunday ? [1, 2, 3, 4, 5, 6, 7] : [1, 2, 3, 4, 5, 6];
  const totalH = (END_H - START_H) * PX_H;

  return `
    <div class="timetable-wrap" style="overflow-x:auto">
      <div style="min-width:700px">
        <div class="timetable-header" style="grid-template-columns:56px repeat(${days.length},minmax(0,1fr))">
          <div class="timetable-header-cell">Hora</div>
          ${days.map((d) => `<div class="timetable-header-cell">${DAYS_ES[d]}</div>`).join('')}
        </div>
        <div class="timetable-body" style="grid-template-columns:56px repeat(${days.length},minmax(0,1fr));height:${totalH + 12}px">
          <div class="time-axis">
            ${Array.from({ length: END_H - START_H + 1 }, (_, i) => {
              const h = START_H + i;
              const isLast = i === END_H - START_H;
              return `<div class="time-tick" style="top:${i * PX_H}px;${isLast ? 'transform:translateY(-85%)' : ''}">${String(h).padStart(2, '0')}:00</div>`;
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
                  const top = ((s - START_H * 60) / 60) * PX_H + 2;
                  const height = Math.max(26, ((e - s) / 60) * PX_H - 4);
                  return `
                    <div class="class-block" data-sem-edit-block="${esc(b.id)}" style="top:${top}px;height:${height}px;background:${esc(b.color)}" title="${esc(b.title)} · ${esc(b.start_time)}–${esc(b.end_time)}">
                      <span class="class-block-time">${esc(b.start_time)}–${esc(b.end_time)}</span>
                      <span class="class-block-title">${esc(b.title)}</span>
                      ${b.room ? `<span class="class-block-room">${esc(b.room)}</span>` : ''}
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

export function openCreateSemesterModal(app) {
  const now = new Date();
  const nextPeriod = now.getMonth() < 6 ? `${now.getFullYear()}-2` : `${now.getFullYear() + 1}-1`;
  const m = openModal(
    'Crear nuevo semestre',
    `
    <form id="create-sem-modal-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="csem-name">Nombre del semestre</label>
          <input class="input" id="csem-name" required value="Semestre ${nextPeriod}" placeholder="ej. Semestre 2027-1">
        </div>
        <div class="field">
          <label for="csem-start">Fecha de inicio</label>
          <input class="input mono" type="date" id="csem-start" required value="${now.toISOString().slice(0, 10)}">
        </div>
        <div class="field">
          <label for="csem-end">Fecha de fin</label>
          <input class="input mono" type="date" id="csem-end" required value="${new Date(Date.now() + 126 * 86400_000).toISOString().slice(0, 10)}">
        </div>
        <div class="field">
          <label for="csem-scale">Escala de calificación</label>
          <select class="select" id="csem-scale">
            <option value="5.0" selected>0.0 – 5.0 (Colombia / Perú)</option>
            <option value="10.0">0.0 – 10.0 (México / España / Argentina)</option>
            <option value="4.0">0.0 – 4.0 (GPA Internacional)</option>
            <option value="100.0">0 – 100 (Porcentual)</option>
          </select>
        </div>
        <div class="field">
          <label for="csem-pass">Nota aprobatoria</label>
          <input class="input mono" type="number" step="0.1" id="csem-pass" required value="3.0">
        </div>
      </div>
      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-csem">Cancelar</button>
        <button class="btn btn-primary" type="submit">Crear y activar semestre</button>
      </div>
    </form>
    `
  );
  m.querySelector('#csem-scale')?.addEventListener('change', (e) => {
    const max = Number(e.target.value);
    m.querySelector('#csem-pass').value = max === 10 ? '6.0' : max === 4 ? '2.0' : max === 100 ? '60' : '3.0';
  });
  m.querySelector('#btn-cancel-csem')?.addEventListener('click', closeModal);
  m.querySelector('#create-sem-modal-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const created = await api.createSemester({
        name: m.querySelector('#csem-name').value.trim(),
        start_date: m.querySelector('#csem-start').value,
        end_date: m.querySelector('#csem-end').value,
        grade_scale_max: Number(m.querySelector('#csem-scale').value) || 5.0,
        passing_grade: Number(m.querySelector('#csem-pass').value) || 3.0,
      });
      state.previewSemesterId = created.id;
      closeModal();
      showToast(`Semestre "${created.name}" creado y activado`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openDuplicateSemesterModal(sourceSem, app) {
  const m = openModal(
    `Duplicar semestre: ${sourceSem.name}`,
    `
    <form id="dup-sem-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="dsem-name">Nombre del nuevo semestre</label>
          <input class="input" id="dsem-name" required value="${esc(sourceSem.name)} (Copia)">
        </div>
        <div class="field">
          <label for="dsem-start">Inicio</label>
          <input class="input mono" type="date" id="dsem-start" required value="${esc(sourceSem.start_date)}">
        </div>
        <div class="field">
          <label for="dsem-end">Fin</label>
          <input class="input mono" type="date" id="dsem-end" required value="${esc(sourceSem.end_date)}">
        </div>
      </div>
      <div class="stack-sm">
        <label class="toggle-chip"><input type="checkbox" id="dsem-courses" checked><span>Copiar materias inscritas</span></label>
        <label class="toggle-chip"><input type="checkbox" id="dsem-schedule" checked><span>Copiar bloques del horario semanal</span></label>
      </div>
      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-dsem">Cancelar</button>
        <button class="btn btn-primary" type="submit">Duplicar y activar</button>
      </div>
    </form>
    `
  );
  m.querySelector('#btn-cancel-dsem')?.addEventListener('click', closeModal);
  m.querySelector('#dup-sem-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const created = await api.duplicateSemester(sourceSem.id, {
        name: m.querySelector('#dsem-name').value.trim(),
        start_date: m.querySelector('#dsem-start').value,
        end_date: m.querySelector('#dsem-end').value,
        copy_courses: Boolean(m.querySelector('#dsem-courses').checked),
        copy_schedule: Boolean(m.querySelector('#dsem-schedule').checked),
      });
      state.previewSemesterId = created.id;
      closeModal();
      showToast(`Semestre "${created.name}" duplicado`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openDeleteSemesterModal(sem, app) {
  const m = openModal(
    `Eliminar semestre "${sem.name}"`,
    `
    <div class="stack-md">
      <div class="alert-banner alert-danger" style="margin:0">
        Esta acción eliminará permanentemente el semestre <strong>${esc(sem.name)}</strong>, incluyendo todo su horario, materias, notas, eventos y tareas asociadas.
      </div>
      <div class="row-between">
        <button class="btn" type="button" id="btn-cancel-del-sem">Cancelar</button>
        <button class="btn btn-vermilion" type="button" id="btn-confirm-del-sem">Sí, eliminar semestre</button>
      </div>
    </div>
    `
  );
  m.querySelector('#btn-cancel-del-sem')?.addEventListener('click', closeModal);
  m.querySelector('#btn-confirm-del-sem')?.addEventListener('click', async () => {
    try {
      await api.deleteSemester(sem.id);
      if (state.previewSemesterId === sem.id) state.previewSemesterId = null;
      closeModal();
      showToast(`Semestre "${sem.name}" eliminado`);
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
