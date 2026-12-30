// Arcade Estudiantil — 5 Fast, Cozy Lofi Minigames Connected to Persistent XP, Coins & Streaks
import { api } from './api.js';
import { playSfx } from './audio.js';
import { burstConfetti, celebrateRewardResult } from './fx.js';
import { renderPetSvg } from './lofi_pet.js';
import { esc, showToast, state } from './state.js';

let activeCleanup = null;
let useBonusTokenFlag = false;

export function clearArcadeTimers() {
  if (typeof activeCleanup === 'function') {
    activeCleanup();
    activeCleanup = null;
  }
}

const FALLBACK_QUIZ = [
  { q: '¿Cuál es la derivada de x³?', a: '3x²', opts: ['3x²', 'x²', '3x', 'x⁴/4'] },
  { q: '¿Qué estructura de datos sigue el orden LIFO (último en entrar, primero en salir)?', a: 'Pila (Stack)', opts: ['Pila (Stack)', 'Cola (Queue)', 'Lista enlazada', 'Árbol binario'] },
  { q: '¿Cuál es la unidad del Sistema Internacional para la fuerza?', a: 'Newton (N)', opts: ['Newton (N)', 'Joule (J)', 'Watt (W)', 'Pascal (Pa)'] },
  { q: 'En estadística, ¿qué mide la desviación estándar?', a: 'La dispersión respecto a la media', opts: ['La dispersión respecto a la media', 'El valor más frecuente', 'El dato central exacto', 'La suma total de muestras'] },
  { q: '¿Cuál es la complejidad temporal de la búsqueda binaria?', a: 'O(log n)', opts: ['O(log n)', 'O(n)', 'O(n²)', 'O(1)'] },
  { q: '¿Qué gas compone aproximadamente el 78% de la atmósfera terrestre?', a: 'Nitrógeno', opts: ['Nitrógeno', 'Oxígeno', 'Dióxido de carbono', 'Argón'] },
  { q: '¿Qué código HTTP indica que un recurso no fue encontrado?', a: '404', opts: ['404', '200', '301', '500'] },
  { q: '¿Quién formuló las tres leyes clásicas del movimiento?', a: 'Isaac Newton', opts: ['Isaac Newton', 'Nikola Tesla', 'Marie Curie', 'Galileo Galilei'] },
  { q: '¿Qué significa la técnica Pomodoro tradicional?', a: '25 min de foco + 5 min de pausa', opts: ['25 min de foco + 5 min de pausa', '90 min sin parar', 'Estudiar solo de noche', 'Leer en voz alta'] },
  { q: '¿Cuál es el valor aproximado de la constante de Euler (e)?', a: '2.718', opts: ['2.718', '3.141', '1.618', '1.414'] },
  { q: '¿En qué orgánulo celular ocurre principalmente la respiración aeróbica?', a: 'Mitocondria', opts: ['Mitocondria', 'Ribosoma', 'Aparato de Golgi', 'Lisosoma'] },
  { q: '¿Qué filósofo griego fundó la Academia en Atenas?', a: 'Platón', opts: ['Platón', 'Sócrates', 'Epicuro', 'Heráclito'] },
  { q: '¿Cuántos bits conforman un byte?', a: '8 bits', opts: ['8 bits', '4 bits', '16 bits', '32 bits'] },
  { q: '¿Cuál es la integral indefinida de cos(x) dx?', a: 'sen(x) + C', opts: ['sen(x) + C', '-sen(x) + C', 'tan(x) + C', '-cos(x) + C'] },
];

const FALLBACK_MEMORY_PAIRS = [
  ['∫ f(x) dx', 'Integral'],
  ['O(log n)', 'Búsqueda binaria'],
  ['F = m · a', '2ª Ley Newton'],
  ['ATP', 'Energía celular'],
  ['E = mc²', 'Relatividad'],
  ['π ≈ 3.1416', 'Razón circular'],
  ['HTTP 200', 'Respuesta OK'],
  ['ADN', 'Doble hélice'],
];

const TYPING_QUOTES = [
  'La constancia tranquila vence al afán de última hora.',
  'Un bloque de veinticinco minutos bien enfocado vale oro en semana de parciales.',
  'Café tibio, música suave y un paso claro a la vez.',
  'Entender un concepto hoy te regala paz antes del examen final.',
  'Descansar cinco minutos con intención recarga tu memoria.',
  'Cada apunte ordenado es un favor para tu yo del futuro.',
  'Aprender en equipo convierte las materias difíciles en buenos recuerdos.',
  'Pequeños hábitos diarios construyen un semestre extraordinario.',
];

// 60 crisp 5-letter Spanish campus/study words (ASCII uppercase for clean typing)
const WORDLE_WORDS = [
  'CLASE', 'NOTAS', 'LIBRO', 'MENTE', 'RITMO', 'LOGRO', 'METAS', 'GENIO',
  'DATOS', 'MAPAS', 'TEMAS', 'FUEGO', 'RACHA', 'EXITO', 'GRADO', 'BECAS',
  'TEXTO', 'PISTA', 'IDEAS', 'PUNTO', 'SOLAR', 'ATOMO', 'ONDAS', 'FIBRA',
  'NUBES', 'TARDE', 'NOCHE', 'SABIO', 'SALON', 'GRUPO', 'TAREA', 'PASOS',
  'LUCES', 'CALMA', 'PIANO', 'VINIL', 'HOJAS', 'LAPIZ', 'PAPEL', 'TORRE',
  'PLAZA', 'PATIO', 'NIVEL', 'CLAVE', 'REGLA', 'VALOR', 'FORMA', 'SERIE',
  'SIGNO', 'TRAMA', 'VERSO', 'AUTOR', 'PROSA', 'ETICA', 'LEYES', 'RADIO',
  'LASER', 'VAPOR', 'BRISA', 'AROMA', 'TINTA', 'PLUMA', 'FOCOS', 'CURSO',
];

