import { api } from './api.js';
import {
  CATEGORY_LABELS,
  esc,
  formatCountdown,
  formatDateShortEs,
  formatMinutesToDuration,
  showToast,
  state,
} from './state.js';

export function renderTodayView(container, app) {
  const d = state.dashboard;
  if (!d) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div><p>Cargando resumen…</p></div>`;
    return;
  }

  const greeting = getGreetingEs(d.local_time);
  const heroHtml = renderNowHero(d);
  const gpaVal = d.semester_gpa != null ? d.semester_gpa.toFixed(2) : '—';
  const studyStr = formatMinutesToDuration(d.weekly_study_minutes);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">${esc(d.local_weekday_name)} · ${esc(formatDateShortEs(d.local_date))} · ${esc(d.semester.name)}</span>
        <h1>${greeting}</h1>
      </div>
      <div class="page-actions">
        <button class="btn" id="today-upload-btn" type="button">Subir horario</button>
        <button class="btn btn-primary" id="today-sync-btn" type="button">Sincronizar calendario</button>
      </div>
    </div>

    <!-- Instant Natural Language & Voice Command Strip -->
    <form class="quick-voice-strip" id="quick-voice-form">
      <button class="btn btn-vermilion btn-sm" id="quick-mic-go" type="button" title="Abrir estudio de voz">
        <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/></svg>
        Voz
      </button>
      <input
        type="text"
        id="quick-voice-input"
        placeholder="Dicta o escribe un evento: ej. «El martes tengo parcial de Cálculo Diferencial de 9-11 en el salón 302»"
        autocomplete="off"
      >
      <button class="btn btn-primary btn-sm" type="submit">Interpretar</button>
    </form>

    ${heroHtml}

    <section class="metrics-row" aria-label="Indicadores del semestre">
      <div class="metric-tile">
        <span class="metric-label">Promedio ponderado</span>
        <span class="metric-value mono">${gpaVal}</span>
        <span class="metric-sub">${d.total_credits} créditos inscritos · escala ${d.semester.grade_scale_max.toFixed(1)}</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Carga académica</span>
        <span class="metric-value mono">${d.weekly_class_hours} h</span>
        <span class="metric-sub">horas de clase a la semana</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Tareas pendientes</span>
        <span class="metric-value mono">${d.pending_tasks_count}</span>
        <span class="metric-sub">${d.due_flashcards_count} tarjetas por repasar hoy</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Estudio enfocado (7 días)</span>
        <span class="metric-value mono">${studyStr}</span>
        <span class="metric-sub">${d.study_minutes_by_course[0] ? `Top: ${esc(d.study_minutes_by_course[0].course_name)}` : 'Registra tu primer Pomodoro'}</span>
      </div>
    </section>

    <div class="today-grid">
      <!-- Left: Today's chronological agenda -->
      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <h2>Agenda de hoy</h2>
            <p class="text-sm muted">${esc(d.local_weekday_name)} · hora local <span class="mono">${esc(d.local_time)}</span></p>
          </div>
          <button class="btn btn-sm btn-ghost" data-go="horario" type="button">Ver semana completa →</button>
        </div>

        <div class="timeline-list">
          ${renderTodayTimeline(d)}
        </div>
      </section>

      <!-- Right: Upcoming exams & urgent tasks -->
      <div class="stack-md">
        <section class="surface stack-md">
          <div class="section-head">
            <div>
              <h3>Próximos parciales y eventos</h3>
              <p class="text-xs muted">Siguientes 14 días</p>
            </div>
            <button class="btn btn-sm btn-ghost" data-go="voz" type="button">+ Nuevo</button>
          </div>
          <div class="stack-sm">
            ${
              d.upcoming_events.length
                ? d.upcoming_events
                    .map(
                      (ev) => `
                  <div class="timeline-item" style="padding:11px 13px">
                    <div class="timeline-bar" style="background:${esc(ev.color)}"></div>
                    <div class="timeline-main">
                      <div class="row-between">
                        <span class="timeline-title">${esc(ev.title)}</span>
                        <span class="tag ${ev.category === 'parcial' || ev.category === 'quiz' ? 'tag-vermilion' : 'tag-accent'}">${esc(CATEGORY_LABELS[ev.category] || ev.category)}</span>
                      </div>
                      <div class="timeline-meta" style="margin-top:4px">
                        <span class="mono">${esc(formatDateShortEs(ev.event_date))} · ${esc(ev.start_time)}–${esc(ev.end_time)}</span>
                        ${ev.location ? `<span>${esc(ev.location)}</span>` : ''}
                        ${ev.weight_percent ? `<span>${ev.weight_percent}% nota</span>` : ''}
                      </div>
                    </div>
                  </div>
                `
                    )
                    .join('')
                : `<div class="empty-state"><p class="text-sm">Sin parciales ni entregas próximas en 14 días.</p><button class="btn btn-sm btn-vermilion" data-go="voz" type="button">Dictar un evento por voz</button></div>`
            }
          </div>
        </section>

        <section class="surface stack-md">
          <div class="section-head">
            <div>
              <h3>Entregas prioritarias</h3>
              <p class="text-xs muted">Tareas activas por urgencia</p>
            </div>
            <button class="btn btn-sm btn-ghost" data-go="tareas" type="button">Abrir tablero →</button>
          </div>
          <div class="stack-sm">
            ${
              d.urgent_tasks.length
                ? d.urgent_tasks
                    .map(
                      (t) => `
                  <div class="row-between" style="padding:9px 11px;border:1px solid var(--border);border-radius:10px;background:var(--bg-elevated)">
                    <div style="min-width:0;flex:1">
                      <div style="font-weight:600;font-size:0.88rem">${esc(t.title)}</div>
                      <div class="text-xs muted">${esc(t.course_name || 'General')}${t.due_date ? ` · Vence ${esc(formatDateShortEs(t.due_date))}` : ''}</div>
                    </div>
                    <button class="btn btn-xs" data-complete-task="${esc(t.id)}" type="button" title="Marcar entregada">✓</button>
                  </div>
                `
                    )
                    .join('')
                : `<p class="text-sm muted">¡Al día! No tienes entregas pendientes.</p>`
            }
          </div>
        </section>
      </div>
    </div>
  `;

  container.querySelector('#today-upload-btn')?.addEventListener('click', () => {
    app.navigate('horario');
    setTimeout(() => document.getElementById('btn-open-importer')?.click(), 60);
  });
  container.querySelector('#today-sync-btn')?.addEventListener('click', () => app.navigate('sync'));
  container.querySelector('#quick-mic-go')?.addEventListener('click', () => app.navigate('voz'));

  container.querySelector('#quick-voice-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const input = container.querySelector('#quick-voice-input');
    const text = input.value.trim();
    if (!text) return;
    try {
      const parsed = await api.parseVoice({ transcript: text });
      state.lastVoiceDraft = parsed;
      app.navigate('voz');
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  container.querySelectorAll('[data-go]').forEach((btn) => {
    btn.addEventListener('click', () => app.navigate(btn.dataset.go));
  });

  container.querySelectorAll('[data-complete-task]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.updateTask(btn.dataset.completeTask, { status: 'done' });
        showToast('Tarea marcada como entregada', 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelector('#hero-pomodoro-btn')?.addEventListener('click', () => {
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
  });
}

function renderNowHero(d) {
  if (d.current_class) {
    const c = d.current_class;
    return `
      <section class="now-hero is-live">
        <div>
          <span class="now-status">Clase en curso ahora · ${esc(c.start_time)} – ${esc(c.end_time)}</span>
          <h2 class="now-title">${esc(c.title)}</h2>
          <p class="text-sm muted" style="margin-top:4px">${esc(c.room || 'Salón sin asignar')}${c.professor ? ` · ${esc(c.professor)}` : ''}</p>
        </div>
        <div class="row-gap">
          <button class="btn btn-sm" id="hero-pomodoro-btn" type="button">Iniciar enfoque</button>
          <a class="btn btn-sm btn-primary" href="/api/calendar/schedule.ics" download>Descargar .ics</a>
        </div>
      </section>
    `;
  }
  if (d.next_class) {
    const nx = d.next_class;
    return `
      <section class="now-hero">
        <div>
          <span class="now-status">Próxima clase · ${esc(nx.day_label)} · ${esc(formatCountdown(nx.starts_in_minutes))}</span>
          <h2 class="now-title">${esc(nx.block.title)}</h2>
          <p class="text-sm muted" style="margin-top:4px">
            <span class="mono">${esc(nx.block.start_time)} – ${esc(nx.block.end_time)}</span>
            ${nx.block.room ? ` · ${esc(nx.block.room)}` : ''}
            ${nx.block.professor ? ` · ${esc(nx.block.professor)}` : ''}
          </p>
        </div>
        <div class="row-gap">
          <button class="btn btn-sm" id="hero-pomodoro-btn" type="button">Preparar sesión Pomodoro</button>
          <a class="btn btn-sm" href="/api/calendar/schedule.ics" download>Exportar horario .ics</a>
        </div>
      </section>
    `;
  }
  return `
    <section class="now-hero">
      <div>
        <span class="now-status">Empieza tu semestre</span>
        <h2 class="now-title">Sube tu horario para activar recordatorios automáticos</h2>
        <p class="text-sm muted" style="margin-top:4px">Acepta capturas de pantalla, PDFs del portal universitario, Excel, CSV o archivos .ics.</p>
      </div>
      <button class="btn btn-primary" data-go="horario" type="button">Subir horario ahora</button>
    </section>
  `;
}

function renderTodayTimeline(d) {
  const items = [];
  for (const b of d.today_classes) {
    items.push({
      sort: b.start_time,
      color: b.color,
      time: `${b.start_time} – ${b.end_time}`,
      title: b.title,
      badge: b.block_type,
      meta: [b.room, b.professor, b.course_code].filter(Boolean),
    });
  }
  for (const ev of d.today_events) {
    items.push({
      sort: ev.start_time,
      color: ev.color,
      time: `${ev.start_time} – ${ev.end_time}`,
      title: ev.title,
      badge: CATEGORY_LABELS[ev.category] || ev.category,
      meta: [ev.location, ev.course_name].filter(Boolean),
    });
  }
  items.sort((a, b) => a.sort.localeCompare(b.sort));

  if (!items.length) {
    return `
      <div class="empty-state">
        <p style="font-weight:600">Día libre de clases regulares</p>
        <p class="text-sm muted">Aprovecha para avanzar en tus entregas o repasar tarjetas de estudio.</p>
      </div>
    `;
  }

  return items
    .map(
      (it) => `
      <div class="timeline-item">
        <div class="timeline-bar" style="background:${esc(it.color)}"></div>
        <div class="timeline-time">${esc(it.time)}</div>
        <div class="timeline-main">
          <div class="row-between">
            <span class="timeline-title">${esc(it.title)}</span>
            <span class="tag">${esc(it.badge)}</span>
          </div>
          <div class="timeline-meta">${it.meta.map((m) => `<span>${esc(m)}</span>`).join('')}</div>
        </div>
      </div>
    `
    )
    .join('');
}

function getGreetingEs(localTime) {
  const h = Number(String(localTime || '12:00').split(':')[0]);
  if (h < 12) return 'Buenos días';
  if (h < 19) return 'Buenas tardes';
  return 'Buenas noches';
}
