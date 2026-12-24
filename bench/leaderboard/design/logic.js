// The artboard's state and everything its template reads. `DATA`, `model.js`, `i18n.js` and `row.js` stand before this.

const ICONS = {
  globe: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
  compass: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M15.5 8.5l-2 5-5 2 2-5z',
  cursor: 'M6 4l13 7-6 1.600L10 19z',
  map: 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14',
  home: 'M4 11l8-7 8 7v9H4zM10 20v-6h4v6',
  window: 'M3 5h18v14H3zM3 9h18M6 7h.5M9 7h.5',
  route: 'M6 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4M18 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4M8 17h7a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h7',
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14M16 16l5 5',
  layers: 'M12 4l9 5-9 5-9-5zM4 14l8 5 8-5',
  hand: 'M8 12V5a1.500 1.500 0 0 1 3 0v5M11 10V4a1.500 1.500 0 0 1 3 0v7M14 10V6a1.500 1.500 0 0 1 3 0v8c0 4-2 7-6 7s-5-2-7-7c-1-2 1-3 2-2l2 2',
  key: 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8M11 12l9-9M16 7l3 3',
  bag: 'M5 8h14l-1 12H6zM9 8V6a3 3 0 0 1 6 0v2',
  shield: 'M12 3L5 6v6c0 5 3 8 7 9 4-1 7-4 7-9V6zM9 12l2 2 4-4',
  lock: 'M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3',
};
const PAGE = 24;
const STORE = 'sid-bench-runs';
const LANG = 'sid-bench-lang';
const percent = (value) => `${Math.round(value * 1000) / 10}%`;

// A board's words in one language.
function boardWords(board, lang) {
  const other = lang === 'ko' ? board.ko || {} : {};
  const extras = Object.fromEntries((board.extras || []).map(([key, label]) => [key, (other.extras || {})[key] || label]));
  return {
    label: other.label || board.label, metric: other.metric || board.metric,
    about: other.about || board.about, warning: other.warning || board.warning || '', extras,
  };
}

class Component extends DCLogic {
  state = {
    board: DATA.boards[0].id, query: '', sort: 'best', view: 'table', provider: 'all', limit: PAGE, mapCards: true,
    mapTable: false, theme: 'auto', lang: 'en', menu: false, guide: true, picked: [], open: null, comparing: false,
    hover: null, runs: [], message: '',
  };

  componentDidMount() {
    try {
      const runs = JSON.parse(localStorage.getItem(STORE) || '[]');
      const lang = localStorage.getItem(LANG);
      this.setState({ runs: Array.isArray(runs) ? runs : [], lang: lang === 'ko' ? 'ko' : 'en' });
    } catch (error) { /* A page that may keep nothing still works; the runs are added again. */ }
  }

  keep(key, value) {
    try { localStorage.setItem(key, value); } catch (error) { /* As above. */ }
  }

  keepRuns(runs) {
    this.setState({ runs });
    this.keep(STORE, JSON.stringify(runs));
  }

  speak(lang) {
    this.setState({ lang });
    this.keep(LANG, lang);
  }

  addRun(event) {
    const file = event.target.files && event.target.files[0];
    if (!file) return;
    event.target.value = '';
    const text = () => TEXT[this.state.lang];
    file.text().then((body) => {
      const run = JSON.parse(body);
      if (typeof run.score !== 'number') throw new Error(text().noScore);
      const when = new Date(file.lastModified || Date.now()).toISOString().slice(0, 10);
      this.keepRuns([...this.state.runs, summary(run, file.name, when)]);
      this.setState({ board: DATA.boards.find((board) => board.sid).id, provider: 'all', query: '', message: '' });
    }).catch((error) => this.setState({ message: text().notAdded(file.name, error.message) }));
  }

  go(board) {
    this.setState({ board, provider: 'all', limit: PAGE, picked: [], open: null, comparing: false, hover: null, menu: false, message: '' });
  }

  pick(id) {
    const picked = this.state.picked.includes(id)
      ? this.state.picked.filter((one) => one !== id)
      : [...this.state.picked, id].slice(-4);
    this.setState({ picked });
  }

