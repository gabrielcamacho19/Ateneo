// Recompensas, Rachas, Misiones, Cofre Diario, Tienda Lofi, Vitrina de Logros y Ateneo Wrapped (PNG)
import { api } from './api.js';
import { playSfx } from './audio.js';
import { burstConfetti, celebrateRewardResult } from './fx.js';
import { PET_META, SCENE_META, avatarFrameClass, getPetSpeech, renderPetSvg } from './lofi_pet.js';
import { esc, formatMinutesToDuration, initials, openModal, showToast, state } from './state.js';

const SHOP_CATS = [
  { key: 'all', label: 'Todo' },
  { key: 'pet', label: '🐱 Mascotas' },
  { key: 'accessory', label: '🎧 Accesorios' },
  { key: 'frame', label: '⭕ Marcos' },
  { key: 'title', label: '🎓 Títulos' },
  { key: 'scene', label: '🌇 Escenas Lofi' },
  { key: 'consumable', label: '❄️ Escudos y Boosts' },
];

const RARITY_LABELS = {
  comun: 'Común',
  raro: 'Raro',
  epico: 'Épico',
  legendario: 'Legendario',
};

let achRarityFilter = 'all';

export function renderRewardsView(container, app) {
  const gam = state.gamification;
  if (!gam) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div><p>Abriendo tu rincón de recompensas…</p></div>`;
    return;
  }

  const gp = gam.profile;
  const tab = state.rewardsTab || 'resumen';
  const claimableQuests = (gam.quests || []).filter((q) => q.completed && !q.claimed).length;
  const unlockedCount = (gam.achievements || []).filter((a) => a.unlocked).length;

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Rachas · Misiones · Mascota Lofi · Tienda · Logros</span>
        <h1>Tus recompensas y colección Lofi</h1>
      </div>
      <div class="page-actions">
        <button class="btn btn-vermilion" id="rew-open-wrapped" type="button">✨ Mi Ateneo Wrapped</button>
        <div class="tabs-bar">
          <button class="tab-btn ${tab === 'resumen' ? 'active' : ''}" data-rtab="resumen" type="button">
            Misiones y Racha ${claimableQuests > 0 ? `(${claimableQuests})` : ''}
          </button>
          <button class="tab-btn ${tab === 'tienda' ? 'active' : ''}" data-rtab="tienda" type="button">
            Tienda (${gp.coins} 🪙)
          </button>
          <button class="tab-btn ${tab === 'logros' ? 'active' : ''}" data-rtab="logros" type="button">
            Logros (${unlockedCount}/${(gam.achievements || []).length})
          </button>
        </div>
      </div>
    </div>

    <div id="rewards-tab-body"></div>
  `;

  container.querySelector('#rew-open-wrapped')?.addEventListener('click', () => openWrappedModal(app));
  container.querySelectorAll('[data-rtab]').forEach((b) => {
    b.addEventListener('click', () => {
      state.rewardsTab = b.dataset.rtab;
      playSfx('tick');
      renderRewardsView(container, app);
    });
  });

  const body = container.querySelector('#rewards-tab-body');
  if (tab === 'resumen') renderOverviewTab(body, gam, app);
  else if (tab === 'tienda') renderShopTab(body, gam, app);
  else renderAchievementsTab(body, gam);
}

