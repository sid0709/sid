// What the page shows, from its state: the canvas component's `renderVals` (`../leaderboard/design/logic.js`), line for
// line, so that the app behaves as the artifact does. No React here.

import { storedRows } from './rows.ts';
import {
  boardWords, ICONS, MAKERS, money, PAGE, percent, plotted, ranked, rowView, shown, sidRow, STORE, summary, TEXT, LANG,
  type RowView, type Text,
} from './shared.ts';
import type { Board, Data, EngineRun, Lang, Row, Summary } from './types.ts';

export type State = {
  board: string; query: string; sort: string; view: 'table' | 'cards'; provider: string; limit: number; mapCards: boolean;
  mapTable: boolean; theme: 'auto' | 'light' | 'dark'; lang: Lang; menu: boolean; guide: boolean; picked: string[];
  open: string | null; comparing: boolean; hover: string | null; runs: Summary[]; message: string;
};

export function start(data: Data): State {
  return {
    board: data.boards[0].id, query: '', sort: 'best', view: 'table', provider: 'all', limit: PAGE, mapCards: true,
    mapTable: false, theme: 'auto', lang: 'en', menu: false, guide: true, picked: [], open: null, comparing: false,
    hover: null, runs: [], message: '',
  };
}

export type Patch = (patch: Partial<State>) => void;

// What the browser keeps of the page: the runs added by hand and the language.
export function keep(key: string, value: string) {
  try { localStorage.setItem(key, value); } catch { /* A page that may keep nothing still works; the runs are added again. */ }
}

export function kept(): Partial<State> {
  try {
    const runs = JSON.parse(localStorage.getItem(STORE) || '[]');
    const lang = localStorage.getItem(LANG);
    return { runs: Array.isArray(runs) ? runs : [], lang: lang === 'ko' ? 'ko' : 'en' };
  } catch {
    return {};
  }
}

