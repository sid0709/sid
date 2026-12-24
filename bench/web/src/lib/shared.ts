// The canvas's own code, with types. `scripts/sync.py` makes the module from `../leaderboard`.

// @ts-ignore: the module is made before the app is built and has no types of its own.
import * as canvas from '../generated/leaderboard.js';
import type { Board, Lang, Row, Summary } from './types.ts';

type BoardWords = { label: string; metric: string; about: string; warning: string; extras: Record<string, string> };

export type RowView = {
  id: string; added?: number; score: number; name: string; model: string; harness: string; modelCls: string;
  harnessCls: string; dotCls: string; maker: string; org: string; setting: string; settingCell: string; cls: string;
  rowCls: string; coverCls: string; pickCls: string; pickMark: string; pickLabel: string; picked: boolean; badge: string;
  rankText: string; rankCell: string; scoreText: string; width: string; lowerCls: string; unit: string; label: string;
  cost: string; costTail: string; time: string; hasPrice: boolean; when: string; perfect: string; facts: string;
  note: string; costCell: string; minutesCell: string; dateCell: string; detail: string;
  selfChip: string; testChip: string; source: string;
  open: () => void; toggle: () => void; enter: () => void;
};

// The words of `design/i18n.js`, in one language.
export type Text = Record<string, any>;

export type Plot = {
  xTicks: { at: number; x: number }[];
  yTicks: { at: number; y: number }[];
  points: { row: Row; x: number; y: number }[];
};

export const TEXT: Record<Lang, Text> = canvas.TEXT;
export const MAKERS: Record<string, string> = canvas.MAKERS;
export const ICONS: Record<string, string> = canvas.ICONS;
export const PAGE: number = canvas.PAGE;
export const STORE: string = canvas.STORE;
export const LANG: string = canvas.LANG;
export const percent: (value: number) => string = canvas.percent;
export const money: (cost: number | undefined) => string = canvas.money;
export const summary: (run: Summary, name: string, when: string) => Summary = canvas.summary;
export const sidRow: (run: Summary, tasks: number | undefined, at: string | number) => Row = canvas.sidRow;
export const ranked: (rows: Row[], how: { lower?: boolean; unranked?: boolean }) => Row[] = canvas.ranked;
export const shown: (rows: Row[], how: { query?: string; sort?: string; provider?: string; lower?: boolean }) => Row[] = canvas.shown;
export const plotted: (rows: Row[]) => Plot | null = canvas.plotted;
export const boardWords: (board: Board, lang: Lang) => BoardWords = canvas.boardWords;
export const rowView: (
  row: Row, board: Board & { words: BoardWords }, text: Text, lang: Lang, picked: string[], hover: string | null,
  act: { open: (id: string) => void; pick: (id: string) => void; hover: (id: string) => void },
) => RowView = canvas.rowView;
