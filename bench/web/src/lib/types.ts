export type Lang = 'en' | 'ko';

export type Row = {
  id: string;
  model: string;
  harness: string;
  score: number;
  provider: string;
  cost?: number;
  minutes?: number;
  date?: string;
  setting?: string;
  org?: string;
  sid?: boolean;
  rank?: number | null;
  partial?: [number, number];
  unranked?: boolean;
  selfReported?: boolean;
  note?: string;
  // Its place among the runs added by hand, which may be taken off again.
  added?: number;
  [extra: string]: unknown;
};

export type Board = {
  id: string;
  family: string;
  label: string;
  icon: string;
  tasks?: number;
  updated: string;
  metric: string;
  source: string;
  about: string;
  warning?: string;
  publisher?: string;
  sid?: boolean;
  lower?: boolean;
  unranked?: boolean;
  extras?: [string, string][];
  ko?: { label?: string; metric?: string; about?: string; warning?: string; extras?: Record<string, string> };
  rows: Row[];
};

export type Guide = { what: string; measured: string; task: string; answer: string };
export type Family = { ko: string; source: string; made_up?: boolean; en: Guide; ko_text: Guide };

// What is kept of a run's `results.json`: never its tasks, answers or errors.
export type Summary = {
  name?: string;
  when?: string;
  driving?: string;
  app?: string;
  harness?: string;
  tasks?: number;
  scored?: number;
  score?: number | null;
  whole?: number;
  cost?: number;
  cost_per_task?: number;
  median_seconds?: number;
  total?: number;
  // Tasks reworded for the day, scores a person changed, tasks left unscored by a person's ruling, and results of a later
  // try than the run's own.
  adjusted?: number;
  corrected?: number;
  ignored?: number;
  rerun?: number;
};

export type Data = { checked: string; boards: Board[]; families: Record<string, Family>; runs?: Summary[] };

export type Need = { id: string; what: string; fix: string };
export type Words = Partial<Record<Lang, string>>;

export type Suite = {
  id: string;
  board: string;
  name: string;
  judge: string;
  model: string;
  note: Words;
  source: string;
  size: string;
  data: boolean;
  fetching: string;
  needs: Need[];
};

export type RunState = 'running' | 'done' | 'failed' | 'stopped';

export type EngineRun = {
  id: string;
  suite: string;
  board: string;
  name: string;
  state: RunState;
  started: string;
  official: boolean;
  judge: string;
  note: Words;
  settings: { driving?: string; tasks?: number | null; parallel?: number };
  summary: Summary;
  progress: { done: number; started: number; planned: number | null };
  failed: number;
  problem: string;
};

export type TaskResult = {
  task_id: string;
  score?: number;
  seconds?: number;
  cost?: number;
  steps?: number;
  cut?: string;
  error?: string;
  adjusted?: Words[];
  corrected?: boolean;
  ignored?: boolean;
  rerun?: Words;
  judged?: number;
  why?: Words;
};

export type RunDetail = EngineRun & { results: TaskResult[]; log: string[] };

export type EngineState = { suites: Record<string, Suite>; blocked: Record<string, Words>; runs: EngineRun[]; out: string };
