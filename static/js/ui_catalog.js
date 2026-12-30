import { api } from './api.js';
import { PALETTE, esc, showToast, state } from './state.js';

let searchDebounceTimer = null;

const FEATURED_ORGS = [
  'DPT-ISIST',
  'DPT-MATEM',
  'DPT-FÍSICA',
  'DPT-ELECT',
  'DPT-PPROD',
  'DPT-ICIVIL',
  'DPT-ADMÓN',
  'DPT-ECONOM',
  'DPT-PSICOL',
  'DPT-ARQUI',
  'DPT-DISIND',
  'DPT-COMUN',
  'DPT-DPRIV',
  'DPT-MEDINT',
  'DPT-FILOS',
  'DPT-MUSICA',
];

function colorForOrg(code) {
  let h = 5381;
  for (const ch of String(code || '')) {
    h = (h * 33 + ch.charCodeAt(0)) >>> 0;
  }
  return PALETTE[h % PALETTE.length];
}

function creditsRangeFromBucket(bucket) {
  if (bucket === '1') return { min_credits: 1, max_credits: 1.5 };
  if (bucket === '2') return { min_credits: 2, max_credits: 2.5 };
  if (bucket === '3') return { min_credits: 3, max_credits: 3.5 };
  if (bucket === '4+') return { min_credits: 4, max_credits: null };
  return { min_credits: null, max_credits: null };
}

