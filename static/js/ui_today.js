import { api } from './api.js';
import { playSfx } from './audio.js';
import { burstConfetti, celebrateRewardResult, computeStudentRank } from './fx.js';
import { PET_META, getPetSpeech, renderPetSvg } from './lofi_pet.js';
import {
  CATEGORY_LABELS,
  esc,
  formatCountdown,
  formatDateShortEs,
  formatMinutesToDuration,
  initials,
  showToast,
  state,
  timeToMinutes,
} from './state.js';
import { openWrappedModal } from './ui_rewards.js';
import { openProcrastinationRoulette } from './ui_roulette.js';

export function renderTodayView(container, app) {
  const d = state.dashboard;
  const an = state.analytics;
  const social = state.social;
  if (!d) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div><p>Cargando resumen…</p></div>`;
    return;
  }

  const greeting = getGreetingEs(d.local_time);
  const heroHtml = renderNowHero(d);
  const gpaVal = d.semester_gpa != null ? d.semester_gpa.toFixed(2) : '—';
  const studyStr = formatMinutesToDuration(d.weekly_study_minutes);
  const gam = state.gamification;
  const gp = gam?.profile;
  const rank = computeStudentRank(gam, d, an);
  const streakDays = rank.streak;
  const goalMins = an?.weekly_goal_minutes ?? 300;
  const goalPct = Math.min(100, Math.round(((d.weekly_study_minutes || 0) / Math.max(1, goalMins)) * 100));
  const nextFreeGap = computeNextTodayGap(d.today_classes || [], d.local_time);
  const freeFriends = social?.free_right_now || [];
  const firstName =
    social?.profile?.name && social.profile.name !== 'Estudiante Ateneo'
      ? social.profile.name.split(' ')[0]
      : '';
  const petId = gp?.equipped_pet || 'gato';
  const petAcc = gp?.equipped_accessory || 'none';
  const petName = PET_META[petId]?.name || 'Mochi el Gatito';
  const petSpeech = getPetSpeech(gp?.streak_active_today ? 'happy' : 'idle', streakDays, firstName);
  const dailyQuests = (gam?.quests || []).filter((q) => q.period === 'daily');
  const checkinReady = gam?.checkin && !gam.checkin.claimed_today;

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">${esc(d.local_weekday_name)} · ${esc(formatDateShortEs(d.local_date))} · ${esc(d.semester.name)}</span>
        <h1>${greeting}${firstName ? `, <span class="gradient-text">${esc(firstName)}</span>` : ''}</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-vermilion" id="today-roulette-btn" type="button">🎯 ¿Por dónde empiezo?</button>
        <button class="btn btn-sage" id="today-quick-sprint" type="button">⚡ Sprint 25m</button>
        <button class="btn" id="today-arcade-btn" type="button">🕹️ Arcade</button>
        <button class="btn" id="today-wrapped-btn" type="button">✨ Wrapped</button>
        <button class="btn btn-primary" id="today-upload-btn" type="button">📸 Subir horario</button>
      </div>
    </div>

    ${
      gp && !gp.streak_active_today
        ? `
      <div class="streak-risk-banner">
        <div class="row-gap" style="gap:10px;min-width:0;flex:1">
          <span style="font-size:1.4rem">${gp.streak_at_risk ? '🔥' : '✨'}</span>
          <div style="min-width:0">
            <strong>${gp.streak_at_risk ? `¡Tu racha de ${streakDays} días está en juego hoy!` : 'Enciende tu racha de hoy en 2 minutos'}</strong>
            <div class="text-xs muted">${gp.streak_freezes > 0 ? `Tienes ${gp.streak_freezes} Escudo(s) ❄️ de respaldo, pero puedes salvarla gratis ahora.` : 'Completa la Palabra del Campus, repasa tarjetas o arranca un Pomodoro.'}</div>
          </div>
        </div>
        <div class="row-gap" style="flex-wrap:wrap">
          ${checkinReady ? `<button class="btn btn-sm btn-primary" id="today-quick-checkin" type="button">🎁 Cofre Día ${gam.checkin.cycle_day}</button>` : ''}
          <button class="btn btn-sm btn-vermilion" id="today-save-streak" type="button">Salva tu racha en 2 min →</button>
        </div>
      </div>
    `
        : checkinReady
          ? `
      <div class="streak-risk-banner is-cozy">
        <div class="row-gap" style="gap:10px">
          <span style="font-size:1.35rem">🎁</span>
          <div>
            <strong>Tu Cofre Diario (Día ${gam.checkin.cycle_day}/7) te espera</strong>
            <div class="text-xs muted">Ábrelo ahora para sumar granos de café y XP gratis.</div>
          </div>
        </div>
        <button class="btn btn-sm btn-primary" id="today-quick-checkin" type="button">Abrir Cofre ahora ✨</button>
      </div>
    `
          : ''
    }

    <!-- Lofi Pet Companion + Persistent XP, Coins, Streak & Next Free Gap -->
    <section class="student-xp-card">
      <div class="row-gap" style="gap:14px;align-items:center">
        <button type="button" id="today-pet-btn" class="pet-mini-trigger" title="Ir a personalizar a ${esc(petName)}">
          ${renderPetSvg(petId, petAcc, gp?.streak_active_today ? 'happy' : 'idle', 74)}
        </button>
        <div style="flex:1;min-width:0">
          <div class="row-between" style="flex-wrap:wrap;gap:6px">
            <div class="row-gap" style="gap:7px;flex-wrap:wrap">
              <span class="xp-level-badge" style="width:36px;height:36px;font-size:0.82rem" title="${rank.xp} XP">Nv.${rank.level}</span>
              <strong style="font-size:0.98rem">${esc(rank.title)}</strong>
              <span class="tag tag-ochre"><span class="streak-flame">🔥</span> ${streakDays}d</span>
              <span class="tag tag-accent mono">🪙 ${rank.coins}</span>
              ${gp?.streak_freezes ? `<span class="tag">❄️ ${gp.streak_freezes}</span>` : ''}
            </div>
            <span class="mono text-xs muted">Faltan ${rank.needed} XP</span>
          </div>
          <div class="text-xs muted" style="margin-top:4px;font-style:italic">“${esc(petSpeech)}”</div>
          <div class="xp-bar-track">
            <div class="xp-bar-fill" style="width:${rank.progressPct}%"></div>
          </div>
        </div>
      </div>

      <div class="row-between" style="flex-wrap:wrap;gap:12px;padding-left:14px;border-left:1px solid var(--border)">
        <div style="min-width:0">
          <div class="text-xs muted" style="font-weight:700;text-transform:uppercase;letter-spacing:0.05em">
            ${nextFreeGap ? 'Tu próximo hueco libre hoy' : 'Ritmo de hoy'}
          </div>
          <div class="mono" style="font-weight:700;font-size:0.96rem;margin-top:2px;color:var(--sage)">
            ${
              nextFreeGap
                ? `${nextFreeGap.start} – ${nextFreeGap.end} (${formatMinutesToDuration(nextFreeGap.mins)})`
                : 'Tarde libre para descansar o adelantar'
            }
          </div>
        </div>
        <div class="row-gap">
          ${
            freeFriends.length
              ? `<div class="avatar-stack" title="${freeFriends.map((f) => esc(f.name)).join(', ')} libre(s) ahora">
                   ${freeFriends
                     .slice(0, 4)
                     .map(
                       (f) => `<div class="avatar-circle avatar-sm" style="background:${esc(f.avatar_color)}">${esc(initials(f.name))}</div>`
                     )
                     .join('')}
                 </div>`
              : ''
          }
          <button class="btn btn-xs btn-primary" id="today-pulse-match" type="button">Cuadrar plan →</button>
        </div>
      </div>
    </section>

    ${
      dailyQuests.length
        ? `
      <section class="today-quests-strip">
        ${dailyQuests
          .map((q) => {
            const pct = Math.min(100, Math.round((q.progress / Math.max(1, q.target)) * 100));
            return `
              <div class="today-quest-chip ${q.completed && !q.claimed ? 'is-ready' : ''}">
                <div class="row-between" style="gap:6px">
                  <span class="text-xs" style="font-weight:700">${q.icon} ${esc(q.title)}</span>
                  ${
                    q.claimed
                      ? '<span class="text-xs" style="color:var(--sage);font-weight:700">✓ Lista</span>'
                      : q.completed
                        ? `<button class="btn btn-xs btn-primary" data-today-claim="${esc(q.id)}" type="button">+${q.reward_coins}🪙</button>`
                        : `<span class="mono text-xs muted">${q.progress}/${q.target}</span>`
                  }
                </div>
                <div class="progress-track" style="margin-top:6px"><div class="progress-fill" style="width:${pct}%;background:${q.completed ? 'var(--gradient-sage)' : 'var(--gradient-brand)'}"></div></div>
              </div>
            `;
          })
          .join('')}
      </section>
    `
        : ''
    }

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
        <span class="metric-value mono" ${d.semester_gpa != null ? `data-count-to="${d.semester_gpa}" data-count-decimals="2"` : ''}>${gpaVal}</span>
        <span class="metric-sub">${d.total_credits} créditos · escala ${d.semester.grade_scale_max.toFixed(1)}</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Carga semanal</span>
        <span class="metric-value mono" data-count-to="${d.weekly_class_hours}" data-count-decimals="1" data-count-suffix=" h">${d.weekly_class_hours} h</span>
        <span class="metric-sub">horas de clase · ${d.pending_tasks_count} entregas activas</span>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Enfoque (7 días) · ${goalPct}% meta</span>
        <span class="metric-value mono">${studyStr}</span>
        <div class="progress-track" style="margin-top:2px"><div class="progress-fill" style="width:${goalPct}%;background:var(--gradient-sage)"></div></div>
      </div>
      <div class="metric-tile">
        <span class="metric-label">Racha de estudio</span>
        <span class="metric-value mono"><span class="streak-flame">🔥</span> <span data-count-to="${streakDays}" data-count-decimals="0">${streakDays}</span> d</span>
        <span class="metric-sub">${d.due_flashcards_count} tarjetas hoy · récord ${Math.max(gp?.longest_streak ?? 0, an?.longest_streak_days ?? 0)}d</span>
      </div>
    </section>

    ${an ? renderHealthAndHeatmapBand(an, social) : ''}

    <div class="today-grid">
      <!-- Left: Today's chronological agenda + Smart Exam Study Planner -->
      <div class="stack-md">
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

        ${
          an && an.study_plan && an.study_plan.length
            ? `
          <section class="surface stack-md">
            <div class="section-head">
              <div>
                <span class="tag tag-accent">Planificador inteligente sin cruces</span>
                <h3 style="margin-top:5px">Bloques de estudio sugeridos para tus parciales</h3>
                <p class="text-xs muted">Calculados automáticamente en tus huecos reales entre clases.</p>
              </div>
            </div>
            <div class="stack-sm">
              ${an.study_plan
                .map(
                  (sp, idx) => `
                <div class="timeline-item" style="padding:11px 13px;align-items:center">
                  <div class="timeline-bar" style="background:${esc(sp.color)}"></div>
                  <div class="timeline-main">
                    <div style="font-weight:600;font-size:0.9rem">${esc(sp.course_name)} · <span class="mono text-xs">${esc(sp.day_name)} ${esc(sp.start_time)}–${esc(sp.end_time)}</span></div>
                    <div class="text-xs muted">${esc(sp.reason)} (${sp.duration_minutes} min)</div>
                  </div>
                  <button class="btn btn-xs btn-primary" data-book-plan="${idx}" type="button">+ Agendar</button>
                </div>
              `
                )
                .join('')}
            </div>
          </section>
        `
            : ''
        }
      </div>

      <!-- Right: Friends Free Now + Upcoming exams + Urgent tasks -->
      <div class="stack-md">
        ${
          social
            ? `
          <section class="surface stack-md">
            <div class="section-head">
              <div>
                <h3>Amigos ahora en campus</h3>
                <p class="text-xs muted">${social.free_right_now.length} libre(s) ahora · ${(social.study_rooms || []).length} sala(s) activa(s)</p>
              </div>
              <button class="btn btn-sm btn-ghost" data-go="amigos" type="button">Abrir círculo →</button>
            </div>
            <div class="stack-sm">
              ${
                social.friends.length
                  ? social.friends
                      .slice(0, 3)
                      .map((f) => {
                        const isFree = social.free_right_now.some((x) => x.id === f.id);
                        return `
                      <div class="row-between" style="padding:9px 11px;border:1px solid var(--border);border-radius:10px;background:var(--bg-elevated)">
                        <div class="row-gap" style="min-width:0;flex:1">
                          <div class="avatar-circle avatar-sm" style="background:${esc(f.avatar_color)}">${esc(initials(f.name))}</div>
                          <div style="min-width:0">
                            <div style="font-weight:600;font-size:0.87rem">${esc(f.name)}</div>
                            <div class="text-xs muted" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(f.status_message || f.major)}</div>
                          </div>
                        </div>
                        <span class="tag ${isFree ? 'tag-sage' : ''}">${isFree ? 'Libre ahora' : 'En clase'}</span>
                      </div>
                    `;
                      })
                      .join('')
                  : `<p class="text-sm muted">Agrega a tus amigos para ver sus huecos libres.</p>`
              }
            </div>
            <div class="row-gap">
              <button class="btn btn-xs btn-sage" id="today-go-match" type="button">Buscar hueco libre juntos</button>
              <button class="btn btn-xs" id="today-go-rooms" type="button">Entrar a sala Pomodoro</button>
            </div>
          </section>
        `
            : ''
        }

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

  container.querySelector('#today-roulette-btn')?.addEventListener('click', () => {
    openProcrastinationRoulette(app);
  });
  container.querySelector('#today-arcade-btn')?.addEventListener('click', () => {
    state.arcadeActiveGame = null;
    app.navigate('arcade');
  });
  container.querySelector('#today-wrapped-btn')?.addEventListener('click', () => {
    openWrappedModal(app);
  });
  container.querySelector('#today-pet-btn')?.addEventListener('click', () => {
    state.rewardsTab = 'tienda';
    app.navigate('recompensas');
  });
  container.querySelector('#today-save-streak')?.addEventListener('click', () => {
    state.arcadeActiveGame = 'campus_wordle';
    app.navigate('arcade');
  });
  container.querySelector('#today-quick-checkin')?.addEventListener('click', async () => {
    try {
      const res = await api.claimDailyCheckin();
      state.gamification = res.overview;
      burstConfetti({ count: 50 });
      celebrateRewardResult(res);
      showToast(`${res.message} (+${res.delta_coins} 🪙 · +${res.delta_xp} XP)`, 'success');
      app.renderCurrent();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });
  container.querySelectorAll('[data-today-claim]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        const res = await api.claimQuest(btn.dataset.todayClaim);
        state.gamification = res.overview;
        burstConfetti({ count: 40 });
        celebrateRewardResult(res);
        showToast(`¡Misión reclamada! +${res.delta_xp} XP · +${res.delta_coins} 🪙`, 'success');
        app.renderCurrent();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelector('#today-quick-sprint')?.addEventListener('click', () => {
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
    setTimeout(() => document.getElementById('pomo-toggle-btn')?.click(), 90);
  });
  container.querySelector('#today-pulse-match')?.addEventListener('click', () => {
    state.socialTab = 'circulo';
    app.navigate('amigos');
  });
  container.querySelector('#today-upload-btn')?.addEventListener('click', () => {
    app.navigate('horario');
    setTimeout(() => document.getElementById('btn-open-importer')?.click(), 60);
  });
  container.querySelector('#today-friends-btn')?.addEventListener('click', () => {
    state.socialTab = 'circulo';
    app.navigate('amigos');
  });
  container.querySelector('#today-go-match')?.addEventListener('click', () => {
    state.socialTab = 'circulo';
    app.navigate('amigos');
  });
  container.querySelector('#today-go-rooms')?.addEventListener('click', () => {
    state.socialTab = 'salas';
    app.navigate('amigos');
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
    btn.addEventListener('click', async (e) => {
      try {
        await api.updateTask(btn.dataset.completeTask, { status: 'done' });
        playSfx('coin');
        burstConfetti({ x: e.clientX, y: e.clientY, count: 38 });
        showToast('¡Entrega completada! +35 XP · +22 🪙 · +1 Ficha x2 🎉', 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  container.querySelectorAll('[data-book-plan]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const sp = an.study_plan[Number(btn.dataset.bookPlan)];
      if (!sp) return;
      try {
        await api.createEvent({
          course_id: sp.course_id,
          course_name: sp.course_name,
          title: `Estudio: ${sp.course_name}`,
          category: 'tutoria',
          event_date: sp.event_date,
          start_time: sp.start_time,
          end_time: sp.end_time,
          description: sp.reason,
          priority: 'media',
          color: sp.color,
          source: 'planner',
        });
        showToast(`Bloque de estudio agendado: ${sp.day_name} ${sp.start_time}–${sp.end_time}`, 'success');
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

function renderHealthAndHeatmapBand(an) {
  const r = 34;
  const circ = 2 * Math.PI * r;
  const offset = circ * (1 - Math.max(0, Math.min(100, an.health_score)) / 100);
  const ringColor =
    an.health_score >= 80
      ? 'var(--sage)'
      : an.health_score >= 60
        ? 'var(--accent)'
        : an.health_score >= 45
          ? 'var(--ochre)'
          : 'var(--vermilion)';

  return `
    <section class="analytics-band">
      <!-- Health Score + Actionable Alerts -->
      <div class="surface stack-sm">
        <div class="row-gap" style="align-items:center">
          <div class="health-ring-wrap">
            <svg width="84" height="84" viewBox="0 0 84 84">
              <circle cx="42" cy="42" r="${r}" fill="none" stroke="var(--surface-subtle)" stroke-width="7"/>
              <circle cx="42" cy="42" r="${r}" fill="none" stroke="${ringColor}" stroke-width="7" stroke-linecap="round" stroke-dasharray="${circ}" stroke-dashoffset="${offset}" data-ring-circ="${circ}" data-ring-target="${offset}"/>
            </svg>
            <span class="health-ring-score mono" data-count-to="${an.health_score}" data-count-decimals="0">${an.health_score}</span>
          </div>
          <div>
            <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Salud Académica</span>
            <h3 style="margin-top:2px">${esc(an.health_label)}</h3>
            <p class="text-xs muted">Combina promedio, margen de fallas, entregas y constancia.</p>
          </div>
        </div>
        ${
          an.alerts.length
            ? `<div class="stack-sm" style="margin-top:6px">
                 ${an.alerts
                   .slice(0, 2)
                   .map(
                     (al) => `
                   <div class="row-between" style="padding:8px 10px;border-radius:8px;background:${al.severity === 'danger' ? 'var(--vermilion-soft)' : al.severity === 'warn' ? 'var(--ochre-soft)' : 'var(--accent-soft)'}">
                     <div style="min-width:0;flex:1">
                       <strong class="text-xs">${esc(al.title)}</strong>
                       <div class="text-xs muted">${esc(al.detail)}</div>
                     </div>
                     <button class="btn btn-xs" data-go="${esc(al.action_route)}" type="button">${esc(al.action_label)}</button>
                   </div>
                 `
                   )
                   .join('')}
               </div>`
            : `<p class="text-xs muted" style="margin-top:4px">Sin alertas críticas — ¡excelente ritmo académico!</p>`
        }
      </div>

      <!-- 12-Week Study Consistency Heatmap -->
      <div class="surface stack-sm">
        <div class="row-between">
          <div>
            <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Constancia de estudio (12 semanas)</span>
            <div class="text-xs muted">${formatMinutesToDuration(an.total_study_minutes_84d)} acumulados · racha actual <strong class="mono">${an.current_streak_days}d</strong></div>
          </div>
          <div class="row-gap text-xs muted">
            <span>Menos</span>
            <span class="hm-cell hm-0"></span>
            <span class="hm-cell hm-1"></span>
            <span class="hm-cell hm-2"></span>
            <span class="hm-cell hm-3"></span>
            <span class="hm-cell hm-4"></span>
            <span>Más</span>
          </div>
        </div>
        <div class="heatmap-grid" aria-label="Mapa de calor de estudio de los últimos 84 días">
          ${an.heatmap
            .map(
              (day) => `<span class="hm-cell hm-${day.level}" title="${esc(day.date)}: ${day.minutes} min estudiados"></span>`
            )
            .join('')}
        </div>
      </div>
    </section>
  `;
}

function renderNowHero(d) {
  if (d.current_class) {
    const c = d.current_class;
    const sMin = timeToMinutes(c.start_time);
    const eMin = timeToMinutes(c.end_time);
    const nowMin = timeToMinutes(d.local_time);
    const pct = eMin > sMin ? Math.max(0, Math.min(100, Math.round(((nowMin - sMin) / (eMin - sMin)) * 100))) : 0;
    const remMin = Math.max(0, eMin - nowMin);
    return `
      <section class="now-hero is-live">
        <div style="flex:1;min-width:240px">
          <div class="row-gap" style="gap:8px">
            <span class="live-beacon"></span>
            <span class="now-status">En clase ahora · ${esc(c.start_time)} – ${esc(c.end_time)} · quedan ${remMin} min</span>
          </div>
          <h2 class="now-title">${esc(c.title)}</h2>
          <p class="text-sm muted" style="margin-top:4px">${esc(c.room || 'Salón sin asignar')}${c.professor ? ` · ${esc(c.professor)}` : ''}</p>
          <div class="progress-track" style="margin-top:10px;max-width:340px">
            <div class="progress-fill" style="width:${pct}%;background:var(--gradient-coral)"></div>
          </div>
        </div>
        <div class="row-gap">
          <button class="btn btn-sm btn-vermilion" id="hero-pomodoro-btn" type="button">⚡ Modo enfoque</button>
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

function computeNextTodayGap(todayClasses, localTimeStr) {
  const nowM = Math.max(7 * 60, timeToMinutes(localTimeStr || '08:00'));
  const dayEnd = 21 * 60;
  if (nowM >= dayEnd - 30) return null;
  const busy = todayClasses
    .map((b) => [timeToMinutes(b.start_time), timeToMinutes(b.end_time)])
    .filter(([s, e]) => e > nowM && e > s)
    .sort((a, b) => a[0] - b[0]);
  let cursor = nowM;
  for (const [s, e] of busy) {
    if (s - cursor >= 45) {
      return { start: fmtMin(cursor), end: fmtMin(s), mins: s - cursor };
    }
    cursor = Math.max(cursor, e);
  }
  if (dayEnd - cursor >= 45) {
    return { start: fmtMin(cursor), end: fmtMin(Math.min(dayEnd, cursor + 180)), mins: Math.min(dayEnd, cursor + 180) - cursor };
  }
  return null;
}

function fmtMin(m) {
  const clamped = Math.max(0, Math.min(23 * 60 + 59, Math.round(m)));
  return `${String(Math.floor(clamped / 60)).padStart(2, '0')}:${String(clamped % 60).padStart(2, '0')}`;
}

function getGreetingEs(localTime) {
  const h = Number(String(localTime || '12:00').split(':')[0]);
  if (h < 12) return 'Buenos días';
  if (h < 19) return 'Buenas tardes';
  return 'Buenas noches';
}
