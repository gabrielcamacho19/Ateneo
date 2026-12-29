import { api } from './api.js';
import {
  closeModal,
  esc,
  formatDateShortEs,
  openModal,
  showToast,
  state,
} from './state.js';

export function renderTasksView(container, app) {
  const tasks = state.tasks || [];
  const todo = tasks.filter((t) => t.status === 'todo');
  const prog = tasks.filter((t) => t.status === 'in_progress');
  const done = tasks.filter((t) => t.status === 'done');

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Entregas, talleres y proyectos · ${todo.length + prog.length} pendientes</span>
        <h1>Tablero académico de tareas</h1>
      </div>
      <div class="page-actions">
        <div class="tabs-bar">
          <button class="tab-btn ${state.taskViewMode === 'kanban' ? 'active' : ''}" data-tmode="kanban" type="button">Tablero</button>
          <button class="tab-btn ${state.taskViewMode === 'list' ? 'active' : ''}" data-tmode="list" type="button">Lista</button>
        </div>
        <button class="btn btn-primary" id="btn-new-task" type="button">+ Nueva tarea</button>
      </div>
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
            : `<div class="empty-state"><p class="muted">No hay tareas creadas aún.</p></div>`
        }
      </section>
    `
    }
  `;

  container.querySelectorAll('[data-tmode]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.taskViewMode = btn.dataset.tmode;
      renderTasksView(container, app);
    });
  });

  container.querySelector('#btn-new-task')?.addEventListener('click', () => openTaskModal(app));

  container.querySelectorAll('[data-move-task]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.updateTask(btn.dataset.moveTask, { status: btn.dataset.nextStatus });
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
      const t = tasks.find((x) => x.id === taskId);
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
}

function renderKanbanColumn(title, statusKey, items) {
  return `
    <section class="kanban-col">
      <div class="kanban-col-head">
        <h3>${title}</h3>
        <span class="tag">${items.length}</span>
      </div>
      ${
        items.length
          ? items.map((t) => renderTaskCard(t)).join('')
          : `<p class="text-xs muted" style="padding:12px 4px">Sin elementos en esta columna.</p>`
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
    <article class="task-card" style="border-left:3px solid ${esc(t.color)}">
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
          <button class="btn btn-xs btn-danger-ghost" data-del-task="${esc(t.id)}" type="button" title="Eliminar">✕</button>
        </div>
      </div>
    </article>
  `;
}

function openTaskModal(app) {
  const courses = state.courses || [];
  const body = openModal(
    'Nueva tarea o entrega',
    `
    <form id="task-modal-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="tsk-title">Título de la entrega / taller</label>
          <input class="input" id="tsk-title" required placeholder="ej. Taller de integrales impropias">
        </div>
        <div class="field">
          <label for="tsk-course">Materia</label>
          <select class="select" id="tsk-course">
            <option value="">General</option>
            ${courses.map((c) => `<option value="${esc(c.id)}">${esc(c.name)}</option>`).join('')}
          </select>
        </div>
        <div class="field">
          <label for="tsk-prio">Prioridad</label>
          <select class="select" id="tsk-prio">
            <option value="alta">Alta</option>
            <option value="media" selected>Media</option>
            <option value="baja">Baja</option>
          </select>
        </div>
        <div class="field">
          <label for="tsk-date">Fecha límite</label>
          <input class="input mono" type="date" id="tsk-date">
        </div>
        <div class="field">
          <label for="tsk-time">Hora límite</label>
          <input class="input mono" type="time" id="tsk-time" value="23:59">
        </div>
        <div class="field span-2">
          <label for="tsk-desc">Notas o requisitos</label>
          <textarea class="textarea" id="tsk-desc" rows="2" placeholder="Detalles, bibliografía, formato de entrega…"></textarea>
        </div>
        <div class="field span-2">
          <label for="tsk-steps">Subtareas (una por línea, opcional)</label>
          <textarea class="textarea" id="tsk-steps" rows="3" placeholder="Leer capítulo 4&#10;Resolver puntos 1-10&#10;Exportar PDF"></textarea>
        </div>
      </div>
      <div class="row-between">
        <span></span>
        <div class="row-gap">
          <button class="btn" type="button" id="btn-cancel-tsk">Cancelar</button>
          <button class="btn btn-primary" type="submit">Guardar tarea</button>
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
    const checklist = body
      .querySelector('#tsk-steps')
      .value.split('\n')
      .map((s) => s.trim())
      .filter(Boolean)
      .map((text, idx) => ({ id: String(idx + 1), text, done: false }));

    try {
      await api.createTask({
        course_id: cid,
        course_name: course ? course.name : 'General',
        title: body.querySelector('#tsk-title').value.trim(),
        description: body.querySelector('#tsk-desc').value.trim(),
        priority: body.querySelector('#tsk-prio').value,
        due_date: body.querySelector('#tsk-date').value || null,
        due_time: body.querySelector('#tsk-time').value || null,
        checklist,
        color: course ? course.color : undefined,
      });
      closeModal();
      showToast('Tarea agregada al tablero', 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}