  rows(board) {
    if (!board.sid) return board.rows;
    const baked = DATA.runs.map((run, at) => sidRow(run, board.tasks, `baked${at}`));
    const added = this.state.runs.map((run, at) => ({ ...sidRow(run, board.tasks, at), added: at }));
    return [...board.rows, ...baked, ...added];
  }

  chart(views, text) {
    const plot = plotted(views.map((view) => view.row));
    if (!plot) return { points: [], gridlines: [], ticks: [], tip: '' };
    const of = new Map(views.map((view) => [view.row.id, view]));
    const lit = of.get(this.state.hover);
    return {
      points: plot.points.map(({ row, x, y }) => {
        const view = of.get(row.id);
        return {
          cls: `dot${row.sid ? ' mine' : ''}${this.state.hover === row.id ? ' lit' : ''}`,
          left: percent(x), top: percent(y), label: `${view.name}: ${row.score}, ${view.cost}`,
          enter: view.enter, open: view.open,
        };
      }),
      gridlines: plot.yTicks.map((tick) => ({ top: percent(tick.y), label: String(tick.at) })),
      ticks: plot.xTicks.map((tick) => ({ left: percent(tick.x), label: money(tick.at) })),
      tip: lit ? [lit.name, lit.setting, `${lit.unit} ${lit.score}`, lit.cost, lit.row.minutes && `${lit.row.minutes} ${text.min}`]
        .filter(Boolean).join(' · ') : text.tip,
    };
  }