export function viewModel(data: Data, state: State, set: Patch, engineRuns: EngineRun[] = []) {
  const { lang } = state;
  const text: Text = TEXT[lang];
  const found = data.boards.find((one) => one.id === state.board) ?? data.boards[0];
  const board = { ...found, words: boardWords(found, lang) };
  const lower = Boolean(board.lower);

  const go = (id: string) => set({ board: id, provider: 'all', limit: PAGE, picked: [], open: null, comparing: false, hover: null, menu: false, message: '' });
  const pick = (id: string) => set({
    picked: state.picked.includes(id) ? state.picked.filter((one) => one !== id) : [...state.picked, id].slice(-4),
  });
  const keepRuns = (runs: Summary[]) => {
    set({ runs });
    keep(STORE, JSON.stringify(runs));
  };
  const speak = (next: Lang) => {
    set({ lang: next });
    keep(LANG, next);
  };
  const addRun = (event: { target: { files: ArrayLike<File> | null; value: string } }) => {
    const file = event.target.files?.[0];
    if (!file) return;
    event.target.value = '';
    file.text().then((body) => {
      const run = JSON.parse(body);
      if (typeof run.score !== 'number') throw new Error(text.noScore);
      const when = new Date(file.lastModified || Date.now()).toISOString().slice(0, 10);
      keepRuns([...state.runs, summary(run, file.name, when)]);
      set({ board: data.boards.find((one) => one.sid)!.id, provider: 'all', query: '', message: '' });
    }).catch((error) => set({ message: text.notAdded(file.name, error.message) }));
  };

  const rows = (of: Board): Row[] => {
    const stored = storedRows(engineRuns, of, lang);
    if (!of.sid) return [...of.rows, ...stored];
    const baked = (data.runs ?? []).map((run, at) => sidRow(run, of.tasks, `baked${at}`));
    const added = state.runs.map((run, at) => ({ ...sidRow(run, of.tasks, at), added: at }));
    return [...of.rows, ...baked, ...added, ...stored];
  };

  const all = ranked(rows(board), { lower, unranked: board.unranked });
  const act = {
    open: (id: string) => set({ open: id, comparing: false }),
    pick,
    hover: (id: string) => set({ hover: id }),
  };
  const view = (row: Row): RowView & { row: Row } => ({ ...rowView(row, board, text, lang, state.picked, state.hover, act), row });
  const views = shown(all, { query: state.query, sort: state.sort, provider: state.provider, lower }).map(view);

  const plot = plotted(views.map((one) => one.row));
  const of = new Map(views.map((one) => [one.row.id, one]));
  const lit = state.hover ? of.get(state.hover) : undefined;
  const points = (plot?.points ?? []).map(({ row, x, y }) => {
    const one = of.get(row.id)!;
    return {
      id: row.id, cls: `dot${row.sid ? ' mine' : ''}${state.hover === row.id ? ' lit' : ''}`, left: percent(x), top: percent(y),
      label: `${one.name}: ${row.score}, ${one.cost}`, enter: one.enter, open: one.open,
    };
  });
  const tip = !plot ? '' : lit
    ? [lit.name, lit.setting, `${lit.unit} ${lit.score}`, lit.cost, lit.row.minutes && `${lit.row.minutes} ${text.min}`].filter(Boolean).join(' · ')
    : text.tip;

  const mapOn = state.view === 'cards' ? state.mapCards : state.mapTable;
  const showMap = mapOn && points.length > 0;
  const picked = state.picked.map((id) => all.find((row) => row.id === id)).filter((row): row is Row => Boolean(row)).map(view);
  const open = state.open ? all.find((row) => row.id === state.open) : undefined;
  const families = [...new Set(data.boards.map((one) => one.family))];
  const family = data.families[board.family];
  const variants = data.boards.filter((one) => one.family === board.family);
  const makers = Object.keys(MAKERS).filter((maker) => maker !== 'sid' && board.rows.some((row) => row.provider === maker));
  const familyName = (name: string) => (lang === 'ko' ? data.families[name].ko : name);
  const chip = (on: boolean) => (on ? 'chip on' : 'chip');
  const toggle = (on: boolean) => (on ? 'on' : '');

  return {
    t: text,
    lang,
    familyKey: board.family,
    boardId: board.id,
    appCls: `app ${state.theme} lang-${lang}`,
    toggleTheme: () => {
      const dark = state.theme === 'auto' ? matchMedia('(prefers-color-scheme: dark)').matches : state.theme === 'dark';
      set({ theme: dark ? 'light' : 'dark' });
    },
    english: () => speak('en'),
    korean: () => speak('ko'),
    enOn: lang === 'en', koOn: lang === 'ko', enCls: toggle(lang === 'en'), koCls: toggle(lang === 'ko'),
    query: state.query,
    onQuery: (value: string) => set({ query: value, limit: PAGE }),
    menuOpen: state.menu,
    sortLabel: text.sorts[state.sort] as string,
    toggleMenu: () => set({ menu: !state.menu }),
    closeMenu: () => set({ menu: false }),
    sorts: Object.entries(text.sorts as Record<string, string>).map(([key, label]) => ({
      key, label, on: key === state.sort, cls: key === state.sort ? 'option on' : 'option', mark: key === state.sort ? '✓' : '',
      pick: () => set({ sort: key, menu: false }),
    })),
    addRun,
    families: families.map((name) => {
      const first = data.boards.find((one) => one.family === name)!;
      const on = name === board.family;
      return { key: name, name: familyName(name), icon: ICONS[first.icon], on, cls: on ? 'family on' : 'family', pick: () => go(first.id) };
    }),
    title: familyName(board.family),
    about: [board.tasks && `${board.tasks} ${text.tasks}`, `${text.updated} ${board.updated}`, `${all.length} ${text.rows}`]
      .filter(Boolean).join(' · ') + `. ${board.words.about}`,
    publisher: board.publisher ? `${text.vendor}: ${board.publisher}` : '',
    warning: board.words.warning,
    message: state.message,
    guideOn: state.guide,
    guideLabel: (state.guide ? text.hideGuide : text.showGuide) as string,
    toggleGuide: () => set({ guide: !state.guide }),
    guide: lang === 'ko' ? family.ko_text : family.en,
    exampleKind: (family.made_up ? text.madeUp : text.public) as string,
    exampleCls: family.made_up ? 'tag made' : 'tag',
    exampleSource: family.source,
    hasVariants: variants.length > 1,
    variants: variants.map((one) => ({
      key: one.id, name: boardWords(one, lang).label, on: one.id === board.id, cls: chip(one.id === board.id), pick: () => go(one.id),
    })),
    hasMakers: makers.length > 2,
    makers: ['all', ...makers].map((maker) => ({
      key: maker, name: (maker === 'all' ? text.allMakers : MAKERS[maker] || text.others) as string, on: state.provider === maker,
      cls: chip(state.provider === maker), pick: () => set({ provider: maker, limit: PAGE }),
    })),
    isCards: state.view === 'cards' && views.length > 0,
    isTable: state.view === 'table' && views.length > 0,
    empty: views.length === 0,
    cardsOn: state.view === 'cards', tableOn: state.view === 'table',
    cardsCls: toggle(state.view === 'cards'), tableCls: toggle(state.view === 'table'),
    showCards: () => set({ view: 'cards' }),
    showTable: () => set({ view: 'table' }),
    canMap: points.length > 0,
    mapOn,
    mapLabel: (mapOn ? text.hideMap : text.showMap) as string,
    toggleMap: () => set(state.view === 'cards' ? { mapCards: !state.mapCards } : { mapTable: !state.mapTable }),
    layoutCls: `layout ${state.view}${showMap ? ' mapped' : ''}`,
    showMap,
    points,
    gridlines: (plot?.yTicks ?? []).map((tick) => ({ top: percent(tick.y), label: String(tick.at) })),
    ticks: (plot?.xTicks ?? []).map((tick) => ({ left: percent(tick.x), label: money(tick.at) })),
    tip,
    cards: views.slice(0, state.limit),
    rows: views,
    metric: board.words.metric,
    invite: Boolean(board.sid) && !state.query && !all.some((row) => row.sid),
    hasMore: views.length > state.limit,
    moreLabel: text.more(Math.max(0, views.length - state.limit)) as string,
    showMore: () => set({ limit: state.limit + PAGE }),
    hasTray: picked.length > 0 && !state.comparing,
    trayLabel: text.picked(picked.length) as string,
    compare: () => set({ comparing: true, open: null }),
    clearPicked: () => set({ picked: [], comparing: false }),
    sheet: Boolean(open) || (state.comparing && picked.length > 0),
    sheetTitle: `${open ? '' : `${text.compareOn} `}${familyName(board.family)} · ${board.words.label}`,
    sheetCards: open ? [view(open)] : state.comparing ? picked : [],
    sheetCls: open ? 'sheet narrow' : 'sheet',
    canRemove: Boolean(open && open.added !== undefined),
    removeRun: () => {
      keepRuns(state.runs.filter((_, at) => at !== open?.added));
      set({ open: null });
    },
    close: () => set({ open: null, comparing: false }),
    source: board.source,
    checked: data.checked,
  };
}

export type View = ReturnType<typeof viewModel>;