export async function renderCatalogView(container, app) {
  const meta = state.catalogMeta;
  const f = state.catalogFilters;

  if (!meta) {
    container.innerHTML = `<div class="loading-shell"><div class="spinner"></div><p>Cargando catálogo oficial de la Pontificia Universidad Javeriana…</p></div>`;
    try {
      state.catalogMeta = await api.catalogMeta();
    } catch (err) {
      container.innerHTML = `<div class="surface empty-state"><p class="text-sm muted">No se pudo cargar el catálogo: ${esc(err.message)}</p></div>`;
      return;
    }
  }

  const m = state.catalogMeta;
  const basket = state.catalogBasket || [];
  const basketCredits = basket.reduce((acc, x) => acc + (Number(x.credits) || 0), 0);

  container.innerHTML = `
    <div class="page-header">
      <div class="page-header-left">
        <span class="page-kicker">${esc(m.university)} · ${m.total_courses.toLocaleString('es-CO')} asignaturas oficiales · ${m.academic_orgs.length} unidades académicas</span>
        <h1>Catálogo de Materias PUJ</h1>
      </div>
      <div class="page-actions">
        <span class="tag tag-sage">${m.open_courses.toLocaleString('es-CO')} abiertas</span>
        <span class="tag">${m.closed_courses.toLocaleString('es-CO')} cerradas</span>
        <button class="btn" id="btn-cat-my-courses" type="button">Mis materias (${(state.courses || []).length}) →</button>
      </div>
    </div>

    ${
      basket.length
        ? `
      <section class="surface catalog-basket-bar" style="margin-bottom:18px;border-color:var(--sage)">
        <div class="row-between">
          <div>
            <span class="tag tag-sage">Planeador de semestre · ${basket.length} materia(s) · ${basketCredits.toFixed(1)} créditos</span>
            <div class="chips-row" style="margin:8px 0 0">
              ${basket
                .map(
                  (b) => `
                <span class="sem-chip">
                  <span class="mono text-xs muted">${esc(b.course_id)}</span>
                  <span class="sem-chip-val">${esc(b.name)}</span>
                  <span class="mono text-xs muted">${b.credits} cr.</span>
                  <button class="btn btn-xs btn-danger-ghost" data-basket-rm="${esc(b.id)}" type="button" style="padding:1px 5px">✕</button>
                </span>
              `
                )
                .join('')}
            </div>
          </div>
          <div class="row-gap">
            <button class="btn btn-sm btn-ghost" id="btn-basket-clear" type="button">Limpiar</button>
            <button class="btn btn-sm btn-sage" id="btn-basket-enroll" type="button">Inscribir ${basket.length} en mi semestre ✓</button>
          </div>
        </div>
      </section>
    `
        : ''
    }

    <!-- Multi-Facet Search & Filters -->
    <section class="surface stack-md" style="margin-bottom:20px">
      <div class="catalog-search-row">
        <input
          class="input"
          id="cat-search-input"
          type="search"
          value="${esc(f.q)}"
          placeholder="Busca por nombre (ej. Cálculo, Algoritmos, Anatomía), ID de curso (004181) o departamento…"
          autocomplete="off"
        >
        <select class="select" id="cat-org-select" aria-label="Unidad Académica">
          <option value="">Todas las 68 unidades académicas</option>
          ${m.academic_orgs
            .map(
              (o) => `<option value="${esc(o.code)}" ${f.acad_org_code === o.code ? 'selected' : ''}>${esc(o.name)} (${f.open_only ? o.open_count : o.count})</option>`
            )
            .join('')}
        </select>
        <select class="select" id="cat-credits-select" aria-label="Créditos" style="max-width:150px">
          <option value="" ${f.credits_bucket === '' ? 'selected' : ''}>Créditos: todos</option>
          <option value="1" ${f.credits_bucket === '1' ? 'selected' : ''}>1 crédito</option>
          <option value="2" ${f.credits_bucket === '2' ? 'selected' : ''}>2 créditos</option>
          <option value="3" ${f.credits_bucket === '3' ? 'selected' : ''}>3 créditos</option>
          <option value="4+" ${f.credits_bucket === '4+' ? 'selected' : ''}>4+ créditos</option>
        </select>
      </div>

      <div class="row-between">
        <div class="row-gap">
          <button class="btn btn-xs ${f.career_code === '' ? 'btn-primary' : ''}" data-cat-career="" type="button">
            Todos (${(f.open_only ? m.open_courses : m.total_courses).toLocaleString('es-CO')})
          </button>
          ${m.careers
            .map(
              (c) => `
            <button class="btn btn-xs ${f.career_code === c.code ? 'btn-primary' : ''}" data-cat-career="${esc(c.code)}" type="button">
              ${esc(c.name)} (${(f.open_only ? c.open_count : c.count).toLocaleString('es-CO')})
            </button>
          `
            )
            .join('')}
        </div>

        <label class="toggle-chip">
          <input type="checkbox" id="cat-open-only" ${f.open_only ? 'checked' : ''}>
          <span>Solo asignaturas abiertas</span>
        </label>
      </div>

      ${
        !f.q && !f.acad_org_code
          ? `
        <div style="border-top:1px solid var(--border);padding-top:12px">
          <span class="text-xs muted" style="font-weight:600;text-transform:uppercase;letter-spacing:0.05em">Explorar por departamento frecuente</span>
          <div class="chips-row" style="margin:8px 0 0">
            ${FEATURED_ORGS.map((code) => m.academic_orgs.find((o) => o.code === code))
              .filter(Boolean)
              .map(
                (o) => `
              <button class="btn btn-xs" data-quick-org="${esc(o.code)}" type="button">
                <span class="status-dot" style="background:${colorForOrg(o.code)}"></span>
                ${esc(o.name.replace(/^Dpto\s+(de\s+)?/i, ''))}
                <span class="mono text-xs muted">${f.open_only ? o.open_count : o.count}</span>
              </button>
            `
              )
              .join('')}
          </div>
        </div>
      `
          : ''
      }
    </section>

    <div id="catalog-results-host">
      <div class="loading-shell" style="padding:36px"><div class="spinner"></div><p>Buscando en el catálogo PUJ…</p></div>
    </div>
  `;

  container.querySelector('#btn-cat-my-courses')?.addEventListener('click', () => app.navigate('materias'));

  container.querySelector('#btn-basket-clear')?.addEventListener('click', () => {
    state.catalogBasket = [];
    renderCatalogView(container, app);
  });

  container.querySelectorAll('[data-basket-rm]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.catalogBasket = (state.catalogBasket || []).filter((x) => x.id !== btn.dataset.basketRm);
      renderCatalogView(container, app);
    });
  });

  container.querySelector('#btn-basket-enroll')?.addEventListener('click', async () => {
    const ids = (state.catalogBasket || []).map((x) => x.id);
    if (!ids.length) return;
    try {
      const added = await api.enrollCatalogBatch(ids);
      state.catalogBasket = [];
      showToast(`¡${added.length} materia(s) de la Javeriana inscritas en tu semestre!`, 'success');
      await app.refreshAll();
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  const searchInput = container.querySelector('#cat-search-input');
  searchInput?.addEventListener('input', (e) => {
    state.catalogFilters.q = e.target.value;
    state.catalogFilters.page = 1;
    clearTimeout(searchDebounceTimer);
    searchDebounceTimer = setTimeout(() => {
      fetchAndPaintResults(container.querySelector('#catalog-results-host'), container, app);
    }, 170);
  });

  container.querySelector('#cat-org-select')?.addEventListener('change', (e) => {
    state.catalogFilters.acad_org_code = e.target.value;
    state.catalogFilters.page = 1;
    renderCatalogView(container, app);
  });

  container.querySelector('#cat-credits-select')?.addEventListener('change', (e) => {
    state.catalogFilters.credits_bucket = e.target.value;
    state.catalogFilters.page = 1;
    fetchAndPaintResults(container.querySelector('#catalog-results-host'), container, app);
  });

  container.querySelectorAll('[data-cat-career]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.catalogFilters.career_code = btn.dataset.catCareer;
      state.catalogFilters.page = 1;
      renderCatalogView(container, app);
    });
  });

  container.querySelector('#cat-open-only')?.addEventListener('change', (e) => {
    state.catalogFilters.open_only = e.target.checked;
    state.catalogFilters.page = 1;
    renderCatalogView(container, app);
  });

  container.querySelectorAll('[data-quick-org]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.catalogFilters.acad_org_code = btn.dataset.quickOrg;
      state.catalogFilters.page = 1;
      renderCatalogView(container, app);
    });
  });

  await fetchAndPaintResults(container.querySelector('#catalog-results-host'), container, app);
}