function renderOverviewTab(body, gam, app) {
  const gp = gam.profile;
  const checkin = gam.checkin;
  const dailyQuests = (gam.quests || []).filter((q) => q.period === 'daily');
  const weeklyQuests = (gam.quests || []).filter((q) => q.period === 'weekly');
  const petInfo = PET_META[gp.equipped_pet] || PET_META.gato;
  const firstName = state.social?.profile?.name?.split(' ')[0] || '';
  const speech = getPetSpeech(gp.streak_active_today ? 'happy' : 'idle', gp.streak_days, firstName);

  body.innerHTML = `
    <div class="stack-lg">
      <!-- Companion + Level + Streak Shield Hero -->
      <section class="rewards-hero-card">
        <div class="row-gap" style="gap:18px;align-items:center;flex:1;min-width:260px">
          <div class="pet-showcase-pedestal">
            ${renderPetSvg(gp.equipped_pet, gp.equipped_accessory, gp.streak_active_today ? 'happy' : 'idle', 108)}
          </div>
          <div class="stack-sm" style="flex:1;min-width:0">
            <div class="row-gap" style="flex-wrap:wrap;gap:8px">
              <span class="xp-level-badge" style="width:42px;height:42px;font-size:0.9rem">Nv.${gp.level}</span>
              <div>
                <strong style="font-size:1.12rem">${esc(gp.equipped_title_label)}</strong>
                <div class="text-xs muted">${esc(petInfo.name)} te acompaña hoy</div>
              </div>
            </div>
            <div class="pet-speech-bubble">“${esc(speech)}”</div>
            <div>
              <div class="row-between text-xs muted mono" style="margin-bottom:4px">
                <span>${gp.xp} XP totales</span>
                <span>${gp.xp_in_level} / ${gp.xp_for_next_level} XP para Nv.${gp.level + 1}</span>
              </div>
              <div class="xp-bar-track"><div class="xp-bar-fill" style="width:${gp.progress_pct}%"></div></div>
            </div>
          </div>
        </div>

        <div class="rewards-kpi-grid">
          <div class="rew-kpi">
            <span class="text-xs muted">Granos de Café</span>
            <strong class="mono">🪙 ${gp.coins}</strong>
          </div>
          <div class="rew-kpi">
            <span class="text-xs muted">Racha actual</span>
            <strong class="mono">🔥 ${gp.streak_days}d</strong>
            <span class="text-xs subtle">Récord ${gp.longest_streak}d</span>
          </div>
          <div class="rew-kpi">
            <span class="text-xs muted">Escudos de Racha</span>
            <strong class="mono">❄️ ${gp.streak_freezes}/5</strong>
            <button class="btn btn-xs btn-ghost" id="btn-quick-buy-freeze" type="button" style="margin-top:3px">+ Comprar (80🪙)</button>
          </div>
          <div class="rew-kpi">
            <span class="text-xs muted">Boosts activos</span>
            <strong class="mono">⚡ ${gp.xp_boost_remaining} XP · 🎟️ ${gp.arcade_bonus_tokens}</strong>
          </div>
        </div>
      </section>

      <!-- Daily 7-Day Check-in Chest Track -->
      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <span class="tag tag-ochre">🎁 Cofre Diario · Ciclo de 7 días</span>
            <h2 style="margin-top:5px">Recompensa progresiva por entrar cada día</h2>
            <p class="text-xs muted">Al llegar al Día 7 abres el <strong>Cofre Dorado</strong> (+120 🪙, +120 XP y +1 Escudo de Racha ❄️).</p>
          </div>
          <button class="btn ${checkin.claimed_today ? '' : 'btn-primary'}" id="btn-claim-checkin" type="button" ${checkin.claimed_today ? 'disabled' : ''}>
            ${checkin.claimed_today ? '✓ Cofre de hoy abierto' : `🎁 Abrir Cofre Día ${checkin.cycle_day}`}
          </button>
        </div>

        <div class="checkin-track">
          ${(checkin.days || [])
            .map(
              (d) => `
            <div class="checkin-day ${d.claimed ? 'is-claimed' : ''} ${d.is_today_target ? 'is-target' : ''} ${d.is_golden ? 'is-golden' : ''}">
              <span class="text-xs" style="font-weight:700">${esc(d.label)}</span>
              <span style="font-size:1.55rem">${d.claimed ? '✅' : d.is_golden ? '👑' : '🎁'}</span>
              <strong class="mono text-xs">+${d.coins} 🪙</strong>
              <span class="text-xs subtle">+${d.xp} XP${d.bonus_freeze ? ' + ❄️' : ''}</span>
            </div>
          `
            )
            .join('')}
        </div>
      </section>

      <!-- Quests: Daily & Weekly -->
      <div class="today-grid">
        <section class="surface stack-md">
          <div class="section-head">
            <div>
              <h3>☀️ Misiones Diarias</h3>
              <p class="text-xs muted">Se renuevan cada mañana para mantener viva tu racha</p>
            </div>
          </div>
          <div class="stack-sm">
            ${dailyQuests.map((q) => renderQuestRow(q)).join('')}
          </div>
        </section>

        <section class="surface stack-md">
          <div class="section-head">
            <div>
              <h3>🗓️ Misiones Semanales</h3>
              <p class="text-xs muted">Premios grandes por constancia durante la semana</p>
            </div>
          </div>
          <div class="stack-sm">
            ${weeklyQuests.map((q) => renderQuestRow(q)).join('')}
          </div>
        </section>
      </div>

      <!-- Streak Milestones Track -->
      <section class="surface stack-md">
        <div class="section-head">
          <div>
            <h3>🔥 Hitos de Racha Universitaria</h3>
            <p class="text-xs muted">Alcanza cada meta para desbloquear medallas y cofres automáticos de monedas.</p>
          </div>
          ${
            gp.streak_frozen_dates?.length
              ? `<span class="tag tag-accent">❄️ ${gp.streak_frozen_dates.length} día(s) protegidos con Escudo</span>`
              : ''
          }
        </div>
        <div class="milestones-grid">
          ${(gam.streak_milestones || [])
            .map(
              (m) => `
            <div class="milestone-card ${m.reached ? 'is-reached' : ''}">
              <span style="font-size:1.6rem">${m.icon}</span>
              <strong class="text-sm">${m.days} días</strong>
              <span class="text-xs muted">${esc(m.title.split('·')[1] || m.title)}</span>
              <span class="tag ${m.reached ? 'tag-sage' : 'tag-ochre'} mono">${m.reached ? '✓ Logrado' : `+${m.reward_coins} 🪙`}</span>
            </div>
          `
            )
            .join('')}
        </div>
      </section>
    </div>
  `;

  body.querySelector('#btn-claim-checkin')?.addEventListener('click', async () => {
    try {
      const res = await api.claimDailyCheckin();
      state.gamification = res.overview;
      burstConfetti({ count: 55 });
      celebrateRewardResult(res);
      showToast(`${res.message} (+${res.delta_coins} 🪙 · +${res.delta_xp} XP)`, 'success');
      app.renderCurrent();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelector('#btn-quick-buy-freeze')?.addEventListener('click', async () => {
    try {
      const ov = await api.buyStreakFreeze();
      state.gamification = ov;
      playSfx('coin');
      showToast('❄️ ¡Escudo de Racha agregado! Tu racha está protegida.', 'success');
      app.renderCurrent();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  body.querySelectorAll('[data-claim-quest]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      try {
        const res = await api.claimQuest(btn.dataset.claimQuest);
        state.gamification = res.overview;
        burstConfetti({ count: 44 });
        celebrateRewardResult(res);
        showToast(`¡Recompensa reclamada! +${res.delta_xp} XP · +${res.delta_coins} 🪙`, 'success');
        app.renderCurrent();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });
}

function renderQuestRow(q) {
  const pct = Math.min(100, Math.round((q.progress / Math.max(1, q.target)) * 100));
  return `
    <div class="quest-row ${q.completed && !q.claimed ? 'is-ready' : ''} ${q.claimed ? 'is-claimed' : ''}">
      <div class="row-between" style="gap:10px">
        <div class="row-gap" style="gap:10px;min-width:0;flex:1">
          <span class="quest-ico">${q.icon}</span>
          <div style="min-width:0">
            <strong class="text-sm">${esc(q.title)}</strong>
            <div class="text-xs muted">${esc(q.description)}</div>
          </div>
        </div>
        <div class="row-gap" style="flex-shrink:0">
          ${
            q.claimed
              ? '<span class="tag tag-sage">✓ Reclamada</span>'
              : q.completed
                ? `<button class="btn btn-xs btn-primary" data-claim-quest="${esc(q.id)}" type="button">Reclamar +${q.reward_coins}🪙</button>`
                : `<span class="tag tag-ochre mono">+${q.reward_coins}🪙 · +${q.reward_xp}XP</span>`
          }
        </div>
      </div>
      <div class="row-between" style="margin-top:8px;gap:10px">
        <div class="progress-track" style="flex:1"><div class="progress-fill" style="width:${pct}%;background:${q.completed ? 'var(--gradient-sage)' : 'var(--gradient-brand)'}"></div></div>
        <span class="mono text-xs muted">${q.progress}/${q.target}</span>
      </div>
    </div>
  `;
}

function renderShopTab(body, gam, app) {
  const gp = gam.profile;
  const cat = state.shopCategory || 'all';
  const items = (gam.shop || []).filter((it) => cat === 'all' || it.category === cat);
  const prof = state.social?.profile;
  const sceneMeta = SCENE_META[gp.equipped_scene] || SCENE_META.sunset_window;

  body.innerHTML = `
    <div class="stack-md">
      <!-- Live Personalization Preview Strip -->
      <section class="surface row-between" style="flex-wrap:wrap;gap:16px">
        <div class="row-gap" style="gap:14px">
          <div class="avatar-circle avatar-lg ${avatarFrameClass(gp.equipped_frame)}" style="background:${esc(prof?.avatar_color || '#7C3AED')}">
            ${esc(initials(prof?.name || 'A'))}
          </div>
          ${renderPetSvg(gp.equipped_pet, gp.equipped_accessory, 'happy', 78)}
          <div>
            <span class="text-xs muted" style="font-weight:700;text-transform:uppercase">Tu estilo equipado ahora</span>
            <h3 style="margin-top:2px">${esc(gp.equipped_title_label)}</h3>
            <p class="text-xs muted">Escena Lofi: <strong>${esc(sceneMeta.name)}</strong> · Escudos: ❄️ ${gp.streak_freezes}</p>
          </div>
        </div>
        <div class="row-gap">
          <span class="tag tag-ochre mono" style="font-size:0.92rem;padding:6px 12px">🪙 ${gp.coins} disponibles</span>
        </div>
      </section>

      <!-- Category Pills -->
      <div class="row-gap" style="flex-wrap:wrap;gap:6px">
        ${SHOP_CATS.map(
          (c) => `<button class="btn btn-sm ${cat === c.key ? 'btn-primary' : ''}" data-shop-cat="${c.key}" type="button">${c.label}</button>`
        ).join('')}
      </div>

      <!-- Shop Grid -->
      <div class="shop-grid">
        ${items
          .map((it) => {
            const canAfford = gp.coins >= it.price_coins;
            const isPet = it.category === 'pet';
            const isScene = it.category === 'scene';
            const previewVisual = isPet
              ? renderPetSvg(it.id, gp.equipped_accessory, 'idle', 74)
              : isScene
                ? `<div class="scene-swatch" style="background:${SCENE_META[it.id]?.bg || 'var(--gradient-brand)'}">${it.icon}</div>`
                : `<div class="shop-item-ico">${it.icon}</div>`;

            let actionBtn = '';
            if (it.stackable) {
              actionBtn = `<button class="btn btn-sm ${canAfford ? 'btn-primary' : ''}" data-shop-buy="${esc(it.id)}" type="button" ${canAfford ? '' : 'disabled'}>Comprar · ${it.price_coins} 🪙</button>`;
            } else if (it.equipped) {
              actionBtn = `<span class="tag tag-sage">✓ Equipado</span>`;
            } else if (it.owned) {
              actionBtn = `<button class="btn btn-sm btn-sage" data-shop-equip-cat="${esc(it.category)}" data-shop-equip-id="${esc(it.id)}" type="button">Equipar</button>`;
            } else {
              actionBtn = `<button class="btn btn-sm ${canAfford ? 'btn-primary' : ''}" data-shop-buy="${esc(it.id)}" type="button" ${canAfford ? '' : 'disabled'}>Desbloquear · ${it.price_coins} 🪙</button>`;
            }

            return `
              <article class="shop-item-card ${it.equipped ? 'is-equipped' : ''}">
                <div class="row-between" style="align-items:flex-start">
                  ${previewVisual}
                  ${
                    it.stackable
                      ? `<span class="tag tag-accent mono">Tienes ${it.quantity}</span>`
                      : it.owned
                        ? '<span class="tag">En tu colección</span>'
                        : `<span class="tag tag-ochre mono">${it.price_coins} 🪙</span>`
                  }
                </div>
                <div>
                  <strong class="text-sm">${esc(it.name)}</strong>
                  <p class="text-xs muted" style="margin-top:3px">${esc(it.description)}</p>
                </div>
                <div style="margin-top:auto;padding-top:8px">${actionBtn}</div>
              </article>
            `;
          })
          .join('')}
      </div>
    </div>
  `;

  body.querySelectorAll('[data-shop-cat]').forEach((b) => {
    b.addEventListener('click', () => {
      state.shopCategory = b.dataset.shopCat;
      playSfx('tick');
      renderShopTab(body, gam, app);
    });
  });

  body.querySelectorAll('[data-shop-buy]').forEach((b) => {
    b.addEventListener('click', async () => {
      try {
        const ov = await api.buyShopItem(b.dataset.shopBuy);
        state.gamification = ov;
        playSfx('chest');
        burstConfetti({ count: 48 });
        showToast('¡Desbloqueado y listo en tu colección Lofi! ✨', 'success');
        app.renderCurrent();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });

  body.querySelectorAll('[data-shop-equip-id]').forEach((b) => {
    b.addEventListener('click', async () => {
      try {
        const ov = await api.equipItem(b.dataset.shopEquipCat, b.dataset.shopEquipId);
        state.gamification = ov;
        playSfx('check');
        showToast('¡Estilo equipado!', 'success');
        app.renderCurrent();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });
}

function renderAchievementsTab(body, gam) {
  const all = gam.achievements || [];
  const filtered = achRarityFilter === 'all' ? all : all.filter((a) => a.rarity === achRarityFilter);
  const unlockedTotal = all.filter((a) => a.unlocked).length;

  body.innerHTML = `
    <div class="stack-md">
      <div class="row-between" style="flex-wrap:wrap;gap:10px">
        <div class="row-gap" style="flex-wrap:wrap;gap:6px">
          ${['all', 'comun', 'raro', 'epico', 'legendario']
            .map(
              (r) =>
                `<button class="btn btn-sm ${achRarityFilter === r ? 'btn-primary' : ''}" data-ach-rarity="${r}" type="button">${r === 'all' ? `Todos (${all.length})` : RARITY_LABELS[r]}</button>`
            )
            .join('')}
        </div>
        <span class="tag tag-sage mono">${unlockedTotal} / ${all.length} insignias conseguidas</span>
      </div>

      <div class="achievements-grid">
        ${filtered
          .map((a) => {
            const pct = Math.min(100, Math.round((a.progress / Math.max(1, a.target)) * 100));
            return `
              <article class="ach-card rarity-${esc(a.rarity)} ${a.unlocked ? 'is-unlocked' : 'is-locked'}">
                <div class="row-between">
                  <span class="ach-ico">${a.icon}</span>
                  <span class="tag rarity-tag-${esc(a.rarity)}">${RARITY_LABELS[a.rarity] || a.rarity}</span>
                </div>
                <div>
                  <strong class="text-sm">${esc(a.title)}</strong>
                  <p class="text-xs muted" style="margin-top:3px">${esc(a.description)}</p>
                </div>
                <div style="margin-top:auto">
                  <div class="row-between text-xs muted mono" style="margin-bottom:4px">
                    <span>${a.unlocked ? '✓ Desbloqueado' : `${a.progress} / ${a.target}`}</span>
                    <span>+${a.reward_coins} 🪙</span>
                  </div>
                  <div class="progress-track">
                    <div class="progress-fill" style="width:${pct}%;background:${a.unlocked ? 'var(--gradient-gold)' : 'var(--gradient-brand)'}"></div>
                  </div>
                </div>
              </article>
            `;
          })
          .join('')}
      </div>
    </div>
  `;

  body.querySelectorAll('[data-ach-rarity]').forEach((b) => {
    b.addEventListener('click', () => {
      achRarityFilter = b.dataset.achRarity;
      playSfx('tick');
      renderAchievementsTab(body, gam);
    });
  });
}

// =============================================================================
// Ateneo Wrapped — Exportable Vertical Lofi Story Card (1080x1920 PNG)
// =============================================================================
export async function openWrappedModal() {
  const body = openModal(
    '✨ Tu Ateneo Wrapped Semanal',
    `<div class="loading-shell"><div class="spinner"></div><p>Armando tu tarjeta Lofi…</p></div>`,
    { wide: true }
  );

  try {
    const w = await api.getWeeklyWrapped();
    state.wrappedSummary = w;
    const pet = PET_META[w.equipped_pet] || PET_META.gato;

    body.innerHTML = `
      <div class="wrapped-modal-grid">
        <div class="wrapped-story-card" id="wrapped-preview-card">
          <div class="row-between">
            <span class="wrapped-pill">🌅 ATENEO WRAPPED</span>
            <span class="wrapped-pill mono">${esc(w.week_label)}</span>
          </div>

          <div style="text-align:center;margin:10px 0">
            <div style="display:flex;justify-content:center">
              ${renderPetSvg(w.equipped_pet, w.equipped_accessory, 'cheering', 112)}
            </div>
            <div class="wrapped-vibe-tag">${esc(w.vibe_badge)}</div>
            <h2 style="color:#FFFDF8;font-size:1.45rem;margin-top:6px">${esc(w.student_name)}</h2>
            <p style="color:rgba(255,248,238,0.86);font-size:0.84rem">${esc(w.rank_title)} · Nivel ${w.level}</p>
          </div>

          <div class="wrapped-stats-grid">
            <div class="wrapped-stat">
              <span>Enfoque semanal</span>
              <strong class="mono">${esc(formatMinutesToDuration(w.weekly_study_minutes))}</strong>
            </div>
            <div class="wrapped-stat">
              <span>Racha activa</span>
              <strong class="mono">🔥 ${w.streak_days} días</strong>
            </div>
            <div class="wrapped-stat">
              <span>Materia estrella</span>
              <strong>${esc(w.top_course_name)}</strong>
            </div>
            <div class="wrapped-stat">
              <span>Compañero Lofi</span>
              <strong>${pet.emoji} ${esc(pet.name)}</strong>
            </div>
          </div>

          <p class="wrapped-quote">“${esc(w.tagline)}”</p>
          <div class="wrapped-footer-brand">Ateneo · ${esc(w.semester_name)}</div>
        </div>

        <div class="stack-md" style="justify-content:center">
          <div>
            <span class="tag tag-ochre">Lista para historias y WhatsApp</span>
            <h3 style="margin-top:6px">Comparte tu semana universitaria</h3>
            <p class="text-sm muted" style="margin-top:4px">
              Descarga tu tarjeta en alta resolución (PNG vertical 1080×1920) o copia el resumen para enviarlo al grupo de tu parche.
            </p>
          </div>
          <div class="stack-sm">
            <button class="btn btn-primary" id="btn-download-wrapped-png" type="button">📥 Descargar tarjeta PNG (HD)</button>
            <button class="btn btn-sage" id="btn-copy-wrapped-wa" type="button">📋 Copiar texto para WhatsApp</button>
          </div>
        </div>
      </div>
    `;

    body.querySelector('#btn-download-wrapped-png')?.addEventListener('click', () => {
      downloadWrappedPng(w);
      playSfx('win');
      burstConfetti({ count: 50 });
      showToast('Tarjeta Ateneo Wrapped descargada en PNG HD ✨', 'success');
    });

    body.querySelector('#btn-copy-wrapped-wa')?.addEventListener('click', async () => {
      const txt = [
        `🌅 *Mi Ateneo Wrapped (${w.week_label})*`,
        `${w.vibe_badge} · Nivel ${w.level} (${w.rank_title})`,
        `⏱ Enfoque semanal: *${formatMinutesToDuration(w.weekly_study_minutes)}*`,
        `🔥 Racha actual: *${w.streak_days} día(s)* (récord ${w.longest_streak}d)`,
        `📚 Materia estrella: *${w.top_course_name}*`,
        `${pet.emoji} Compañero: ${pet.name}`,
        `_${w.tagline}_`,
      ].join('\n');
      await navigator.clipboard.writeText(txt).catch(() => {});
      playSfx('check');
      showToast('Resumen copiado listo para WhatsApp', 'success');
    });
  } catch (err) {
    body.innerHTML = `<div class="alert-banner alert-danger">${esc(err.message)}</div>`;
  }
}

function downloadWrappedPng(w) {
  const c = document.createElement('canvas');
  c.width = 1080;
  c.height = 1920;
  const ctx = c.getContext('2d');
  const pet = PET_META[w.equipped_pet] || PET_META.gato;

  // Sunset Lofi gradient background
  const grad = ctx.createLinearGradient(0, 0, 1080, 1920);
  grad.addColorStop(0, '#3B1D5E');
  grad.addColorStop(0.38, '#9333EA');
  grad.addColorStop(0.72, '#E15B44');
  grad.addColorStop(1, '#F59E0B');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 1080, 1920);

  // Decorative glowing orbs
  const orb = (x, y, r, color) => {
    const g = ctx.createRadialGradient(x, y, 10, x, y, r);
    g.addColorStop(0, color);
    g.addColorStop(1, 'rgba(255,255,255,0)');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  };
  orb(200, 320, 340, 'rgba(251, 191, 36, 0.25)');
  orb(900, 1520, 380, 'rgba(236, 72, 153, 0.25)');

  // Inner glass card
  ctx.fillStyle = 'rgba(28, 17, 36, 0.42)';
  roundRect(ctx, 76, 110, 928, 1700, 56);
  ctx.fill();
  ctx.strokeStyle = 'rgba(255, 250, 240, 0.26)';
  ctx.lineWidth = 3;
  ctx.stroke();

  // Header
  ctx.fillStyle = '#FFF7ED';
  ctx.font = '700 34px "Space Grotesk", sans-serif';
  ctx.fillText('🌅 ATENEO WRAPPED', 140, 210);
  ctx.textAlign = 'right';
  ctx.fillStyle = 'rgba(255,247,237,0.82)';
  ctx.font = '600 30px "JetBrains Mono", monospace';
  ctx.fillText(w.week_label, 940, 210);

  // Center mascot emoji medallion + student name
  ctx.textAlign = 'center';
  ctx.fillStyle = 'rgba(255,253,248,0.18)';
  ctx.beginPath();
  ctx.arc(540, 440, 125, 0, Math.PI * 2);
  ctx.fill();
  ctx.font = '136px sans-serif';
  ctx.fillText(pet.emoji, 540, 488);

  ctx.fillStyle = '#FDE68A';
  ctx.font = '700 36px "Plus Jakarta Sans", sans-serif';
  ctx.fillText(w.vibe_badge, 540, 635);

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '800 66px "Space Grotesk", sans-serif';
  ctx.fillText(w.student_name.slice(0, 22), 540, 725);

  ctx.fillStyle = 'rgba(255,247,237,0.88)';
  ctx.font = '600 34px "Plus Jakarta Sans", sans-serif';
  ctx.fillText(`${w.rank_title} · Nivel ${w.level}`, 540, 785);

  // 4 Stat boxes
  const boxes = [
    ['ENFOQUE SEMANAL', formatMinutesToDuration(w.weekly_study_minutes)],
    ['RACHA ACTIVA', `🔥 ${w.streak_days} días`],
    ['MATERIA ESTRELLA', w.top_course_name.slice(0, 18)],
    ['COMPAÑERO LOFI', `${pet.emoji} ${pet.name.split(' ')[0]}`],
  ];
  boxes.forEach(([lbl, val], idx) => {
    const col = idx % 2;
    const row = Math.floor(idx / 2);
    const bx = 136 + col * 424;
    const by = 870 + row * 265;
    ctx.fillStyle = 'rgba(255, 253, 248, 0.14)';
    roundRect(ctx, bx, by, 384, 225, 34);
    ctx.fill();
    ctx.textAlign = 'left';
    ctx.fillStyle = 'rgba(255, 244, 230, 0.78)';
    ctx.font = '700 24px "Plus Jakarta Sans", sans-serif';
    ctx.fillText(lbl, bx + 34, by + 68);
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 44px "Space Grotesk", sans-serif';
    ctx.fillText(val, bx + 34, by + 148);
  });

  // Tagline
  ctx.textAlign = 'center';
  ctx.fillStyle = '#FFF7ED';
  ctx.font = 'italic 600 36px "Plus Jakarta Sans", sans-serif';
  wrapText(ctx, `“${w.tagline}”`, 540, 1485, 780, 52);

  // Footer
  ctx.fillStyle = 'rgba(255,247,237,0.75)';
  ctx.font = '600 28px "Plus Jakarta Sans", sans-serif';
  ctx.fillText(`Ateneo · ${w.semester_name}`, 540, 1735);

  const a = document.createElement('a');
  a.download = `ateneo-wrapped-${w.week_label.replace(/[^0-9a-zA-Z]/g, '-')}.png`;
  a.href = c.toDataURL('image/png');
  a.click();
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

function wrapText(ctx, text, x, y, maxWidth, lineHeight) {
  const words = text.split(' ');
  let line = '';
  let cy = y;
  for (let n = 0; n < words.length; n++) {
    const test = line + words[n] + ' ';
    if (ctx.measureText(test).width > maxWidth && n > 0) {
      ctx.fillText(line.trim(), x, cy);
      line = words[n] + ' ';
      cy += lineHeight;
    } else {
      line = test;
    }
  }
  ctx.fillText(line.trim(), x, cy);
}
