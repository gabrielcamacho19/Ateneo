import { api } from './api.js';
import {
  PALETTE,
  closeModal,
  esc,
  initials,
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

  const whatIf = Boolean(state.whatIfMode);
  const sim = computeSimulatedOverview(ov, whatIf ? state.whatIfScores : {});
  const semGpa = ov.semester_gpa != null ? ov.semester_gpa.toFixed(2) : '—';
  const simGpa = sim.gpa != null ? sim.gpa.toFixed(2) : '—';
  const projGpa = ov.projected_gpa != null ? ov.projected_gpa.toFixed(2) : '—';
  const friends = state.social?.friends || [];

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Rendimiento Académico · Escala 0.0 – ${ov.scale_max.toFixed(1)} · Aprobatoria ${ov.passing_grade.toFixed(1)}</span>
        <h1>Materias, notas y simulador What-If</h1>
      </div>
      <div class="page-actions">
        <button class="btn" id="btn-open-puj-catalog" type="button">Catálogo PUJ (${(state.catalogMeta?.total_courses || 7846).toLocaleString('es-CO')})</button>
        <button class="btn ${whatIf ? 'btn-vermilion' : ''}" id="btn-toggle-whatif" type="button">
          ${whatIf ? 'Salir de simulación What-If' : '✨ Simulador What-If'}
        </button>
        <button class="btn btn-primary" id="btn-new-course" type="button">+ Nueva materia</button>
      </div>
    </div>

    ${
      whatIf
        ? `
      <div class="alert-banner alert-warn row-between" style="margin-bottom:18px">
        <div>
          <strong>Modo Simulación What-If activo:</strong> desliza los cortes pendientes para proyectar tu promedio semestral en vivo sin alterar tus notas reales.
        </div>
        <button class="btn btn-xs" id="btn-reset-whatif" type="button">Restablecer sliders</button>
      </div>
    `
        : ''
    }

    <section class="metrics-row" style="grid-template-columns:repeat(3,minmax(0,1fr))">
      <div class="metric-tile">
        <span class="metric-label">${whatIf ? 'Promedio simulado (What-If)' : 'Promedio ponderado actual'}</span>
        <span class="metric-value mono" id="metric-gpa-live" style="color:${whatIf ? 'var(--vermilion)' : 'var(--ink)'}">${whatIf ? simGpa : semGpa}</span>
        <span class="metric-sub">${whatIf ? `Real actual: ${semGpa} · cambia al mover sliders` : 'Ponderado por créditos en cortes evaluados'}</span>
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
          ? ov.courses
              .map((cs) => renderCourseCard(cs, ov, whatIf, sim.byCourse[cs.course.id], findFriendsInCourse(cs.course, friends)))
              .join('')
          : `<div class="surface empty-state" style="grid-column:1/-1">
               <h3>Sin materias registradas</h3>
               <p class="text-sm muted">Crea una materia manualmente o sube tu horario para registrarlas automáticamente.</p>
             </div>`
      }
    </div>
  `;

  container.querySelector('#btn-open-puj-catalog')?.addEventListener('click', () => app.navigate('catalogo'));

  container.querySelector('#btn-toggle-whatif')?.addEventListener('click', () => {
    state.whatIfMode = !state.whatIfMode;
    renderCoursesView(container, app);
  });

  container.querySelector('#btn-reset-whatif')?.addEventListener('click', () => {
    state.whatIfScores = {};
    renderCoursesView(container, app);
  });

  container.querySelector('#btn-new-course')?.addEventListener('click', () => openCourseModal(null, app));

  // Live What-If sliders (updates GPA & course pill instantaneously without re-rendering input focus)
  container.querySelectorAll('[data-whatif-slider]').forEach((slider) => {
    slider.addEventListener('input', () => {
      const gid = slider.dataset.whatifSlider;
      const val = Number(slider.value);
      state.whatIfScores[gid] = val;
      const valEl = container.querySelector(`[data-whatif-val="${gid}"]`);
      if (valEl) valEl.textContent = val.toFixed(1);

      const nextSim = computeSimulatedOverview(ov, state.whatIfScores);
      const liveGpa = container.querySelector('#metric-gpa-live');
      if (liveGpa) liveGpa.textContent = nextSim.gpa != null ? nextSim.gpa.toFixed(2) : '—';
      for (const cs of ov.courses) {
        const cSim = nextSim.byCourse[cs.course.id];
        const pill = container.querySelector(`[data-sim-pill="${cs.course.id}"]`);
        if (pill && cSim != null) pill.textContent = cSim.toFixed(2);
      }
    });
  });

  // Jump to friend in course
  container.querySelectorAll('[data-jump-friend]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.socialTab = 'circulo';
      state.selectedFriendIds = [btn.dataset.jumpFriend];
      app.navigate('amigos');
    });
  });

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

function computeSimulatedOverview(ov, simScores) {
  let wSum = 0;
  let cSum = 0;
  const byCourse = {};

  for (const cs of ov.courses) {
    let gw = 0;
    let pts = 0;
    for (const g of cs.items) {
      const effective = g.score != null ? g.score : simScores[g.id] ?? null;
      if (effective != null) {
        const norm = g.max_score > 0 && Math.abs(g.max_score - ov.scale_max) > 1e-6
          ? (effective / g.max_score) * ov.scale_max
          : effective;
        gw += g.weight_percent;
        pts += norm * (g.weight_percent / 100);
      }
    }
    const avg = gw > 0 ? pts / (gw / 100) : null;
    byCourse[cs.course.id] = avg;
    if (avg != null && cs.course.credits > 0) {
      wSum += avg * cs.course.credits;
      cSum += cs.course.credits;
    }
  }
  return { gpa: cSum > 0 ? wSum / cSum : null, byCourse };
}

function findFriendsInCourse(course, friends) {
  const norm = (s) => String(s || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();
  const cName = norm(course.name);
  const cCode = norm(course.code);
  return friends.filter((f) =>
    (f.blocks || []).some((b) => {
      const bn = norm(b.title);
      const bc = norm(b.course_code);
      return (cCode && bc && cCode === bc) || (cName && bn && (bn === cName || bn.includes(cName) || cName.includes(bn)));
    })
  );
}

function renderCourseCard(cs, ov, whatIf, simAvg, sharedFriends) {
  const c = cs.course;
  const avgDisplay = whatIf && simAvg != null
    ? simAvg.toFixed(2)
    : cs.current_average_on_graded != null
      ? cs.current_average_on_graded.toFixed(2)
      : '—';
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
          <div class="grade-pill-big" data-sim-pill="${esc(c.id)}" style="${whatIf ? 'border-color:var(--vermilion);color:var(--vermilion)' : ''}" title="Promedio sobre ${cs.graded_weight_percent}% evaluado">${avgDisplay}</div>
        </div>

        ${
          sharedFriends.length
            ? `<div class="row-gap">
                 <span class="text-xs muted">Compañeros:</span>
                 ${sharedFriends
                   .map(
                     (f) => `<button class="btn btn-xs" data-jump-friend="${esc(f.id)}" type="button" title="Cruzar horario con ${esc(f.name)}">
                               <span class="avatar-dot-inline" style="background:${esc(f.avatar_color)}">${esc(initials(f.name))}</span> ${esc(f.name.split(' ')[0])}
                             </button>`
                   )
                   .join('')}
               </div>`
            : ''
        }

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
                  .map((g) => {
                    if (whatIf && g.score == null) {
                      const simVal = state.whatIfScores[g.id] ?? ov.passing_grade;
                      return `
                        <div class="whatif-row">
                          <div class="row-between">
                            <span class="text-sm">${esc(g.name)} <span class="mono text-xs muted">(${g.weight_percent}%)</span></span>
                            <strong class="mono text-sm" style="color:var(--vermilion)" data-whatif-val="${esc(g.id)}">${simVal.toFixed(1)}</strong>
                          </div>
                          <input type="range" class="whatif-slider" min="0" max="${ov.scale_max}" step="0.1" value="${simVal}" data-whatif-slider="${esc(g.id)}">
                        </div>
                      `;
                    }
                    return `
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
                    `;
                  })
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
      ${
        !isEdit
          ? `
        <div class="catalog-ac-box">
          <label for="crs-puj-ac" class="text-xs muted" style="font-weight:600;display:block;margin-bottom:5px">Autocompletar desde Catálogo PUJ (7,846 materias oficiales)</label>
          <input class="input" id="crs-puj-ac" placeholder="Escribe ej. Análisis de Algoritmos, Cálculo, 004181…" autocomplete="off" style="padding:7px 10px;font-size:0.85rem">
          <div class="catalog-ac-list hidden" id="crs-puj-ac-list"></div>
        </div>
      `
          : ''
      }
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

  // Live PUJ Catalog autocomplete inside New Course modal
  const acInput = body.querySelector('#crs-puj-ac');
  const acList = body.querySelector('#crs-puj-ac-list');
  if (acInput && acList) {
    let acTimer = null;
    acInput.addEventListener('input', () => {
      const q = acInput.value.trim();
      clearTimeout(acTimer);
      if (q.length < 2) {
        acList.classList.add('hidden');
        acList.innerHTML = '';
        return;
      }
      acTimer = setTimeout(async () => {
        try {
          const res = await api.searchCatalog({ q, open_only: true, page_size: 6 });
          if (!res.items.length) {
            acList.classList.add('hidden');
            return;
          }
          acList.classList.remove('hidden');
          acList.innerHTML = res.items
            .map(
              (it, i) => `
            <button type="button" class="catalog-ac-item" data-ac-idx="${i}">
              <div style="min-width:0">
                <strong>${esc(it.name)}</strong>
                <div class="text-xs muted">ID ${esc(it.course_id)} · ${esc(it.acad_org)} · ${esc(it.career)}</div>
              </div>
              <span class="mono tag tag-accent">${it.credits} cr.</span>
            </button>
          `
            )
            .join('');
          acList.querySelectorAll('[data-ac-idx]').forEach((btn) => {
            btn.addEventListener('click', () => {
              const chosen = res.items[Number(btn.dataset.acIdx)];
              body.querySelector('#crs-name').value = chosen.name;
              body.querySelector('#crs-code').value = chosen.course_id;
              body.querySelector('#crs-credits').value = chosen.credits || 2;
              acInput.value = `${chosen.course_id} · ${chosen.name}`;
              acList.classList.add('hidden');
            });
          });
        } catch {
          // ignore
        }
      }, 150);
    });
  }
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
