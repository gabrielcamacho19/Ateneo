import { api } from './api.js';
import { VoiceRecorderController } from './audio.js';
import {
  CATEGORY_LABELS,
  esc,
  formatDateShortEs,
  openModal,
  showToast,
  state,
} from './state.js';

let activeRecorder = null;
let uploadedAudioUrl = null;

const SAMPLE_VOICE_PROMPTS = [
  'El martes tengo un parcial de Cálculo Diferencial de 9-11 en el salón 302, vale 25%',
  'Mañana entrega de laboratorio de Estructuras de Datos a las 2 de la tarde en el lab 404',
  'Todos los lunes y miércoles tutoría de Álgebra Lineal de 4 a 5:30 de la tarde',
  'El próximo viernes quiz de Física Mecánica a las 10 y media de la mañana, recuérdame 45 minutos antes',
];

export function renderVoiceView(container, app) {
  const draft = state.lastVoiceDraft;
  const savedLinks = state.lastSavedEventLinks;
  const events = state.events || [];
  const captures = state.voiceCaptures || [];

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Agenda por Voz · Procesamiento en español · Escritorio, iOS y Android</span>
        <h1>Dicta o sube un audio y agéndalo al instante</h1>
      </div>
      <div class="page-actions">
        <label class="btn" style="cursor:pointer">
          Subir nota de voz (.mp3 / .ogg / .m4a / .wav)
          <input type="file" id="voice-audio-file-input" class="hidden" accept="audio/*,.ogg,.opus,.m4a,.mp3,.wav,.webm">
        </label>
      </div>
    </div>

    <div class="voice-studio-grid">
      <!-- Left: Live Voice Capture + Audio Upload + Quick Examples -->
      <section class="surface stack-md">
        <div class="voice-recorder-box">
          <button class="mic-trigger" id="voice-mic-btn" type="button" aria-label="Iniciar o detener grabación de voz">
            <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/></svg>
          </button>
          <div style="text-align:center">
            <strong id="voice-status-title">Pulsa el micrófono y habla con naturalidad</strong>
            <p class="text-xs muted" id="voice-status-sub" style="margin-top:3px">
              Ejemplo: «El martes tengo un parcial de Cálculo Diferencial de 9 a 11»
            </p>
          </div>
          <canvas class="waveform-canvas" id="voice-waveform" width="520" height="62"></canvas>
          ${uploadedAudioUrl ? `<audio controls src="${esc(uploadedAudioUrl)}" style="width:100%"></audio>` : ''}
        </div>

        <form id="voice-transcript-form" class="stack-sm">
          <div class="field">
            <label for="voice-transcript-input">Transcripción de voz o instrucción directa</label>
            <textarea
              id="voice-transcript-input"
              class="textarea"
              rows="3"
              placeholder="Ej. El martes tengo un parcial de Cálculo Diferencial de 9-11 en el edificio 67 salón 302..."
            >${esc(draft?.transcript || '')}</textarea>
          </div>
          <div class="row-between">
            <select class="select" id="voice-lang-select" style="width:auto;padding:6px 10px;font-size:0.82rem">
              <option value="es-CO" selected>Español (Colombia)</option>
              <option value="es-MX">Español (México)</option>
              <option value="es-ES">Español (España)</option>
            </select>
            <button class="btn btn-primary" id="btn-interpret-voice" type="submit">Interpretar evento</button>
          </div>
        </form>

        <div class="stack-sm">
          <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Prueba al instante con una frase realista</span>
          <div class="sample-prompts">
            ${SAMPLE_VOICE_PROMPTS.map(
              (p, i) => `<button class="sample-btn" data-sample-idx="${i}" type="button">“${esc(p)}”</button>`
            ).join('')}
          </div>
        </div>
      </section>

      <!-- Right: Parsed Event Confirmation + Multi-platform Calendar Sync -->
      <section class="surface stack-md" id="voice-result-panel">
        ${draft ? renderParsedDraftPanel(draft) : renderIdleResultPanel(savedLinks)}
      </section>
    </div>

    <!-- Upcoming Events & Voice History -->
    <div class="today-grid" style="margin-top:24px">
      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <h2>Eventos y parciales agendados</h2>
            <p class="text-sm muted">Cada evento se exporta a macOS, Windows, iOS y Android con alertas automáticas.</p>
          </div>
        </div>
        <div class="stack-sm">
          ${
            events.length
              ? events
                  .map(
                    (ev) => `
                <div class="timeline-item">
                  <div class="timeline-bar" style="background:${esc(ev.color)}"></div>
                  <div class="timeline-main">
                    <div class="row-between">
                      <span class="timeline-title">${esc(ev.title)}</span>
                      <div class="row-gap">
                        <span class="tag ${ev.category === 'parcial' ? 'tag-vermilion' : 'tag-accent'}">${esc(CATEGORY_LABELS[ev.category] || ev.category)}</span>
                        ${ev.source === 'voice' ? `<span class="tag tag-sage">Por voz</span>` : ''}
                      </div>
                    </div>
                    <div class="timeline-meta" style="margin-top:4px">
                      <span class="mono">${esc(formatDateShortEs(ev.event_date))} · ${esc(ev.start_time)}–${esc(ev.end_time)}</span>
                      ${ev.location ? `<span>${esc(ev.location)}</span>` : ''}
                      ${ev.weight_percent ? `<span>${ev.weight_percent}% nota</span>` : ''}
                    </div>
                    <div class="row-gap" style="margin-top:9px">
                      <a class="btn btn-xs" href="/api/calendar/event/${esc(ev.id)}.ics" download>Descargar .ics</a>
                      <button class="btn btn-xs" data-sync-event="${esc(ev.id)}" type="button">Sincronizar iOS / Android / PC</button>
                      <button class="btn btn-xs btn-danger-ghost" data-del-event="${esc(ev.id)}" type="button">Eliminar</button>
                    </div>
                  </div>
                </div>
              `
                  )
                  .join('')
              : `<div class="empty-state"><p class="text-sm muted">Aún no has agendado eventos o parciales.</p></div>`
          }
        </div>
      </section>

      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <h3>Historial de notas de voz</h3>
            <p class="text-xs muted">Transcripciones y audios recientes</p>
          </div>
        </div>
        <div class="stack-sm">
          ${
            captures.length
              ? captures
                  .map(
                    (c) => `
                <div style="padding:11px 13px;border:1px solid var(--border);border-radius:10px;background:var(--bg-elevated)">
                  <p class="text-sm" style="font-style:italic">“${esc(c.transcript)}”</p>
                  <div class="row-between text-xs muted" style="margin-top:6px">
                    <span>${esc(c.parsed_summary)}</span>
                    <span class="mono">${Math.round((c.confidence || 0.9) * 100)}%</span>
                  </div>
                  ${c.audio_url ? `<audio controls src="${esc(c.audio_url)}" style="width:100%;height:32px;margin-top:8px"></audio>` : ''}
                </div>
              `
                  )
                  .join('')
              : `<p class="text-sm muted">Tus dictados de voz aparecerán aquí con acceso rápido.</p>`
          }
        </div>
      </section>
    </div>
  `;

  // Initialize waveform canvas
  const canvas = container.querySelector('#voice-waveform');
  activeRecorder = new VoiceRecorderController({
    canvas,
    lang: container.querySelector('#voice-lang-select').value,
    onTranscript: (text) => {
      const ta = container.querySelector('#voice-transcript-input');
      if (ta) ta.value = text;
    },
    onStatus: (msg, mode) => {
      const t = container.querySelector('#voice-status-title');
      const s = container.querySelector('#voice-status-sub');
      const btn = container.querySelector('#voice-mic-btn');
      if (mode === 'recording') {
        if (t) t.textContent = 'Grabando… pulsa de nuevo para detener e interpretar';
        btn?.classList.add('recording');
      } else {
        if (t) t.textContent = 'Pulsa el micrófono y habla con naturalidad';
        btn?.classList.remove('recording');
      }
      if (s) s.textContent = msg;
    },
    onComplete: async ({ blob, transcript }) => {
      const ta = container.querySelector('#voice-transcript-input');
      const finalText = (transcript || ta?.value || '').trim();
      if (blob && blob.size > 0) {
        try {
          const uploaded = await api.uploadVoiceAudio(blob, 'nota-voz.webm', finalText || null);
          uploadedAudioUrl = uploaded.audio_url;
          if (uploaded.parsed) {
            state.lastVoiceDraft = uploaded.parsed;
            renderVoiceView(container, app);
            return;
          }
        } catch (err) {
          showToast(err.message, 'error');
        }
      }
      if (finalText) {
        await runVoiceParse(finalText, container, app);
      }
    },
  });
  activeRecorder.drawIdleWave();

  container.querySelector('#voice-lang-select').addEventListener('change', (e) => {
    if (activeRecorder) activeRecorder.lang = e.target.value;
  });

  container.querySelector('#voice-mic-btn').addEventListener('click', () => {
    if (activeRecorder.recording) {
      activeRecorder.stop();
    } else {
      activeRecorder.start();
    }
  });

  container.querySelector('#voice-audio-file-input').addEventListener('change', async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    const currentText = container.querySelector('#voice-transcript-input').value.trim();
    try {
      const res = await api.uploadVoiceAudio(file, file.name, currentText || null);
      uploadedAudioUrl = res.audio_url;
      showToast(res.stt_note, 'success');
      if (res.parsed) {
        state.lastVoiceDraft = res.parsed;
      }
      renderVoiceView(container, app);
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  container.querySelector('#voice-transcript-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const text = container.querySelector('#voice-transcript-input').value.trim();
    if (!text) return;
    await runVoiceParse(text, container, app);
  });

  container.querySelectorAll('[data-sample-idx]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const text = SAMPLE_VOICE_PROMPTS[Number(btn.dataset.sampleIdx)];
      container.querySelector('#voice-transcript-input').value = text;
      await runVoiceParse(text, container, app);
    });
  });

  container.querySelectorAll('[data-del-event]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        await api.deleteEvent(btn.dataset.delEvent);
        showToast('Evento eliminado');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelectorAll('[data-sync-event]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        const links = await api.getEventLinks(btn.dataset.syncEvent);
        const ev = events.find((x) => x.id === btn.dataset.syncEvent);
        openEventSyncModal(ev?.title || 'Evento académico', links);
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  wireDraftConfirmationHandlers(container, app);
}

async function runVoiceParse(transcript, container, app) {
  try {
    const parsed = await api.parseVoice({ transcript, audio_url: uploadedAudioUrl });
    state.lastVoiceDraft = parsed;
    state.lastSavedEventLinks = null;
    renderVoiceView(container, app);
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderIdleResultPanel(savedLinks) {
  if (savedLinks) {
    return `
      <div class="alert-banner alert-success">
        <strong>Evento guardado en Ateneo.</strong> Ahora añádelo con un toque a tu calendario en Mac, Windows, iOS o Android:
      </div>
      ${renderCalendarSyncButtons(savedLinks.links, savedLinks.title)}
    `;
  }
  return `
    <div class="empty-state" style="padding:46px 18px">
      <h3>Interpretación inteligente lista</h3>
      <p class="text-sm muted" style="max-width:380px">
        Detectamos día relativo o fecha exacta, franja horaria (con horario universitario inteligente), materia inscrita, salón, porcentaje de nota, repetición y cruces con tu horario.
      </p>
      <div class="chips-row" style="justify-content:center">
        <span class="sem-chip"><span class="sem-chip-label">iOS</span><span class="sem-chip-val">Apple Calendar</span></span>
        <span class="sem-chip"><span class="sem-chip-label">Android</span><span class="sem-chip-val">Google Calendar</span></span>
        <span class="sem-chip"><span class="sem-chip-label">PC / Mac</span><span class="sem-chip-val">Archivo .ics + Outlook</span></span>
      </div>
    </div>
  `;
}

function renderParsedDraftPanel(d) {
  const courses = state.courses || [];
  return `
    <div class="row-between">
      <div>
        <span class="tag tag-sage">Interpretación · Confianza ${Math.round(d.confidence * 100)}%</span>
        <h2 style="margin-top:6px">Confirmar evento detectado</h2>
      </div>
      <button class="btn btn-xs btn-ghost" id="btn-clear-draft" type="button">Limpiar</button>
    </div>

    <div class="chips-row">
      ${d.chips
        .map(
          (ch) => `
        <span class="sem-chip">
          <span class="sem-chip-label">${esc(ch.label)}</span>
          <span class="sem-chip-val">${esc(ch.value)}</span>
        </span>
      `
        )
        .join('')}
    </div>

    ${
      d.conflicts.length
        ? `<div class="alert-banner alert-danger">
             <strong>Atención — cruce de horario detectado:</strong>
             ${d.conflicts.map((c) => `<div>• ${esc(c.title)}: ${esc(c.detail)}</div>`).join('')}
           </div>`
        : ''
    }

    ${d.warnings.map((w) => `<div class="alert-banner alert-warn">${esc(w)}</div>`).join('')}

    <form id="confirm-voice-event-form" class="stack-md">
      <div class="form-grid">
        <div class="field span-2">
          <label for="ev-title">Título del evento</label>
          <input class="input" id="ev-title" required value="${esc(d.title)}">
        </div>
        <div class="field">
          <label for="ev-date">Fecha</label>
          <input class="input mono" type="date" id="ev-date" required value="${esc(d.event_date)}">
        </div>
        <div class="field">
          <label for="ev-category">Categoría</label>
          <select class="select" id="ev-category">
            ${Object.entries(CATEGORY_LABELS)
              .map(([k, v]) => `<option value="${k}" ${d.category === k ? 'selected' : ''}>${v}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="ev-start">Inicio</label>
          <input class="input mono" type="time" id="ev-start" required value="${esc(d.start_time)}">
        </div>
        <div class="field">
          <label for="ev-end">Fin</label>
          <input class="input mono" type="time" id="ev-end" required value="${esc(d.end_time)}">
        </div>
        <div class="field">
          <label for="ev-course">Materia vinculada</label>
          <select class="select" id="ev-course">
            <option value="">${d.course_name ? `Detección: ${esc(d.course_name)}` : 'Sin materia específica'}</option>
            ${courses
              .map((c) => `<option value="${esc(c.id)}" ${d.course_id === c.id ? 'selected' : ''}>${esc(c.name)}</option>`)
              .join('')}
          </select>
        </div>
        <div class="field">
          <label for="ev-location">Salón / Lugar</label>
          <input class="input" id="ev-location" value="${esc(d.location)}" placeholder="ej. Edificio 67 · Salón 302">
        </div>
      </div>

      <div class="row-between">
        <span class="text-xs muted">Recordatorios: ${d.reminder_minutes.map((m) => (m >= 1440 ? `${m / 1440}d` : m >= 60 ? `${m / 60}h` : `${m}m`)).join(', ')} antes</span>
        <button class="btn btn-vermilion" id="btn-save-voice-event" type="submit">Guardar y sincronizar calendario</button>
      </div>
    </form>

    <div style="border-top:1px solid var(--border);padding-top:14px">
      <p class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Acceso directo a tu calendario nativo</p>
      ${renderCalendarSyncButtons(d.calendar_links, d.title)}
    </div>
  `;
}

function renderCalendarSyncButtons(links, title) {
  if (!links) return '';
  return `
    <div class="sync-platforms-grid">
      <a class="btn btn-sm btn-primary" href="${esc(links.ics_download_url)}" download>
        Descargar .ics (Mac / Windows / iOS)
      </a>
      <a class="btn btn-sm" href="${esc(links.google_calendar_url)}" target="_blank" rel="noopener">
        Abrir en Google Calendar (Android)
      </a>
      <a class="btn btn-sm" href="${esc(links.outlook_calendar_url)}" target="_blank" rel="noopener">
        Abrir en Outlook Calendar
      </a>
      <a class="btn btn-sm" href="${esc(links.webcal_url)}">
        Suscribir en Apple Calendar (webcal)
      </a>
    </div>
    ${
      links.qr_svg
        ? `<div class="row-gap" style="margin-top:14px;align-items:center">
             <div class="qr-frame">${links.qr_svg}</div>
             <div class="stack-sm" style="flex:1;min-width:170px">
               <strong class="text-sm">Escanea con tu celular (iOS / Android)</strong>
               <p class="text-xs muted">Apunta la cámara de tu iPhone o Android para abrir <em>${esc(title)}</em> directamente en el calendario nativo del teléfono.</p>
             </div>
           </div>`
        : ''
    }
  `;
}

function wireDraftConfirmationHandlers(container, app) {
  const d = state.lastVoiceDraft;
  if (!d) return;

  container.querySelector('#btn-clear-draft')?.addEventListener('click', () => {
    state.lastVoiceDraft = null;
    renderVoiceView(container, app);
  });

  container.querySelector('#confirm-voice-event-form')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const courseSel = container.querySelector('#ev-course');
    const courseId = courseSel.value || null;
    const matchedCourse = (state.courses || []).find((c) => c.id === courseId);
    const payload = {
      title: container.querySelector('#ev-title').value.trim(),
      course_id: courseId,
      course_name: matchedCourse ? matchedCourse.name : d.course_name,
      category: container.querySelector('#ev-category').value,
      event_date: container.querySelector('#ev-date').value,
      start_time: container.querySelector('#ev-start').value,
      end_time: container.querySelector('#ev-end').value,
      location: container.querySelector('#ev-location').value.trim(),
      priority: d.priority,
      recurrence_rule: d.recurrence_rule,
      reminder_minutes: d.reminder_minutes,
      weight_percent: d.weight_percent,
      source: 'voice',
      original_transcript: d.transcript,
      audio_url: uploadedAudioUrl,
      color: matchedCourse ? matchedCourse.color : d.color,
    };
    try {
      const res = await api.createEvent(payload);
      state.lastVoiceDraft = null;
      state.lastSavedEventLinks = { title: res.event.title, links: res.calendar_links };
      uploadedAudioUrl = null;
      showToast(`Evento agendado: ${res.event.title}`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
}

function openEventSyncModal(title, links) {
  openModal(
    `Sincronizar: ${title}`,
    `
    <div class="stack-md">
      <p class="text-sm muted">Añade este evento con sus recordatorios automáticos directamente al calendario de tu computador, iPhone o Android.</p>
      ${renderCalendarSyncButtons(links, title)}
    </div>
    `
  );
}
