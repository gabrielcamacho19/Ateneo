import { api } from './api.js';
import { playSfx } from './audio.js';
import { burstConfetti } from './fx.js';
import {
  closeModal,
  esc,
  formatDateShortEs,
  openModal,
  showToast,
  state,
} from './state.js';
import { openProcrastinationRoulette } from './ui_roulette.js';

export function renderTasksView(container, app) {
  const allTasks = state.tasks || [];
  const courses = state.courses || [];
  const fCourse = state.taskFilterCourse || '';
  const fPrio = state.taskFilterPriority || '';
  const fSearch = (state.taskSearch || '').trim().toLowerCase();

  const tasks = allTasks.filter((t) => {
    if (fCourse && t.course_name !== fCourse) return false;
    if (fPrio && t.priority !== fPrio) return false;
    if (
      fSearch &&
      !t.title.toLowerCase().includes(fSearch) &&
      !(t.description || '').toLowerCase().includes(fSearch) &&
      !(t.course_name || '').toLowerCase().includes(fSearch)
    ) {
      return false;
    }
    return true;
  });

  const todo = tasks.filter((t) => t.status === 'todo');
  const prog = tasks.filter((t) => t.status === 'in_progress');
  const done = tasks.filter((t) => t.status === 'done');

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Entregas, talleres y proyectos · ${todo.length + prog.length} pendientes · Arrastra tarjetas entre columnas</span>
        <h1>Tablero académico de tareas</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-vermilion" id="btn-tasks-roulette" type="button">🎯 ¿Por dónde empiezo?</button>
        <div class="tabs-bar">
          <button class="tab-btn ${state.taskViewMode === 'kanban' ? 'active' : ''}" data-tmode="kanban" type="button">Tablero</button>
          <button class="tab-btn ${state.taskViewMode === 'list' ? 'active' : ''}" data-tmode="list" type="button">Lista</button>
        </div>
        <button class="btn btn-primary" id="btn-new-task" type="button">+ Nueva tarea</button>
      </div>
    </div>

    <!-- Filters Bar -->
    <div class="schedule-toolbar" style="margin-bottom:16px">
      <div class="row-gap" style="flex:1;min-width:220px">
        <input class="input" id="tsk-filter-search" placeholder="Buscar entregas o talleres…" value="${esc(state.taskSearch || '')}" style="max-width:260px;padding:6px 10px;font-size:0.84rem">
        <select class="select" id="tsk-filter-course" style="width:auto;padding:6px 10px;font-size:0.84rem">
          <option value="">Todas las materias</option>
          ${courses.map((c) => `<option value="${esc(c.name)}" ${fCourse === c.name ? 'selected' : ''}>${esc(c.name)}</option>`).join('')}
        </select>
        <select class="select" id="tsk-filter-prio" style="width:auto;padding:6px 10px;font-size:0.84rem">
          <option value="">Todas las prioridades</option>
          <option value="alta" ${fPrio === 'alta' ? 'selected' : ''}>Prioridad alta</option>
          <option value="media" ${fPrio === 'media' ? 'selected' : ''}>Prioridad media</option>
          <option value="baja" ${fPrio === 'baja' ? 'selected' : ''}>Prioridad baja</option>
        </select>
      </div>
      ${
        fCourse || fPrio || fSearch
          ? `<button class="btn btn-xs btn-ghost" id="btn-clear-tsk-filters" type="button">Limpiar filtros</button>`
          : ''
      }
    </div>

    ${
      state.taskViewMode === 'kanban'
        ? `
      <div class="kanban-grid">
        ${renderKanbanColumn('Por hacer', 'todo', todo)}
        ${renderKanbanColumn('En progreso', 'in_progress', prog)}
        ${renderKanbanColumn('Entregadas', 'done', done)}
      </div>
    `
        : `
      <section class="surface stack-sm">
        ${
          tasks.length
            ? tasks.map((t) => renderTaskCard(t)).join('')
            : `<div class="empty-state"><p class="muted">No hay tareas que coincidan con el filtro.</p></div>`
        }
      </section>
    `
    }
  `;

  container.querySelector('#btn-tasks-roulette')?.addEventListener('click', () => {
    openProcrastinationRoulette(app);
  });

  container.querySelector('#tsk-filter-search')?.addEventListener('input', (e) => {
    state.taskSearch = e.target.value;
    renderTasksView(container, app);
    const inp = container.querySelector('#tsk-filter-search');
    if (inp) {
      inp.focus();
      inp.setSelectionRange(inp.value.length, inp.value.length);
    }
  });
  container.querySelector('#tsk-filter-course')?.addEventListener('change', (e) => {
    state.taskFilterCourse = e.target.value;
    renderTasksView(container, app);
  });
  container.querySelector('#tsk-filter-prio')?.addEventListener('change', (e) => {
    state.taskFilterPriority = e.target.value;
    renderTasksView(container, app);
  });
  container.querySelector('#btn-clear-tsk-filters')?.addEventListener('click', () => {
    state.taskFilterCourse = '';
    state.taskFilterPriority = '';
    state.taskSearch = '';
    renderTasksView(container, app);
  });

  container.querySelectorAll('[data-tmode]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.taskViewMode = btn.dataset.tmode;
      renderTasksView(container, app);
    });
  });

  container.querySelector('#btn-new-task')?.addEventListener('click', () => openTaskModal(app, null));

  container.querySelectorAll('[data-edit-task]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const t = allTasks.find((x) => x.id === btn.dataset.editTask);
      if (t) openTaskModal(app, t);
    });
  });

  container.querySelectorAll('[data-move-task]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      try {
        const nextStatus = btn.dataset.nextStatus;
        await api.updateTask(btn.dataset.moveTask, { status: nextStatus });
        if (nextStatus === 'done') {
          burstConfetti({ x: e.clientX, y: e.clientY, count: 38 });
          showToast('¡Tarea entregada! +60 XP 🎉', 'success');
        }
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelectorAll('[data-del-task]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.deleteTask(btn.dataset.delTask);
        showToast('Tarea eliminada');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelectorAll('[data-chk-task]').forEach((chk) => {
    chk.addEventListener('change', async () => {
      const taskId = chk.dataset.chkTask;
      const itemIdx = Number(chk.dataset.chkIdx);
      const t = allTasks.find((x) => x.id === taskId);
      if (!t) return;
      const updated = t.checklist.map((item, idx) =>
        idx === itemIdx ? { ...item, done: chk.checked } : item
      );
      try {
        await api.updateTask(taskId, { checklist: updated });
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  // Native HTML5 Drag & Drop between Kanban columns
  let draggedTaskId = null;
  container.querySelectorAll('.task-card[draggable="true"]').forEach((card) => {
    card.addEventListener('dragstart', (e) => {
      draggedTaskId = card.dataset.taskId;
      card.classList.add('dragging');
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', draggedTaskId);
    });
    card.addEventListener('dragend', () => {
      card.classList.remove('dragging');
      container.querySelectorAll('.kanban-col').forEach((c) => c.classList.remove('drag-over'));
    });
  });

  container.querySelectorAll('.kanban-col[data-col-status]').forEach((col) => {
    col.addEventListener('dragover', (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      col.classList.add('drag-over');
    });
    col.addEventListener('dragleave', () => col.classList.remove('drag-over'));
    col.addEventListener('drop', async (e) => {
      e.preventDefault();
      col.classList.remove('drag-over');
      const tid = draggedTaskId || e.dataTransfer.getData('text/plain');
      const nextStatus = col.dataset.colStatus;
      const t = allTasks.find((x) => x.id === tid);
      if (!t || t.status === nextStatus) return;
      try {
        await api.updateTask(tid, { status: nextStatus });
        if (nextStatus === 'done') {
          playSfx('coin');
          burstConfetti({ x: e.clientX, y: e.clientY, count: 40 });
        } else {
          playSfx('tick');
        }
        showToast(`Tarea movida a ${nextStatus === 'done' ? 'Entregadas ✓ (+35 XP · +22 🪙)' : nextStatus === 'in_progress' ? 'En progreso' : 'Por hacer'}`, 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });
}

function renderKanbanColumn(title, statusKey, items) {
  return `
    <section class="kanban-col" data-col-status="${statusKey}">
      <div class="kanban-col-head">
        <h3>${title}</h3>
        <span class="tag">${items.length}</span>
      </div>
      ${
        items.length
          ? items.map((t) => renderTaskCard(t)).join('')
          : `<p class="text-xs muted" style="padding:18px 4px;text-align:center">Arrastra una tarjeta aquí</p>`
      }
    </section>
  `;
}

function renderTaskCard(t) {
  const prioTag =
    t.priority === 'alta'
      ? '<span class="tag tag-vermilion">Alta</span>'
      : t.priority === 'media'
        ? '<span class="tag tag-ochre">Media</span>'
        : '<span class="tag">Baja</span>';

  const nextAction =
    t.status === 'todo'
      ? `<button class="btn btn-xs" data-move-task="${esc(t.id)}" data-next-status="in_progress" type="button">Iniciar →</button>`
      : t.status === 'in_progress'
        ? `<button class="btn btn-xs btn-sage" data-move-task="${esc(t.id)}" data-next-status="done" type="button">Entregar ✓</button>`
        : `<button class="btn btn-xs" data-move-task="${esc(t.id)}" data-next-status="todo" type="button">Reabrir</button>`;

  return `
    <article class="task-card" draggable="true" data-task-id="${esc(t.id)}" style="border-left:3px solid ${esc(t.color)};cursor:grab">
      <div class="row-between">
        <span class="text-xs muted" style="font-weight:600">${esc(t.course_name || 'General')}</span>
        ${prioTag}
      </div>
      <strong style="font-size:0.93rem;line-height:1.3">${esc(t.title)}</strong>
      ${t.description ? `<p class="text-xs muted">${esc(t.description)}</p>` : ''}
      ${
        t.checklist && t.checklist.length
          ? `<div class="checklist">
               ${t.checklist
                 .map(
                   (item, idx) => `
                 <label>
                   <input type="checkbox" ${item.done ? 'checked' : ''} data-chk-task="${esc(t.id)}" data-chk-idx="${idx}">
                   <span>${esc(item.text)}</span>
                 </label>
               `
                 )
                 .join('')}
             </div>`
          : ''
      }
      <div class="row-between" style="padding-top:6px;border-top:1px solid var(--border)">
        <span class="mono text-xs muted">${t.due_date ? `${esc(formatDateShortEs(t.due_date))}${t.due_time ? ` ${esc(t.due_time)}` : ''}` : 'Sin fecha límite'}</span>
        <div class="row-gap">
          ${nextAction}
          <button class="btn btn-xs btn-ghost" data-edit-task="${esc(t.id)}" type="button" title="Editar tarea">✎</button>
          <button class="btn btn-xs btn-danger-ghost" data-del-task="${esc(t.id)}" type="button" title="Eliminar">✕</button>
        </div>
      </div>
    </article>
  `;
}

function openTaskModal(app, task = null) {
  const isEdit = Boolean(task);
  const t = task || {
    title: '',
    course_id: '',
    priority: 'media',
    due_date: '',
    due_time: '23:59',
    description: '',
    checklist: [],
  };
  const courses = state.courses || [];
  const stepsText = (t.checklist || []).map((c) => c.text).join('\n');

  const body = openModal(
    isEdit ? 'Editar tarea' : 'Nueva tarea o entrega',
    `
    <form id="task-modal-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="tsk-title">Título de la entrega / taller</label>
          <input class="input" id="tsk-title" required value="${esc(t.title)}" placeholder="ej. Taller de integrales impropias">
        </div>
        <div class="field">
          <label for="tsk-course">Materia</label>
          <select class="select" id="tsk-course">
            <option value="">General</option>
            ${courses.map((c) => `<option value="${esc(c.id)}" ${t.course_id === c.id ? 'selected' : ''}>${esc(c.name)}</option>`).join('')}
          </select>
        </div>
        <div class="field">
          <label for="tsk-prio">Prioridad</label>
          <select class="select" id="tsk-prio">
            <option value="alta" ${t.priority === 'alta' ? 'selected' : ''}>Alta</option>
            <option value="media" ${t.priority === 'media' ? 'selected' : ''}>Media</option>
            <option value="baja" ${t.priority === 'baja' ? 'selected' : ''}>Baja</option>
          </select>
        </div>
        <div class="field">
          <label for="tsk-date">Fecha límite</label>
          <input class="input mono" type="date" id="tsk-date" value="${esc(t.due_date || '')}">
        </div>
        <div class="field">
          <label for="tsk-time">Hora límite</label>
          <input class="input mono" type="time" id="tsk-time" value="${esc(t.due_time || '23:59')}">
        </div>
        <div class="field span-2">
          <label for="tsk-desc">Notas o requisitos</label>
          <textarea class="textarea" id="tsk-desc" rows="2" placeholder="Detalles, bibliografía, formato de entrega…">${esc(t.description || '')}</textarea>
        </div>
        <div class="field span-2">
          <label for="tsk-steps">Subtareas (una por línea, opcional)</label>
          <textarea class="textarea" id="tsk-steps" rows="3" placeholder="Leer capítulo 4&#10;Resolver puntos 1-10&#10;Exportar PDF">${esc(stepsText)}</textarea>
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-tsk">Cancelar</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Guardar cambios' : 'Guardar tarea'}</button>
        </div>
      </div>
    </form>
    `
  );

  body.querySelector('#btn-cancel-tsk').addEventListener('click', closeModal);
  body.querySelector('#task-modal-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const cid = body.querySelector('#tsk-course').value || null;
    const course = courses.find((c) => c.id === cid);
    const oldChecklistMap = new Map((t.checklist || []).map((x) => [x.text, x.done]));
    const checklist = body
      .querySelector('#tsk-steps')
      .value.split('\n')
      .map((s) => s.trim())
      .filter(Boolean)
      .map((text, idx) => ({ id: String(idx + 1), text, done: Boolean(oldChecklistMap.get(text)) }));

    const payload = {
      course_id: cid,
      course_name: course ? course.name : 'General',
      title: body.querySelector('#tsk-title').value.trim(),
      description: body.querySelector('#tsk-desc').value.trim(),
      priority: body.querySelector('#tsk-prio').value,
      due_date: body.querySelector('#tsk-date').value || null,
      due_time: body.querySelector('#tsk-time').value || null,
      checklist,
      color: course ? course.color : undefined,
    };

    try {
      if (isEdit) {
        await api.updateTask(t.id, payload);
        showToast('Tarea actualizada', 'success');
      } else {
        await api.createTask(payload);
        showToast('Tarea agregada al tablero', 'success');
      }
      closeModal();
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