async function fetchAndPaintResults(host, rootContainer, app) {
  if (!host) return;
  const f = state.catalogFilters;
  const cr = creditsRangeFromBucket(f.credits_bucket);

  try {
    const res = await api.searchCatalog({
      q: f.q.trim(),
      career_code: f.career_code,
      acad_org_code: f.acad_org_code,
      open_only: f.open_only,
      min_credits: cr.min_credits,
      max_credits: cr.max_credits,
      page: f.page,
      page_size: 36,
    });
    state.catalogResults = res;
    paintResultsGrid(host, res, rootContainer, app);
  } catch (err) {
    host.innerHTML = `<div class="alert-banner alert-danger">${esc(err.message)}</div>`;
  }
}

function paintResultsGrid(host, res, rootContainer, app) {
  const basketIds = new Set((state.catalogBasket || []).map((x) => x.id));

  const paginationHtml = `
    <div class="row-between">
      <span class="text-sm muted">
        Mostrando <strong class="mono">${res.items.length}</strong> de <strong class="mono">${res.total_matches.toLocaleString('es-CO')}</strong> asignaturas · Página <span class="mono">${res.page} / ${res.total_pages}</span>
      </span>
      <div class="row-gap">
        <button class="btn btn-xs" data-cat-page="${res.page - 1}" ${res.page <= 1 ? 'disabled' : ''} type="button">← Anterior</button>
        <button class="btn btn-xs" data-cat-page="${res.page + 1}" ${res.page >= res.total_pages ? 'disabled' : ''} type="button">Siguiente →</button>
      </div>
    </div>
  `;

  if (!res.items.length) {
    host.innerHTML = `
      <div class="surface empty-state">
        <h3>Sin asignaturas coincidentes</h3>
        <p class="text-sm muted">Prueba buscando con menos palabras o desactiva «Solo asignaturas abiertas» para ver también las cerradas.</p>
        <button class="btn btn-sm" id="btn-cat-reset-filters" type="button">Restablecer filtros</button>
      </div>
    `;
    host.querySelector('#btn-cat-reset-filters')?.addEventListener('click', () => {
      state.catalogFilters = { q: '', career_code: '', acad_org_code: '', open_only: false, credits_bucket: '', page: 1 };
      renderCatalogView(rootContainer, app);
    });
    return;
  }

  host.innerHTML = `
    <div class="stack-md">
      ${paginationHtml}
      <div class="catalog-grid">
        ${res.items
          .map((item) => {
            const color = colorForOrg(item.acad_org_code);
            const inBasket = basketIds.has(item.id);
            return `
              <article class="catalog-card">
                <div class="course-card-band" style="background:${color}"></div>
                <div class="catalog-card-body">
                  <div class="row-between">
                    <span class="mono text-xs muted">ID ${esc(item.course_id)} · Cat. ${esc(item.catalog_nbr)}</span>
                    <div class="row-gap" style="gap:5px">
                      <span class="mono tag tag-accent">${item.credits} cr.</span>
                      <span class="tag ${item.is_open ? 'tag-sage' : ''}">${item.is_open ? 'Abierta' : 'Cerrada'}</span>
                    </div>
                  </div>
                  <h3 style="font-size:0.98rem;line-height:1.3;margin-top:2px">${esc(item.name)}</h3>
                  <div class="text-xs muted">${esc(item.acad_org)} · ${esc(item.career)}</div>
                  <div class="row-between" style="margin-top:auto;padding-top:10px;border-top:1px solid var(--border)">
                    ${
                      item.already_enrolled
                        ? `<span class="tag tag-sage">✓ Inscrita en semestre</span>
                           <button class="btn btn-xs btn-ghost" data-cat-go-courses type="button">Ver →</button>`
                        : `<button class="btn btn-xs ${inBasket ? 'btn-sage' : ''}" data-cat-basket="${esc(item.id)}" type="button">${inBasket ? '✓ En planeador' : '+ Planear'}</button>
                           <button class="btn btn-xs btn-primary" data-cat-enroll="${esc(item.id)}" type="button">+ Inscribir</button>`
                    }
                  </div>
                </div>
              </article>
            `;
          })
          .join('')}
      </div>
      ${paginationHtml}
    </div>
  `;

  host.querySelectorAll('[data-cat-page]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const p = Number(btn.dataset.catPage);
      if (p < 1 || p > res.total_pages) return;
      state.catalogFilters.page = p;
      fetchAndPaintResults(host, rootContainer, app);
      window.scrollTo({ top: 0, behavior: 'smooth' });
    });
  });

  host.querySelectorAll('[data-cat-go-courses]').forEach((btn) => {
    btn.addEventListener('click', () => app.navigate('materias'));
  });

  host.querySelectorAll('[data-cat-basket]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.catBasket;
      const item = res.items.find((x) => x.id === id);
      if (!item) return;
      const exists = (state.catalogBasket || []).some((x) => x.id === id);
      if (exists) {
        state.catalogBasket = state.catalogBasket.filter((x) => x.id !== id);
      } else {
        state.catalogBasket = [
          ...(state.catalogBasket || []),
          { id: item.id, name: item.name, course_id: item.course_id, credits: item.credits, acad_org: item.acad_org },
        ];
      }
      renderCatalogView(rootContainer, app);
    });
  });

  host.querySelectorAll('[data-cat-enroll]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const id = btn.dataset.catEnroll;
      try {
        const enrolled = await api.enrollCatalogCourse({ catalog_id: id });
        state.catalogBasket = (state.catalogBasket || []).filter((x) => x.id !== id);
        showToast(`Materia inscrita: ${enrolled.name} (${enrolled.credits} cr.)`, 'success');
        await app.refreshAll();
      } catch (err) {
        showToast(err.message, 'error');
      }
    });
  });
}
