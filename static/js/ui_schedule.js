import { api } from './api.js';
import {
  BLOCK_TYPE_LABELS,
  DAYS_ES,
  DAYS_SHORT_ES,
  PALETTE,
  closeModal,
  esc,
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
  if (!state.selectedMobileDay) {
    state.selectedMobileDay = todayWd <= 6 ? todayWd : 1;
  }

  const totalHours = blocks.reduce((acc, b) => {
    return acc + Math.max(0, timeToMinutes(b.end_time) - timeToMinutes(b.start_time)) / 60;
  }, 0);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Horario Semanal · ${blocks.length} bloques · ${totalHours.toFixed(1)} h/semana</span>
        <h1>Tu horario universitario</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-primary" id="btn-open-importer" type="button">Subir horario (Imagen / PDF / Excel)</button>
        <button class="btn" id="btn-add-block" type="button">+ Agregar clase</button>
        <a class="btn" href="/api/calendar/schedule.ics" download>Exportar .ics</a>
      </div>
    </div>

    ${renderPendingImportCard()}

    <!-- Mobile Day Pills -->
    <div class="day-selector-mobile" id="mobile-day-pills">
      ${[1, 2, 3, 4, 5, 6]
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

    <!-- Desktop / Tablet 6-Day Visual Time Grid -->
    <div class="timetable-wrap timetable-desktop-only">
      <div class="timetable-header">
        <div class="timetable-header-cell">Hora</div>
        ${[1, 2, 3, 4, 5, 6]
          .map(
            (d) => `
          <div class="timetable-header-cell ${d === todayWd ? 'is-today' : ''}">
            ${DAYS_ES[d]}${d === todayWd ? ' · Hoy' : ''}
          </div>
        `
          )
          .join('')}
      </div>
      <div class="timetable-body" style="height:${(END_HOUR - START_HOUR) * PX_PER_HOUR}px">
        <div class="time-axis">
          ${Array.from({ length: END_HOUR - START_HOUR + 1 }, (_, i) => {
            const h = START_HOUR + i;
            const top = i * PX_PER_HOUR;
            return `<div class="time-tick" style="top:${top}px">${String(h).padStart(2, '0')}:00</div>`;
          }).join('')}
        </div>
        ${[1, 2, 3, 4, 5, 6]
          .map((day) => renderDayColumn(day, blocks, todayWd, state.dashboard?.local_time))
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

  container.querySelectorAll('[data-mday]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.selectedMobileDay = Number(btn.dataset.mday);
      renderScheduleView(container, app);
    });
  });

  container.querySelector('#btn-open-importer')?.addEventListener('click', () => openScheduleImporterModal(app));
  container.querySelector('#empty-open-importer')?.addEventListener('click', () => openScheduleImporterModal(app));
  container.querySelector('#empty-seed-demo')?.addEventListener('click', async () => {
    await api.seedDemo();
    showToast('Horario de ejemplo cargado', 'success');
    await app.refreshAll();
  });
  container.querySelector('#btn-add-block')?.addEventListener('click', () => openBlockEditorModal(null, app));

  container.querySelectorAll('[data-edit-block]').forEach((el) => {
    el.addEventListener('click', () => {
      const blk = blocks.find((b) => b.id === el.dataset.editBlock);
      if (blk) openBlockEditorModal(blk, app);
    });
  });

  wirePendingImportHandlers(container, app);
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
    </div>
  `
    )
    .join('');
}

function renderDayColumn(day, blocks, todayWd, localTime) {
  const dayBlocks = blocks.filter((b) => b.day_of_week === day);
  const hourLines = Array.from({ length: END_HOUR - START_HOUR }, (_, i) => {
    return `<div class="hour-line" style="top:${i * PX_PER_HOUR}px"></div>`;
  }).join('');

  let nowLine = '';
  if (day === todayWd && localTime) {
    const mins = timeToMinutes(localTime);
    if (mins >= START_HOUR * 60 && mins <= END_HOUR * 60) {
      const top = ((mins - START_HOUR * 60) / 60) * PX_PER_HOUR;
      nowLine = `<div class="now-time-line" style="top:${top}px"></div>`;
    }
  }

  const cards = dayBlocks
    .map((b) => {
      const s = Math.max(START_HOUR * 60, timeToMinutes(b.start_time));
      const e = Math.min(END_HOUR * 60, timeToMinutes(b.end_time));
      const top = ((s - START_HOUR * 60) / 60) * PX_PER_HOUR + 2;
      const height = Math.max(30, ((e - s) / 60) * PX_PER_HOUR - 4);
      return `
        <div
          class="class-block"
          data-edit-block="${esc(b.id)}"
          style="top:${top}px;height:${height}px;background:${esc(b.color)}"
          title="${esc(b.title)} · ${esc(b.start_time)}–${esc(b.end_time)} · ${esc(b.room)}"
        >
          <span class="class-block-time">${esc(b.start_time)} – ${esc(b.end_time)}</span>
          <span class="class-block-title">${esc(b.title)}</span>
          ${b.room ? `<span class="class-block-room">${esc(b.room)}</span>` : ''}
        </div>
      `;
    })
    .join('');

  return `<div class="day-column ${day === todayWd ? 'is-today' : ''}">${hourLines}${nowLine}${cards}</div>`;
}

function renderPendingImportCard() {
  const imp = state.pendingScheduleImport;
  if (!imp) return '';

  const formatLabels = {
    image_ocr_2d_grid: 'OCR Espacial 2D (Imagen)',
    image_ocr_text: 'OCR de Texto (Imagen)',
    pdf_layout: 'PDF con Columnas',
    pdf_ocr_fallback: 'PDF Escaneado (OCR)',
    spreadsheet_excel: 'Hoja Excel (.xlsx)',
    spreadsheet_csv: 'Tabla CSV',
    icalendar_ics: 'Calendario .ics',
    pasted_text: 'Texto del portal',
  };

  return `
    <section class="surface stack-md" id="import-review-panel" style="margin-bottom:22px;border-color:var(--accent)">
      <div class="row-between">
        <div>
          <span class="tag tag-accent">${esc(formatLabels[imp.source_format] || imp.source_format)}</span>
          <h2 style="margin-top:6px">Revisión del horario interpretado</h2>
          <p class="text-sm muted">
            ${imp.stats.total_blocks} bloques · ${imp.stats.unique_subjects} materias · ${imp.stats.total_weekly_hours} h/semana · confianza media ${Math.round(imp.stats.avg_confidence * 100)}%
          </p>
        </div>
        <button class="btn btn-sm btn-ghost" id="btn-discard-import" type="button">Descartar</button>
      </div>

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
      showToast(`Se importaron ${added.length} bloques a tu horario`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

export function openScheduleImporterModal(app) {
  const body = openModal(
    'Importar horario universitario',
    `
    <div class="stack-md">
      <div class="tabs-bar">
        <button class="tab-btn active" id="imp-tab-file" type="button">Subir archivo (Imagen / PDF / Excel / ICS)</button>
        <button class="tab-btn" id="imp-tab-text" type="button">Pegar texto del portal</button>
      </div>

      <div id="imp-pane-file" class="stack-md">
        <div class="dropzone" id="schedule-dropzone">
          <p style="font-weight:600;font-size:1rem">Arrastra tu horario aquí o haz clic para seleccionar</p>
          <p class="text-sm muted" style="margin-top:4px">
            Detectamos automáticamente días, franjas horarias, nombre de materia, salón y profesor.
          </p>
          <div class="dropzone-formats">
            <span class="tag">PNG / JPG / WebP (OCR 2D)</span>
            <span class="tag">PDF Universitario</span>
            <span class="tag">Excel .xlsx / .csv</span>
            <span class="tag">Calendario .ics</span>
          </div>
          <input type="file" id="schedule-file-input" class="hidden" accept=".png,.jpg,.jpeg,.webp,.pdf,.xlsx,.xls,.ods,.csv,.tsv,.ics,.txt">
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

  const handleFile = async (file) => {
    if (!file) return;
    statusEl.innerHTML = `<div class="row-gap"><div class="spinner" style="width:18px;height:18px"></div><span>Analizando <strong>${esc(file.name)}</strong> (detectando columnas, franjas y materias)…</span></div>`;
    try {
      const result = await api.parseScheduleUpload(file);
      state.pendingScheduleImport = result;
      closeModal();
      showToast(`Interpretación lista: ${result.stats.total_blocks} bloques detectados`, 'success');
      app.renderCurrent();
    } catch (err) {
      statusEl.innerHTML = `<div class="alert-banner alert-danger">${esc(err.message)}</div>`;
    }
  };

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
      state.pendingScheduleImport = result;
      closeModal();
      showToast(`Se detectaron ${result.stats.total_blocks} bloques horarios`, 'success');
      app.renderCurrent();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openBlockEditorModal(block, app) {
  const isEdit = Boolean(block);
  const b = block || {
    title: '',
    course_code: '',
    day_of_week: 1,
    start_time: '09:00',
    end_time: '11:00',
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