function getDailyWordleTarget(isoDate) {
  const s = isoDate || new Date().toISOString().slice(0, 10);
  let hash = 0;
  for (let i = 0; i < s.length; i++) {
    hash = (hash * 31 + s.charCodeAt(i)) >>> 0;
  }
  return WORDLE_WORDS[hash % WORDLE_WORDS.length];
}

function shuffle(arr) {
  const a = [...arr];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

const GAMES_META = [
  {
    id: 'combo_rush',
    icon: '⚡',
    title: 'Duelo de Tarjetas',
    tag: '60s · Combo x5',
    accent: 'var(--vermilion)',
    desc: 'Responde rápido con tus propias tarjetas de estudio o cultura universitaria. Sube el combo sin perder tus 3 corazones.',
  },
  {
    id: 'memory_lofi',
    icon: '🧠',
    title: 'Memoria Lofi',
    tag: 'Parejas 3D',
    accent: 'var(--accent)',
    desc: 'Empareja conceptos y definiciones de tus materias volteando cartas ilustradas. Bono especial por pocos movimientos.',
  },
  {
    id: 'mental_sprint',
    icon: '🔢',
    title: 'Sprint Mental',
    tag: '45s · Agilidad',
    accent: 'var(--sage)',
    desc: 'Cálculo rápido, secuencias lógicas y patrones que suben de nivel mientras aciertas. Ideal para despertar la mente.',
  },
  {
    id: 'cafe_typing',
    icon: '☕',
    title: 'Café Typing Lofi',
    tag: 'Descanso Zen',
    accent: 'var(--ochre)',
    desc: 'Relájate 2 minutos escribiendo conceptos y frases con sonidos suaves de teclado mecánico. Mide tu PPM y precisión.',
  },
  {
    id: 'campus_wordle',
    icon: '🧩',
    title: 'Palabra del Campus',
    tag: 'Reto Diario',
    accent: 'var(--accent-2)',
    desc: 'Adivina la palabra universitaria del día en 6 intentos y comparte tu cuadrícula de resultados con tu parche.',
  },
];

export function renderArcadeView(container, app) {
  clearArcadeTimers();

  const gam = state.gamification;
  const gp = gam?.profile;
  const bests = {};
  for (const b of gam?.minigame_bests || []) {
    bests[b.game_id] = b;
  }

  if (state.arcadeActiveGame) {
    renderGameStage(container, app, state.arcadeActiveGame, bests);
    return;
  }

  const fullPlays = gp?.daily_arcade_full_plays ?? 0;
  const fullCap = gp?.daily_arcade_cap ?? 6;
  const underCap = fullPlays < fullCap;
  const bonusTokens = gp?.arcade_bonus_tokens ?? 0;
  const wordleDone = Boolean(gam?.wordle_today?.completed);

  if (bonusTokens <= 0) useBonusTokenFlag = false;

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Arcade Estudiantil · Descansos Inteligentes · XP y Monedas</span>
        <h1>Juega, repasa y recarga tu mente</h1>
      </div>
      <div class="page-actions">
        <button class="btn" id="arc-go-study" type="button">🍅 Volver a Pomodoro</button>
        <button class="btn btn-primary" id="arc-go-rewards" type="button">🛍️ Tienda (${gp?.coins ?? 80} 🪙)</button>
      </div>
    </div>

    <!-- Arcade Cozy HUD Banner -->
    <section class="arcade-hud-banner">
      <div class="row-gap" style="gap:14px">
        ${renderPetSvg(gp?.equipped_pet || 'gato', gp?.equipped_accessory || 'none', 'happy', 74)}
        <div class="stack-sm" style="gap:4px">
          <div class="row-gap" style="flex-wrap:wrap;gap:8px">
            <strong style="font-size:1.05rem">Sala de Descanso Lofi</strong>
            <span class="tag tag-ochre">🪙 ${gp?.coins ?? 80} granos</span>
            <span class="tag tag-accent">🔥 ${gp?.streak_days ?? 0}d racha</span>
            <span class="tag tag-sage">⚡ ${bonusTokens} ficha${bonusTokens === 1 ? '' : 's'} Bonus x2</span>
          </div>
          <p class="text-xs muted">
            ${
              underCap
                ? `Te quedan <strong>${fullCap - fullPlays} de ${fullCap}</strong> partidas con recompensa plena hoy. ¡Completa Pomodoros o tareas para ganar Fichas Bonus x2!`
                : `Ya disfrutaste tus ${fullCap} partidas plenas de hoy 🌿 Puedes seguir jugando en modo chill o completar un Pomodoro para recargar Fichas x2.`
            }
          </p>
        </div>
      </div>

      ${
        bonusTokens > 0
          ? `
        <label class="toggle-chip" style="background:var(--surface-solid);border-color:var(--ochre)">
          <input type="checkbox" id="arc-use-bonus" ${useBonusTokenFlag ? 'checked' : ''}>
          <span>⚡ Activar Ficha Bonus x2 en la próxima partida</span>
        </label>
      `
          : `<button class="btn btn-sm btn-sage" id="arc-earn-token" type="button">+ Ganar Ficha x2 en Pomodoro</button>`
      }
    </section>

    <!-- 5 Minigames Grid -->
    <section class="arcade-grid">
      ${GAMES_META.map((g) => {
        const b = bests[g.id];
        const isWordle = g.id === 'campus_wordle';
        return `
          <article class="arcade-game-card" data-launch-game="${g.id}">
            <div class="row-between">
              <span class="arcade-game-ico" style="background:color-mix(in srgb, ${g.accent} 14%, transparent)">${g.icon}</span>
              <span class="tag ${isWordle && !wordleDone ? 'tag-vermilion' : 'tag-accent'}">
                ${isWordle ? (wordleDone ? '✓ Jugado hoy' : 'Reto Diario · Nuevo') : g.tag}
              </span>
            </div>
            <div>
              <h3>${g.title}</h3>
              <p class="text-sm muted" style="margin-top:5px">${g.desc}</p>
            </div>
            <div class="row-between" style="margin-top:auto;padding-top:10px;border-top:1px solid var(--border)">
              <div class="text-xs muted mono">
                ${
                  b
                    ? `Récord: <strong>${b.best_score}</strong> · ${b.plays_count} partida${b.plays_count === 1 ? '' : 's'}`
                    : 'Sin récord todavía'
                }
              </div>
              <button class="btn btn-sm btn-primary" data-play-btn="${g.id}" type="button">
                ${isWordle && wordleDone ? 'Ver resultado →' : 'Jugar →'}
              </button>
            </div>
          </article>
        `;
      }).join('')}
    </section>
  `;

  container.querySelector('#arc-go-study')?.addEventListener('click', () => {
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
  });
  container.querySelector('#arc-go-rewards')?.addEventListener('click', () => {
    state.rewardsTab = 'tienda';
    app.navigate('recompensas');
  });
  container.querySelector('#arc-earn-token')?.addEventListener('click', () => {
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
  });
  container.querySelector('#arc-use-bonus')?.addEventListener('change', (e) => {
    useBonusTokenFlag = e.target.checked;
    playSfx('check');
  });

  container.querySelectorAll('[data-launch-game]').forEach((card) => {
    card.addEventListener('click', () => {
      playSfx('check');
      state.arcadeActiveGame = card.dataset.launchGame;
      renderArcadeView(container, app);
    });
  });
}

function renderGameStage(container, app, gameId, bests) {
  const meta = GAMES_META.find((g) => g.id === gameId) || GAMES_META[0];
  const gp = state.gamification?.profile;

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">Arcade Estudiantil · ${esc(meta.tag)}</span>
        <h1>${meta.icon} ${esc(meta.title)}</h1>
      </div>
      <div class="page-actions">
        ${useBonusTokenFlag && (gp?.arcade_bonus_tokens || 0) > 0 ? '<span class="tag tag-ochre">⚡ Ficha Bonus x2 activa</span>' : ''}
        <button class="btn" id="arc-back-hub" type="button">← Volver al Arcade</button>
      </div>
    </div>
    <div id="arcade-stage-body" class="surface arcade-stage-shell"></div>
  `;

  container.querySelector('#arc-back-hub')?.addEventListener('click', () => {
    clearArcadeTimers();
    state.arcadeActiveGame = null;
    renderArcadeView(container, app);
  });

  const stage = container.querySelector('#arcade-stage-body');
  const submitResult = async (payload) => {
    try {
      const res = await api.finishMinigame({
        ...payload,
        use_bonus_token: useBonusTokenFlag,
      });
      useBonusTokenFlag = false;
      state.gamification = res.overview;
      celebrateRewardResult(res);
      app.updateBadgesExternal?.();
      return res;
    } catch (err) {
      showToast(err.message, 'error');
      return null;
    }
  };

  if (gameId === 'combo_rush') mountComboRush(stage, app, bests[gameId], submitResult);
  else if (gameId === 'memory_lofi') mountMemoryLofi(stage, app, bests[gameId], submitResult);
  else if (gameId === 'mental_sprint') mountMentalSprint(stage, app, bests[gameId], submitResult);
  else if (gameId === 'cafe_typing') mountCafeTyping(stage, app, bests[gameId], submitResult);
  else if (gameId === 'campus_wordle') mountCampusWordle(stage, app, submitResult);
}

function renderFinishSummaryHtml(title, statsRows, rewardRes, bestBefore) {
  const isNewRecord = rewardRes && statsRows[0]?.val > (bestBefore?.best_score ?? -1);
  return `
    <div class="arcade-finish-card">
      <div style="font-size:2.6rem">${isNewRecord ? '🏆' : '✨'}</div>
      <h2>${esc(title)}</h2>
      ${isNewRecord ? '<span class="tag tag-ochre">¡NUEVO RÉCORD PERSONAL!</span>' : ''}
      <div class="arcade-finish-stats">
        ${statsRows
          .map(
            (s) => `
          <div class="arcade-stat-pill">
            <span class="text-xs muted">${esc(s.label)}</span>
            <strong class="mono">${esc(String(s.val))}</strong>
          </div>
        `
          )
          .join('')}
      </div>
      ${
        rewardRes
          ? `
        <div class="alert-banner alert-success" style="margin:0;width:min(460px,100%)">
          <strong>+${rewardRes.delta_xp} XP · +${rewardRes.delta_coins} 🪙</strong> — ${esc(rewardRes.message)}
        </div>
      `
          : ''
      }
      <div class="row-gap" style="justify-content:center;flex-wrap:wrap;margin-top:6px">
        <button class="btn btn-primary" id="arc-play-again" type="button">Jugar otra vez</button>
        <button class="btn" id="arc-return-lobby" type="button">Elegir otro juego</button>
        <button class="btn btn-sage" id="arc-to-pomo" type="button">🍅 Ir a estudiar</button>
      </div>
    </div>
  `;
}

// =============================================================================
// GAME 1: ⚡ Duelo de Tarjetas (Combo Rush — 60s)
// =============================================================================
function buildComboQuestions() {
  const cards = (state.flashcards || []).filter((c) => c.front && c.back);
  const custom = [];
  if (cards.length >= 4) {
    const allBacks = cards.map((c) => c.back.trim());
    for (const c of shuffle(cards)) {
      const correct = c.back.trim();
      const distractors = shuffle(allBacks.filter((b) => b !== correct)).slice(0, 3);
      if (distractors.length === 3) {
        custom.push({
          q: `${c.course_name ? `[${c.course_name}] ` : ''}${c.front}`,
          a: correct,
          opts: shuffle([correct, ...distractors]),
          fromUser: true,
        });
      }
    }
  }
  const builtIn = shuffle(FALLBACK_QUIZ).map((x) => ({ ...x, opts: shuffle(x.opts), fromUser: false }));
  return [...custom, ...builtIn];
}

function mountComboRush(stage, app, best, submitResult) {
  const pool = buildComboQuestions();
  let idx = 0;
  let score = 0;
  let combo = 0;
  let maxCombo = 0;
  let hearts = 3;
  let timeLeft = 60;
  let answered = 0;
  let correctCnt = 0;
  let locked = false;
  let ended = false;

  const multFor = (c) => (c >= 8 ? 5 : c >= 5 ? 3 : c >= 3 ? 2 : 1);

  const finish = async (reason) => {
    if (ended) return;
    ended = true;
    clearArcadeTimers();
    const acc = answered ? Math.round((correctCnt / answered) * 100) : 0;
    if (score >= 100) burstConfetti({ count: 50 });
    const res = await submitResult({
      game_id: 'combo_rush',
      score,
      accuracy: acc,
      max_combo: maxCombo,
      won: score > 0,
      duration_secs: 60 - timeLeft,
    });
    stage.innerHTML = renderFinishSummaryHtml(
      reason,
      [
        { label: 'Puntaje', val: score },
        { label: 'Combo Máx.', val: `x${maxCombo}` },
        { label: 'Precisión', val: `${acc}%` },
      ],
      res,
      best
    );
    bindFinishButtons(stage, app, 'combo_rush');
  };

  const renderQ = () => {
    if (ended) return;
    const item = pool[idx % pool.length];
    const mult = multFor(combo);
    const feverPct = Math.min(100, Math.round((combo / 8) * 100));

    stage.innerHTML = `
      <div class="arcade-topbar">
        <div class="row-gap">
          <span class="tag tag-vermilion mono" id="cr-timer">⏱ ${timeLeft}s</span>
          <span class="tag tag-ochre mono">Puntos: <strong id="cr-score">${score}</strong></span>
          <span class="tag tag-accent mono">Combo ${combo} (x${mult})</span>
        </div>
        <div class="row-gap">
          <span style="font-size:1.1rem" aria-label="Vidas">${'❤️'.repeat(hearts)}${'🤍'.repeat(Math.max(0, 3 - hearts))}</span>
        </div>
      </div>

      <div class="fever-track" title="Barra de fiebre de combo">
        <div class="fever-fill" style="width:${feverPct}%"></div>
      </div>

      <div class="arcade-question-box">
        ${item.fromUser ? '<span class="tag tag-sage" style="margin-bottom:8px">📚 De tus propias tarjetas</span>' : '<span class="tag" style="margin-bottom:8px">🎓 Reto universitario</span>'}
        <h2 style="font-size:1.25rem;line-height:1.4">${esc(item.q)}</h2>
      </div>

      <div class="arcade-options-grid">
        ${item.opts
          .map(
            (opt, i) => `
          <button class="arcade-opt-btn" data-cr-opt="${i}" type="button">
            <kbd>${i + 1}</kbd>
            <span>${esc(opt)}</span>
          </button>
        `
          )
          .join('')}
      </div>
    `;

    const pick = (optIdx) => {
      if (locked || ended) return;
      locked = true;
      answered += 1;
      const chosen = item.opts[optIdx];
      const btns = stage.querySelectorAll('[data-cr-opt]');
      if (chosen === item.a) {
        correctCnt += 1;
        combo += 1;
        maxCombo = Math.max(maxCombo, combo);
        score += 20 * multFor(combo);
        btns[optIdx]?.classList.add('is-correct');
        playSfx(combo >= 3 ? 'combo' : 'check');
      } else {
        combo = 0;
        hearts -= 1;
        btns[optIdx]?.classList.add('is-wrong');
        item.opts.forEach((o, j) => {
          if (o === item.a) btns[j]?.classList.add('is-correct');
        });
        playSfx('error');
      }
      setTimeout(() => {
        locked = false;
        if (hearts <= 0) {
          finish('¡Sin corazones! Gran duelo');
        } else {
          idx += 1;
          renderQ();
        }
      }, 480);
    };

    stage.querySelectorAll('[data-cr-opt]').forEach((b) => {
      b.addEventListener('click', () => pick(Number(b.dataset.crOpt)));
    });
    stage._pick = pick;
  };

  const onKey = (e) => {
    if (['1', '2', '3', '4'].includes(e.key) && stage._pick) {
      e.preventDefault();
      stage._pick(Number(e.key) - 1);
    }
  };
  window.addEventListener('keydown', onKey);

  const timerId = setInterval(() => {
    timeLeft -= 1;
    const tEl = document.getElementById('cr-timer');
    if (tEl) tEl.textContent = `⏱ ${timeLeft}s`;
    if (timeLeft <= 0) {
      finish('¡Tiempo completado!');
    }
  }, 1000);

  activeCleanup = () => {
    clearInterval(timerId);
    window.removeEventListener('keydown', onKey);
  };

  renderQ();
}

// =============================================================================
// GAME 2: 🧠 Memoria Lofi (Parejas de Conceptos 3D)
// =============================================================================
function mountMemoryLofi(stage, app, best, submitResult) {
  const userCards = (state.flashcards || [])
    .filter((c) => c.front && c.back && c.front.length <= 58 && c.back.length <= 58)
    .slice(0, 6);
  const basePairs =
    userCards.length >= 6
      ? userCards.map((c) => [c.front.trim(), c.back.trim()])
      : shuffle(FALLBACK_MEMORY_PAIRS).slice(0, 6);

  const deck = shuffle(
    basePairs.flatMap(([term, def], pairId) => [
      { uid: `${pairId}-a`, pairId, text: term, kind: 'Concepto' },
      { uid: `${pairId}-b`, pairId, text: def, kind: 'Definición' },
    ])
  );

  let flipped = [];
  const matched = new Set();
  let moves = 0;
  let elapsed = 0;
  let busy = false;
  let ended = false;

  const timerId = setInterval(() => {
    elapsed += 1;
    const el = document.getElementById('mem-time');
    if (el) el.textContent = `⏱ ${elapsed}s`;
  }, 1000);

  activeCleanup = () => clearInterval(timerId);

  const renderBoard = () => {
    stage.innerHTML = `
      <div class="arcade-topbar">
        <div class="row-gap">
          <span class="tag tag-accent mono" id="mem-time">⏱ ${elapsed}s</span>
          <span class="tag tag-ochre mono">Movimientos: <strong id="mem-moves">${moves}</strong></span>
          <span class="tag tag-sage mono">Parejas: ${matched.size}/${basePairs.length}</span>
        </div>
        <span class="text-xs muted">${userCards.length >= 6 ? '📚 Usando tus flashcards' : '✨ Conceptos universitarios'}</span>
      </div>

      <div class="memory-grid">
        ${deck
          .map((card, i) => {
            const isOpen = flipped.includes(i) || matched.has(card.pairId);
            const isDone = matched.has(card.pairId);
            return `
              <button class="mem-card ${isOpen ? 'is-flipped' : ''} ${isDone ? 'is-matched' : ''}" data-mem-idx="${i}" type="button" ${isDone ? 'disabled' : ''}>
                <div class="mem-card-inner">
                  <div class="mem-card-back">
                    <span>🌿</span>
                    <small>Ateneo</small>
                  </div>
                  <div class="mem-card-front">
                    <span class="mem-kind">${card.kind}</span>
                    <strong>${esc(card.text)}</strong>
                  </div>
                </div>
              </button>
            `;
          })
          .join('')}
      </div>
    `;

    stage.querySelectorAll('[data-mem-idx]').forEach((btn) => {
      btn.addEventListener('click', () => onFlip(Number(btn.dataset.memIdx)));
    });
  };

  const onFlip = async (i) => {
    if (busy || ended || flipped.includes(i) || matched.has(deck[i].pairId)) return;
    playSfx('tick');
    flipped.push(i);
    renderBoard();

    if (flipped.length === 2) {
      moves += 1;
      busy = true;
      const [a, b] = flipped;
      if (deck[a].pairId === deck[b].pairId) {
        matched.add(deck[a].pairId);
        flipped = [];
        busy = false;
        playSfx('combo');
        renderBoard();

        if (matched.size === basePairs.length) {
          ended = true;
          clearArcadeTimers();
          const score = Math.max(80, 320 - moves * 11 - elapsed);
          const acc = Math.min(100, Math.round((basePairs.length / Math.max(1, moves)) * 100));
          burstConfetti({ count: 56 });
          const res = await submitResult({
            game_id: 'memory_lofi',
            score,
            accuracy: acc,
            moves,
            won: true,
            duration_secs: elapsed,
          });
          stage.innerHTML = renderFinishSummaryHtml(
            '¡Tablero completado con maestría!',
            [
              { label: 'Puntaje', val: score },
              { label: 'Movimientos', val: moves },
              { label: 'Tiempo', val: `${elapsed}s` },
            ],
            res,
            best
          );
          bindFinishButtons(stage, app, 'memory_lofi');
        }
      } else {
        setTimeout(() => {
          flipped = [];
          busy = false;
          renderBoard();
        }, 720);
      }
    }
  };

  renderBoard();
}

// =============================================================================
// GAME 3: 🔢 Sprint Mental (45s Calentamiento Cerebral Progresivo)
// =============================================================================
function generateMentalChallenge(level) {
  const mode = Math.random();
  let prompt = '';
  let ans = 0;

  if (mode < 0.45) {
    // Quick arithmetic
    const maxN = 10 + level * 8;
    const a = 3 + Math.floor(Math.random() * maxN);
    const b = 2 + Math.floor(Math.random() * (level >= 3 ? 14 : 9));
    const ops = level >= 2 ? ['+', '-', '×'] : ['+', '-'];
    const op = ops[Math.floor(Math.random() * ops.length)];
    if (op === '+') {
      prompt = `${a} + ${b} = ?`;
      ans = a + b;
    } else if (op === '-') {
      const hi = Math.max(a, b);
      const lo = Math.min(a, b);
      prompt = `${hi} − ${lo} = ?`;
      ans = hi - lo;
    } else {
      const x = 2 + Math.floor(Math.random() * (5 + level * 2));
      const y = 2 + Math.floor(Math.random() * 9);
      prompt = `${x} × ${y} = ?`;
      ans = x * y;
    }
  } else if (mode < 0.78) {
    // Sequence pattern
    const start = 2 + Math.floor(Math.random() * 9);
    if (level >= 3 && Math.random() < 0.45) {
      // Geometric x2
      prompt = `Secuencia: ${start}, ${start * 2}, ${start * 4}, ${start * 8}, ?`;
      ans = start * 16;
    } else {
      const step = 2 + Math.floor(Math.random() * (4 + level * 2));
      prompt = `Secuencia: ${start}, ${start + step}, ${start + step * 2}, ${start + step * 3}, ?`;
      ans = start + step * 4;
    }
  } else {
    // Reverse algebra
    const x = 2 + Math.floor(Math.random() * (7 + level * 3));
    const mult = 2 + Math.floor(Math.random() * 5);
    const add = 1 + Math.floor(Math.random() * 9);
    const rhs = x * mult + add;
    prompt = `Si ${mult}·x + ${add} = ${rhs}, ¿cuánto vale x?`;
    ans = x;
  }

  const optsSet = new Set([ans]);
  while (optsSet.size < 4) {
    const delta = (Math.floor(Math.random() * 9) + 1) * (Math.random() < 0.5 ? 1 : -1);
    const cand = ans + delta;
    if (cand >= 0) optsSet.add(cand);
  }
  return { prompt, ans, opts: shuffle([...optsSet]) };
}

function mountMentalSprint(stage, app, best, submitResult) {
  let timeLeft = 45;
  let score = 0;
  let streak = 0;
  let maxStreak = 0;
  let total = 0;
  let hits = 0;
  let ended = false;
  let current = generateMentalChallenge(1);

  const finish = async () => {
    if (ended) return;
    ended = true;
    clearArcadeTimers();
    const acc = total ? Math.round((hits / total) * 100) : 0;
    if (score >= 120) burstConfetti({ count: 52 });
    const res = await submitResult({
      game_id: 'mental_sprint',
      score,
      accuracy: acc,
      max_combo: maxStreak,
      won: hits >= 3,
      duration_secs: 45 - timeLeft,
    });
    stage.innerHTML = renderFinishSummaryHtml(
      '¡Mente despierta y lista para estudiar!',
      [
        { label: 'Puntaje', val: score },
        { label: 'Aciertos', val: `${hits}/${total}` },
        { label: 'Racha Máx.', val: maxStreak },
      ],
      res,
      best
    );
    bindFinishButtons(stage, app, 'mental_sprint');
  };

  const renderChallenge = () => {
    if (ended) return;
    const tier = Math.min(5, 1 + Math.floor(hits / 3));
    stage.innerHTML = `
      <div class="arcade-topbar">
        <div class="row-gap">
          <span class="tag tag-vermilion mono" id="ms-timer">⏱ ${timeLeft}s</span>
          <span class="tag tag-ochre mono">Puntos: <strong>${score}</strong></span>
          <span class="tag tag-sage">Nivel ${tier}</span>
        </div>
        <span class="tag tag-accent mono">🔥 Racha ${streak}</span>
      </div>

      <div class="arcade-question-box">
        <span class="text-xs muted">Calcula rápido (también puedes usar teclas 1–4)</span>
        <h2 class="mono" style="font-size:1.7rem;margin-top:8px">${esc(current.prompt)}</h2>
      </div>

      <div class="arcade-options-grid">
        ${current.opts
          .map(
            (val, i) => `
          <button class="arcade-opt-btn mono" data-ms-opt="${i}" type="button" style="font-size:1.25rem;justify-content:center">
            <kbd>${i + 1}</kbd>
            <strong>${val}</strong>
          </button>
        `
          )
          .join('')}
      </div>
    `;

    const choose = (i) => {
      if (ended) return;
      total += 1;
      const val = current.opts[i];
      if (val === current.ans) {
        hits += 1;
        streak += 1;
        maxStreak = Math.max(maxStreak, streak);
        score += 15 + tier * 5 + Math.min(15, streak * 2);
        playSfx(streak >= 3 ? 'combo' : 'check');
      } else {
        streak = 0;
        playSfx('error');
      }
      const nextTier = Math.min(5, 1 + Math.floor(hits / 3));
      current = generateMentalChallenge(nextTier);
      renderChallenge();
    };

    stage.querySelectorAll('[data-ms-opt]').forEach((b) => {
      b.addEventListener('click', () => choose(Number(b.dataset.msOpt)));
    });
    stage._choose = choose;
  };

  const onKey = (e) => {
    if (['1', '2', '3', '4'].includes(e.key) && stage._choose) {
      e.preventDefault();
      stage._choose(Number(e.key) - 1);
    }
  };
  window.addEventListener('keydown', onKey);

  const timerId = setInterval(() => {
    timeLeft -= 1;
    const t = document.getElementById('ms-timer');
    if (t) t.textContent = `⏱ ${timeLeft}s`;
    if (timeLeft <= 0) finish();
  }, 1000);

  activeCleanup = () => {
    clearInterval(timerId);
    window.removeEventListener('keydown', onKey);
  };

  renderChallenge();
}

// =============================================================================
// GAME 4: ☕ Café Typing Lofi (Zen Pomodoro Break Typing)
// =============================================================================
function mountCafeTyping(stage, app, best, submitResult) {
  const userLines = (state.flashcards || [])
    .map((c) => `${c.front}: ${c.back}`.replace(/\s+/g, ' ').trim())
    .filter((s) => s.length >= 26 && s.length <= 92);
  const rounds = shuffle([...userLines.slice(0, 2), ...TYPING_QUOTES]).slice(0, 3);

  let roundIdx = 0;
  let typed = '';
  let startTime = null;
  let totalChars = 0;
  let errorChars = 0;
  let ended = false;

  const finish = async () => {
    if (ended) return;
    ended = true;
    clearArcadeTimers();
    const secs = Math.max(4, Math.round((Date.now() - (startTime || Date.now())) / 1000));
    const wpm = Math.round((totalChars / 5) / (secs / 60));
    const acc = Math.max(50, Math.round(((totalChars - errorChars) / Math.max(1, totalChars)) * 100));
    const score = Math.round(wpm * 3 + acc);
    burstConfetti({ count: 44 });
    const res = await submitResult({
      game_id: 'cafe_typing',
      score,
      accuracy: acc,
      won: true,
      duration_secs: secs,
    });
    stage.innerHTML = renderFinishSummaryHtml(
      '¡Descanso Zen completado!',
      [
        { label: 'Velocidad', val: `${wpm} PPM` },
        { label: 'Precisión', val: `${acc}%` },
        { label: 'Puntaje', val: score },
      ],
      res,
      best
    );
    bindFinishButtons(stage, app, 'cafe_typing');
  };

  const renderStage = () => {
    const target = rounds[roundIdx];
    const secs = startTime ? Math.max(1, (Date.now() - startTime) / 1000) : 0;
    const liveWpm = secs > 1 ? Math.round(((totalChars + typed.length) / 5) / (secs / 60)) : 0;
    const liveAcc =
      totalChars + typed.length > 0
        ? Math.max(0, Math.round(((totalChars + typed.length - errorChars) / (totalChars + typed.length)) * 100))
        : 100;

    const charsHtml = [...target]
      .map((ch, i) => {
        let cls = 'tp-pending';
        if (i < typed.length) {
          cls = typed[i] === ch ? 'tp-ok' : 'tp-err';
        } else if (i === typed.length) {
          cls = 'tp-cur';
        }
        return `<span class="${cls}">${esc(ch)}</span>`;
      })
      .join('');

    stage.innerHTML = `
      <div class="arcade-topbar">
        <div class="row-gap">
          <span class="tag tag-ochre">Frase ${roundIdx + 1} de ${rounds.length}</span>
          <span class="tag tag-sage mono">${liveWpm} PPM</span>
          <span class="tag tag-accent mono">${liveAcc}% precisión</span>
        </div>
        <span class="text-xs muted">☕ Sin afán · escribe al ritmo Lofi</span>
      </div>

      <div class="typing-paper-box">
        <div class="typing-display">${charsHtml}</div>
      </div>

      <div class="field" style="max-width:680px;margin:0 auto;width:100%">
        <input class="input" id="typing-hidden-input" autocomplete="off" autocorrect="off" spellcheck="false"
               value="${esc(typed)}" placeholder="Empieza a escribir la frase aquí…" autofocus>
      </div>
    `;

    const inp = stage.querySelector('#typing-hidden-input');
    inp.focus();
    inp.setSelectionRange(inp.value.length, inp.value.length);
    inp.addEventListener('input', (e) => {
      if (ended) return;
      if (!startTime) startTime = Date.now();
      const val = e.target.value;
      if (val.length > typed.length) {
        const lastIdx = val.length - 1;
        playSfx('key');
        if (val[lastIdx] !== target[lastIdx]) {
          errorChars += 1;
        }
      }
      typed = val;
      if (typed.length >= target.length && typed === target) {
        totalChars += target.length;
        typed = '';
        roundIdx += 1;
        playSfx('combo');
        if (roundIdx >= rounds.length) {
          finish();
        } else {
          renderStage();
        }
      } else {
        renderStage();
      }
    });
  };

  renderStage();
}

// =============================================================================
// GAME 5: 🧩 Palabra del Campus (Reto Diario estilo Wordle)
// =============================================================================
function evalWordleGuess(guess, target) {
  const res = Array(5).fill('absent');
  const freq = {};
  for (let i = 0; i < 5; i++) {
    if (guess[i] === target[i]) {
      res[i] = 'correct';
    } else {
      freq[target[i]] = (freq[target[i]] || 0) + 1;
    }
  }
  for (let i = 0; i < 5; i++) {
    if (res[i] === 'correct') continue;
    if (freq[guess[i]] > 0) {
      res[i] = 'present';
      freq[guess[i]] -= 1;
    }
  }
  return res;
}

function mountCampusWordle(stage, app, submitResult) {
  const todayStr = state.gamification?.local_date || new Date().toISOString().slice(0, 10);
  const target = getDailyWordleTarget(todayStr);
  const saved = state.gamification?.wordle_today;

  let guesses = saved?.completed ? [...(saved.guesses || [])] : [];
  let current = '';
  let completed = Boolean(saved?.completed);
  let won = Boolean(saved?.won);
  let lastReward = null;

  const keyState = () => {
    const map = {};
    const rank = { absent: 1, present: 2, correct: 3 };
    for (const g of guesses) {
      const ev = evalWordleGuess(g, target);
      for (let i = 0; i < 5; i++) {
        const ch = g[i];
        if (!map[ch] || rank[ev[i]] > rank[map[ch]]) map[ch] = ev[i];
      }
    }
    return map;
  };

  const buildShareText = () => {
    const rows = guesses.map((g) =>
      evalWordleGuess(g, target)
        .map((s) => (s === 'correct' ? '🟩' : s === 'present' ? '🟨' : '⬜'))
        .join('')
    );
    return `🧩 Palabra del Campus (${todayStr}) ${won ? `${guesses.length}/6` : 'X/6'}\n${rows.join('\n')}\n🔥 Ateneo Lofi`;
  };

  const submitWord = async () => {
    if (completed || current.length !== 5) return;
    const word = current.toUpperCase();
    guesses.push(word);
    current = '';
    playSfx('check');

    if (word === target) {
      completed = true;
      won = true;
      burstConfetti({ count: 60 });
      playSfx('win');
      const score = Math.max(100, (7 - guesses.length) * 45);
      lastReward = await submitResult({
        game_id: 'campus_wordle',
        score,
        accuracy: 100,
        won: true,
        wordle_guesses: guesses,
      });
    } else if (guesses.length >= 6) {
      completed = true;
      won = false;
      playSfx('error');
      lastReward = await submitResult({
        game_id: 'campus_wordle',
        score: 30,
        accuracy: 50,
        won: false,
        wordle_guesses: guesses,
      });
    }
    renderWordle();
  };

  const pushLetter = (ch) => {
    if (completed) return;
    if (ch === 'ENTER') {
      if (current.length === 5) submitWord();
      else showToast('Escribe una palabra de 5 letras');
      return;
    }
    if (ch === 'BACK') {
      current = current.slice(0, -1);
      playSfx('tick');
      renderWordle();
      return;
    }
    if (/^[A-Z]$/.test(ch) && current.length < 5) {
      current += ch;
      playSfx('key');
      renderWordle();
    }
  };

  const KB_ROWS = [
    ['Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P'],
    ['A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L'],
    ['ENTER', 'Z', 'X', 'C', 'V', 'B', 'N', 'M', 'BACK'],
  ];

  const renderWordle = () => {
    const kmap = keyState();
    stage.innerHTML = `
      <div class="arcade-topbar">
        <div class="row-gap">
          <span class="tag tag-accent">📅 Reto del ${esc(todayStr)}</span>
          <span class="tag tag-ochre">5 letras · sin tildes</span>
        </div>
        <span class="text-xs muted">Misma palabra hoy para todo tu parche</span>
      </div>

      <div class="wordle-board">
        ${Array.from({ length: 6 }, (_, r) => {
          const g = guesses[r];
          const isCurrent = !completed && r === guesses.length;
          const ev = g ? evalWordleGuess(g, target) : null;
          return `
            <div class="wordle-row">
              ${Array.from({ length: 5 }, (_, c) => {
                const letter = g ? g[c] : isCurrent ? current[c] || '' : '';
                const stateCls = ev ? `w-${ev[c]}` : letter ? 'w-typed' : '';
                return `<div class="wordle-tile ${stateCls}">${esc(letter)}</div>`;
              }).join('')}
            </div>
          `;
        }).join('')}
      </div>

      ${
        completed
          ? `
        <div class="stack-sm" style="align-items:center;text-align:center;margin-top:8px">
          <div class="alert-banner ${won ? 'alert-success' : 'alert-warn'}" style="margin:0">
            ${
              won
                ? `🎉 <strong>¡Lo lograste en ${guesses.length} intento${guesses.length === 1 ? '' : 's'}!</strong> La palabra era <strong>${target}</strong>.`
                : `☕ Hoy era <strong>${target}</strong>. ¡Mañana habrá una nueva palabra del campus!`
            }
            ${lastReward ? `<br><strong>+${lastReward.delta_xp} XP · +${lastReward.delta_coins} 🪙</strong>` : ''}
          </div>
          <div class="row-gap" style="justify-content:center;flex-wrap:wrap">
            <button class="btn btn-primary btn-sm" id="btn-copy-wordle" type="button">📋 Copiar cuadrícula para WhatsApp</button>
            <button class="btn btn-sm" id="arc-return-lobby" type="button">Otros minijuegos</button>
          </div>
        </div>
      `
          : `
        <div class="wordle-kb">
          ${KB_ROWS.map(
            (row) => `
            <div class="wordle-kb-row">
              ${row
                .map((k) => {
                  const st = kmap[k] ? `w-${kmap[k]}` : '';
                  const wide = k === 'ENTER' || k === 'BACK' ? 'is-wide' : '';
                  const label = k === 'BACK' ? '⌫' : k === 'ENTER' ? 'Enviar' : k;
                  return `<button class="wordle-key ${st} ${wide}" data-wkey="${k}" type="button">${label}</button>`;
                })
                .join('')}
            </div>
          `
          ).join('')}
        </div>
      `
      }
    `;

    stage.querySelectorAll('[data-wkey]').forEach((b) => {
      b.addEventListener('click', () => pushLetter(b.dataset.wkey));
    });
    stage.querySelector('#btn-copy-wordle')?.addEventListener('click', async () => {
      const txt = buildShareText();
      await navigator.clipboard.writeText(txt).catch(() => {});
      playSfx('check');
      showToast('Cuadrícula copiada lista para pegar en WhatsApp o tu Sala', 'success');
    });
    stage.querySelector('#arc-return-lobby')?.addEventListener('click', () => {
      clearArcadeTimers();
      state.arcadeActiveGame = null;
      renderArcadeView(document.getElementById('main-view'), app);
    });
  };

  const onKey = (e) => {
    if (completed) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      pushLetter('ENTER');
    } else if (e.key === 'Backspace') {
      e.preventDefault();
      pushLetter('BACK');
    } else if (/^[a-zA-Z]$/.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) {
      pushLetter(e.key.toUpperCase());
    }
  };
  window.addEventListener('keydown', onKey);
  activeCleanup = () => window.removeEventListener('keydown', onKey);

  renderWordle();
}

function bindFinishButtons(stage, app, gameId) {
  stage.querySelector('#arc-play-again')?.addEventListener('click', () => {
    state.arcadeActiveGame = gameId;
    renderArcadeView(document.getElementById('main-view'), app);
  });
  stage.querySelector('#arc-return-lobby')?.addEventListener('click', () => {
    state.arcadeActiveGame = null;
    renderArcadeView(document.getElementById('main-view'), app);
  });
  stage.querySelector('#arc-to-pomo')?.addEventListener('click', () => {
    state.arcadeActiveGame = null;
    state.studyTab = 'pomodoro';
    app.navigate('estudio');
  });
}