  renderVals() {
    const state = this.state;
    const { lang } = state;
    const text = TEXT[lang];
    const found = DATA.boards.find((one) => one.id === state.board);
    const board = { ...found, words: boardWords(found, lang) };
    const lower = Boolean(board.lower);
    const all = ranked(this.rows(board), { lower, unranked: board.unranked });
    const act = {
      open: (id) => this.setState({ open: id, comparing: false }),
      pick: (id) => this.pick(id),
      hover: (id) => this.setState({ hover: id }),
    };
    const view = (row) => ({ ...rowView(row, board, text, lang, state.picked, state.hover, act), row });
    const views = shown(all, { query: state.query, sort: state.sort, provider: state.provider, lower }).map(view);
    const map = this.chart(views, text);
    const mapOn = state.view === 'cards' ? state.mapCards : state.mapTable;
    const showMap = mapOn && map.points.length > 0;
    const picked = state.picked.map((id) => all.find((row) => row.id === id)).filter(Boolean).map(view);
    const open = state.open ? all.find((row) => row.id === state.open) : null;
    const families = [...new Set(DATA.boards.map((one) => one.family))];
    const family = DATA.families[board.family];
    const variants = DATA.boards.filter((one) => one.family === board.family);
    const makers = Object.keys(MAKERS).filter((maker) => maker !== 'sid' && board.rows.some((row) => row.provider === maker));
    const familyName = (name) => (lang === 'ko' ? DATA.families[name].ko : name);
    const chip = (on) => (on ? 'chip on' : 'chip');
    const toggle = (on) => (on ? 'on' : '');

    return {
      t: text,
      appCls: `app ${state.theme} lang-${lang}`,
      toggleTheme: () => {
        const dark = state.theme === 'auto' ? matchMedia('(prefers-color-scheme: dark)').matches : state.theme === 'dark';
        this.setState({ theme: dark ? 'light' : 'dark' });
      },
      english: () => this.speak('en'), korean: () => this.speak('ko'),
      enOn: lang === 'en', koOn: lang === 'ko', enCls: toggle(lang === 'en'), koCls: toggle(lang === 'ko'),
      query: state.query,
      onQuery: (event) => this.setState({ query: event.target.value, limit: PAGE }),
      menuOpen: state.menu,
      sortLabel: text.sorts[state.sort],
      toggleMenu: () => this.setState({ menu: !state.menu }),
      closeMenu: () => this.setState({ menu: false }),
      menuKey: (event) => { if (event.key === 'Escape') this.setState({ menu: false }); },
      sorts: Object.entries(text.sorts).map(([key, label]) => ({
        label, on: key === state.sort, cls: key === state.sort ? 'option on' : 'option', mark: key === state.sort ? '✓' : '',
        pick: () => this.setState({ sort: key, menu: false }),
      })),
      onFile: (event) => this.addRun(event),
      families: families.map((name) => {
        const first = DATA.boards.find((one) => one.family === name);
        const on = name === board.family;
        return { name: familyName(name), icon: ICONS[first.icon], on, cls: on ? 'family on' : 'family', pick: () => this.go(first.id) };
      }),
      title: familyName(board.family),
      about: [board.tasks && `${board.tasks} ${text.tasks}`, `${text.updated} ${board.updated}`, `${all.length} ${text.rows}`]
        .filter(Boolean).join(' · ') + `. ${board.words.about}`,
      publisher: board.publisher ? `${text.vendor}: ${board.publisher}` : '',
      warning: board.words.warning,
      message: state.message,
      guideOn: state.guide,
      guideLabel: state.guide ? text.hideGuide : text.showGuide,
      toggleGuide: () => this.setState({ guide: !state.guide }),
      guide: lang === 'ko' ? family.ko_text : family.en,
      exampleKind: family.made_up ? text.madeUp : text.public,
      exampleCls: family.made_up ? 'tag made' : 'tag',
      exampleSource: family.source,
      hasVariants: variants.length > 1,
      variants: variants.map((one) => ({ name: boardWords(one, lang).label, on: one.id === board.id, cls: chip(one.id === board.id), pick: () => this.go(one.id) })),
      hasMakers: makers.length > 2,
      makers: ['all', ...makers].map((maker) => ({
        name: maker === 'all' ? text.allMakers : MAKERS[maker] || text.others, on: state.provider === maker,
        cls: chip(state.provider === maker), pick: () => this.setState({ provider: maker, limit: PAGE }),
      })),
      isCards: state.view === 'cards' && views.length > 0,
      isTable: state.view === 'table' && views.length > 0,
      empty: views.length === 0,
      cardsOn: state.view === 'cards', tableOn: state.view === 'table',
      cardsCls: toggle(state.view === 'cards'), tableCls: toggle(state.view === 'table'),
      showCards: () => this.setState({ view: 'cards' }),
      showTable: () => this.setState({ view: 'table' }),
      canMap: map.points.length > 0,
      mapOn,
      mapLabel: mapOn ? text.hideMap : text.showMap,
      toggleMap: () => this.setState(state.view === 'cards' ? { mapCards: !state.mapCards } : { mapTable: !state.mapTable }),
      layoutCls: `layout ${state.view}${showMap ? ' mapped' : ''}`,
      showMap,
      points: map.points, gridlines: map.gridlines, ticks: map.ticks, tip: map.tip,
      cards: views.slice(0, state.limit),
      rows: views,
      metric: board.words.metric,
      invite: Boolean(board.sid) && !state.query && !all.some((row) => row.sid),
      hasMore: views.length > state.limit,
      moreLabel: text.more(Math.max(0, views.length - state.limit)),
      showMore: () => this.setState({ limit: state.limit + PAGE }),
      hasTray: picked.length > 0 && !state.comparing,
      trayLabel: text.picked(picked.length),
      compare: () => this.setState({ comparing: true, open: null }),
      clearPicked: () => this.setState({ picked: [], comparing: false }),
      sheet: Boolean(open) || (state.comparing && picked.length > 0),
      sheetTitle: `${open ? '' : `${text.compareOn} `}${familyName(board.family)} · ${board.words.label}`,
      sheetCards: open ? [view(open)] : state.comparing ? picked : [],
      sheetCls: open ? 'sheet narrow' : 'sheet',
      canRemove: Boolean(open && open.added !== undefined),
      removeRun: () => {
        this.keepRuns(state.runs.filter((run, at) => at !== open.added));
        this.setState({ open: null });
      },
      close: () => this.setState({ open: null, comparing: false }),
      source: board.source,
      sheetSource: (open && open.source) || board.source,
      checked: DATA.checked,
    };
  }
}
