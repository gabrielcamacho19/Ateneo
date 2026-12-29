import { api } from './api.js';
import {
  PALETTE,
  closeModal,
  esc,
  openModal,
  showToast,
  state,
} from './state.js';

export function renderCoursesView(container, app) {
  const ov = state.gradesOverview;
  if (!ov) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div></div>`;
    return;
  }

  const semGpa = ov.semester_gpa != null ? ov.semester_gpa.toFixed(2) : '—';
  const projGpa = ov.projected_gpa != null ? ov.projected_gpa.toFixed(2) : '—';

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Rendimiento Académico · Escala 0.0 – ${ov.scale_max.toFixed(1)} · Aprobatoria ${ov.passing_grade.toFixed(1)}</span>
        <h1>Materias, notas y simulador de promedio</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-primary" id="btn-new-course" type="button">+ Nueva materia</button>
      </div>
    </div>

    <section class="metrics-row" style="grid-template-columns:repeat(3,minmax(0,1fr))">
      <div class="metric-tile">
        <span class="metric-label">Promedio ponderado actual</span>
        <span class="metric-value mono">${semGpa}</span>
        <span class="metric-sub">Ponderado por créditos en cortes evaluados</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Promedio proyectado</span>
        <span class="metric-value mono">${projGpa}</span>
        <span class="metric-sub">Incluyendo metas de materias sin cortes</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Créditos inscritos</span>
        <span class="metric-value mono">${ov.total_credits}</span>
        <span class="metric-sub">${ov.courses.length} materias activas este semestre</span>
      </div>
    </section>

    <div class="courses-grid">
      ${
        ov.courses.length
          ? ov.courses.map((cs) => renderCourseCard(cs, ov)).join('')
          : `<div class="surface empty-state" style="grid-column:1/-1">
               <h3>Sin materias registradas</h3>
               <p class="text-sm muted">Crea una materia manualmente o sube tu horario para registrarlas automáticamente.</p>
             </div>`
      }
    </div>
  `;

  container.querySelector('#btn-new-course')?.addEventListener('click', () => openCourseModal(null, app));

  // Absence +/- handlers
  container.querySelectorAll('[data-abs-delta]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const cid = btn.dataset.courseId;
      const delta = Number(btn.dataset.absDelta);
      const cs = ov.courses.find((x) => x.course.id === cid);
      if (!cs) return;
      try {
        await api.updateCourse(cid, { absences: Math.max(0, cs.course.absences + delta) });
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Inline grade score editing
  container.querySelectorAll('[data-grade-score-id]').forEach((input) => {
    input.addEventListener('change', async () => {
      const id = input.dataset.gradeScoreId;
      const raw = input.value.trim();
      const score = raw === '' ? null : Number(raw);
      if (score !== null && (Number.isNaN(score) || score < 0 || score > ov.scale_max)) {
        showToast(`Ingresa una nota entre 0.0 y ${ov.scale_max.toFixed(1)}`, 'error');
        return;
      }
      try {
        await api.updateGradeItem(id, { score });
        showToast('Nota actualizada — promedio recalculado', 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Delete grade item
  container.querySelectorAll('[data-del-grade]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.deleteGradeItem(btn.dataset.delGrade);
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Add grade item
  container.querySelectorAll('[data-add-grade-course]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const cid = btn.dataset.addGradeCourse;
      const cs = ov.courses.find((x) => x.course.id === cid);
      openAddGradeModal(cs.course, ov.scale_max, app);
    });
  });

  // Edit course
  container.querySelectorAll('[data-edit-course]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const cs = ov.courses.find((x) => x.course.id === btn.dataset.editCourse);
      if (cs) openCourseModal(cs.course, app);
    });
  });
}

function renderCourseCard(cs, ov) {
  const c = cs.course;
  const avgDisplay = cs.current_average_on_graded != null ? cs.current_average_on_graded.toFixed(2) : '—';
  const statusMap = {
    aprobado_seguro: { cls: 'tag-sage', text: 'Aprobada con acumulado' },
    alcanzable: { cls: 'tag-accent', text: `Necesitas ${cs.needed_to_pass?.toFixed(2)} en el ${cs.remaining_weight_percent}% restante` },
    exigente: { cls: 'tag-ochre', text: `Reto alto: necesitas ${cs.needed_to_pass?.toFixed(2)} para pasar` },
    imposible: { cls: 'tag-vermilion', text: `No alcanza con el ${cs.remaining_weight_percent}% restante` },
    sin_notas: { cls: '', text: 'Sin cortes calificados aún' },
  };
  const st = statusMap[cs.pass_status] || statusMap.sin_notas;
  const absDanger = cs.absence_percent >= 75;

  return `
    <article class="course-card">
      <div class="course-card-band" style="background:${esc(c.color)}"></div>
      <div class="course-card-body">
        <div class="course-card-top">
          <div style="min-width:0">
            <div class="row-gap">
              ${c.code ? `<span class="mono text-xs muted">${esc(c.code)}</span>` : ''}
              <span class="text-xs muted">${c.credits} cr.</span>
            </div>
            <h3 style="font-size:1.1rem;margin-top:2px">${esc(c.name)}</h3>
            <p class="text-xs muted">${esc(c.professor || 'Docente por asignar')}${c.room ? ` · ${esc(c.room)}` : ''}</p>
          </div>
          <div class="grade-pill-big" title="Promedio sobre ${cs.graded_weight_percent}% evaluado">${avgDisplay}</div>
        </div>

        <!-- Simulator banner -->
        <div class="stack-sm">
          <div class="row-between">
            <span class="tag ${st.cls}">${esc(st.text)}</span>
            <span class="mono text-xs muted">${cs.current_weighted_points.toFixed(2)} / ${ov.scale_max.toFixed(1)} acum.</span>
          </div>
          <div class="progress-track">
            <div class="progress-fill" style="width:${Math.min(100, (cs.current_weighted_points / ov.scale_max) * 100)}%;background:${esc(c.color)}"></div>
          </div>
          ${
            cs.needed_for_target != null && cs.remaining_weight_percent > 0
              ? `<p class="text-xs muted">Para tu meta (<strong class="mono">${c.target_grade.toFixed(1)}</strong>): necesitas <strong class="mono">${cs.needed_for_target.toFixed(2)}</strong> en el ${cs.remaining_weight_percent}% faltante.</p>`
              : ''
          }
        </div>

        <!-- Attendance tracker -->
        <div class="row-between" style="padding:9px 12px;border-radius:9px;background:var(--bg-elevated);border:1px solid var(--border)">
          <div>
            <span class="text-xs muted" style="font-weight:600">Control de fallas</span>
            <div class="mono text-sm" style="color:${absDanger ? 'var(--vermilion)' : 'var(--ink)'}">
              ${c.absences} / ${c.max_absences} (${cs.absence_percent}%)
            </div>
          </div>
          <div class="row-gap">
            <button class="btn btn-xs" data-course-id="${esc(c.id)}" data-abs-delta="-1" type="button" title="Restar falla">−</button>
            <button class="btn btn-xs" data-course-id="${esc(c.id)}" data-abs-delta="1" type="button" title="Registrar falla">+ Falla</button>
          </div>
        </div>

        <!-- Cortes & Grades table -->
        <div>
          <div class="row-between" style="margin-bottom:6px">
            <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Cortes y evaluaciones (${cs.graded_weight_percent}% evaluado)</span>
            <button class="btn btn-xs btn-ghost" data-add-grade-course="${esc(c.id)}" type="button">+ Corte</button>
          </div>
          ${
            cs.items.length
              ? cs.items
                  .map(
                    (g) => `
                <div class="grade-row">
                  <span>${esc(g.name)}</span>
                  <span class="mono text-xs muted">${g.weight_percent}%</span>
                  <input
                    class="grade-score-input"
                    type="number"
                    step="0.1"
                    min="0"
                    max="${ov.scale_max}"
                    placeholder="—"
                    value="${g.score != null ? g.score : ''}"
                    data-grade-score-id="${esc(g.id)}"
                    aria-label="Nota de ${esc(g.name)}"
                  >
                  <button class="btn btn-xs btn-danger-ghost" data-del-grade="${esc(g.id)}" type="button" title="Eliminar corte">✕</button>
                </div>
              `
                  )
                  .join('')
              : `<p class="text-xs muted">Añade los porcentajes del syllabus para simular cuánto necesitas en el final.</p>`
          }
        </div>

        <div class="row-between" style="padding-top:8px;border-top:1px solid var(--border)">
          <span class="text-xs muted">Meta: <strong class="mono">${c.target_grade.toFixed(1)}</strong></span>
          <button class="btn btn-xs btn-ghost" data-edit-course="${esc(c.id)}" type="button">Editar materia</button>
        </div>
      </div>
    </article>
  `;
}

function openCourseModal(course, app) {
  const isEdit = Boolean(course);
  const c = course || {
    name: '',
    code: '',
    professor: '',
    room: '',
    credits: 3,
    max_absences: 8,
    target_grade: 4.2,
    color: PALETTE[0],
  };

  const body = openModal(
    isEdit ? `Editar ${c.name}` : 'Nueva materia',
    `
    <form id="course-modal-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="crs-name">Nombre de la materia</label>
          <input class="input" id="crs-name" required value="${esc(c.name)}" placeholder="ej. Cálculo Integral">
        </div>
        <div class="field">
          <label for="crs-code">Código / NRC</label>
          <input class="input mono" id="crs-code" value="${esc(c.code)}" placeholder="ej. MAT-1220">
        </div>
        <div class="field">
          <label for="crs-credits">Créditos</label>
          <input class="input mono" type="number" step="0.5" min="0" id="crs-credits" value="${c.credits}">
        </div>
        <div class="field">
          <label for="crs-prof">Profesor</label>
          <input class="input" id="crs-prof" value="${esc(c.professor)}">
        </div>
        <div class="field">
          <label for="crs-room">Salón habitual</label>
          <input class="input" id="crs-room" value="${esc(c.room)}">
        </div>
        <div class="field">
          <label for="crs-max-abs">Máximo de fallas permitidas</label>
          <input class="input mono" type="number" min="1" id="crs-max-abs" value="${c.max_absences}">
        </div>
        <div class="field">
          <label for="crs-target">Nota meta</label>
          <input class="input mono" type="number" step="0.1" min="0" max="100" id="crs-target" value="${c.target_grade}">
        </div>
      </div>

      <div class="row-between" style="padding-top:10px;border-top:1px solid var(--border)">
        ${isEdit ? `<button class="btn btn-danger-ghost" id="btn-del-course" type="button">Eliminar materia</button>` : '<span></span>'}
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-crs">Cancelar</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Guardar' : 'Crear materia'}</button>
        </div>
      </div>
    </form>
    `
  );

  body.querySelector('#btn-cancel-crs').addEventListener('click', closeModal);
  body.querySelector('#btn-del-course')?.addEventListener('click', async () => {
    try {
      await api.deleteCourse(c.id);
      closeModal();
      showToast('Materia eliminada');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelector('#course-modal-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const payload = {
      name: body.querySelector('#crs-name').value.trim(),
      code: body.querySelector('#crs-code').value.trim(),
      credits: Number(body.querySelector('#crs-credits').value) || 3,
      professor: body.querySelector('#crs-prof').value.trim(),
      room: body.querySelector('#crs-room').value.trim(),
      max_absences: Number(body.querySelector('#crs-max-abs').value) || 8,
      target_grade: Number(body.querySelector('#crs-target').value) || 4.0,
    };
    try {
      if (isEdit) {
        await api.updateCourse(c.id, payload);
        showToast('Materia actualizada', 'success');
      } else {
        await api.createCourse(payload);
        showToast('Materia creada', 'success');
      }
      closeModal();
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openAddGradeModal(course, scaleMax, app) {
  const body = openModal(
    `Nuevo corte · ${course.name}`,
    `
    <form id="grade-add-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="gr-name">Nombre de la evaluación</label>
          <input class="input" id="gr-name" required placeholder="ej. Parcial 2, Proyecto Final, Quices">
        </div>
        <div class="field">
          <label for="gr-weight">Porcentaje (%)</label>
          <input class="input mono" type="number" step="1" min="1" max="100" id="gr-weight" required value="25">
        </div>
        <div class="field">
          <label for="gr-score">Nota obtenida (opcional)</label>
          <input class="input mono" type="number" step="0.1" min="0" max="${scaleMax}" id="gr-score" placeholder="Vacío si falta">
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-gr">Cancelar</button>
          <button class="btn btn-primary" type="submit">Guardar corte</button>
        </div>
      </div>
    </form>
    `
  );
  body.querySelector('#btn-cancel-gr').addEventListener('click', closeModal);
  body.querySelector('#grade-add-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const rawScore = body.querySelector('#gr-score').value.trim();
    try {
      await api.createGradeItem({
        course_id: course.id,
        name: body.querySelector('#gr-name').value.trim(),
        weight_percent: Number(body.querySelector('#gr-weight').value),
        score: rawScore === '' ? null : Number(rawScore),
        max_score: scaleMax,
      });
      closeModal();
      showToast('Corte agregado', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
