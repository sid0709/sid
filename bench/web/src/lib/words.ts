// The words of the Run bar. The rest of the page's words are the canvas's (`design/i18n.js`).

import type { Lang, Need, RunState } from './types.ts';

const EN = {
  tasks: 'Tasks', all: 'all', parallel: 'At once', driving: 'Driving model', judge: 'Judge model', judgedBy: 'Judged by',
  run: (count: string) => (count ? `Run ${count} ${count === '1' ? 'task' : 'tasks'}` : 'Run all tasks'),
  running: 'Running…', stop: 'Stop', resume: 'Continue', details: 'Tasks', fetching: 'Downloading…',
  fetch: (size: string) => `Get data (${size})`, copy: 'Copy', copied: 'Copied',
  offline: 'The engine is not running, so nothing can be run. The published scores below are unaffected. Start the app with `npm run dev`.',
  confirm: (name: string, count: string) => `Run ${count || 'all'} tasks of ${name}? The model calls are paid.`,
  states: { running: 'Running', done: 'Done', failed: 'Failed', stopped: 'Stopped' } as Record<RunState, string>,
  scored: (done: number, all: number) => `${done} of ${all} scored`,
  progress: (done: number, planned: number | null, busy: number) =>
    `${done} of ${planned ?? 'all'} done${busy > 0 ? `, ${busy} in progress` : ''}`,
  failures: (count: number) => `${count} failed`,
  adjusted: (count: number) => `${count} reworded`,
  corrected: (count: number) => `${count} verdict${count === 1 ? '' : 's'} corrected`,
  ignored: (count: number) => `${count} not counted`,
  rerun: (count: number) => `${count} run again`,
  wasReworded: 'Task reworded', wasCorrected: 'Verdict corrected', wasIgnored: 'Not counted', wasRerun: 'Run again',
  noRuns: 'No Sid runs of this benchmark yet. Start with one task to check the setup.',
  kept: (folder: string) => `Scores are kept in ${folder}.`,
  log: 'Log', task: 'Task', score: 'Score', seconds: 'Seconds', cost: 'Cost', steps: 'Steps', ended: 'Ended', close: 'Close',
  waiting: 'No task has ended yet.',
  needs: {} as Record<string, string>,
};

const KO: typeof EN = {
  tasks: '과제 수', all: '전체', parallel: '동시 실행', driving: '구동 모델', judge: '채점 모델', judgedBy: '채점',
  run: (count) => (count ? `과제 ${count}개 실행` : '전체 실행'),
  running: '실행 중…', stop: '중지', resume: '이어서', details: '과제별 보기', fetching: '내려받는 중…',
  fetch: (size) => `데이터 받기 (${size})`, copy: '복사', copied: '복사됨',
  offline: '엔진이 꺼져 있어 실행할 수 없습니다. 아래 공개 점수는 그대로 볼 수 있습니다. `npm run dev`로 앱을 시작하세요.',
  confirm: (name, count) => `${name} 과제 ${count || '전체'}개를 실행할까요? 모델 호출은 유료입니다.`,
  states: { running: '실행 중', done: '완료', failed: '실패', stopped: '중지됨' },
  scored: (done, all) => `${all}개 중 ${done}개 채점`,
  progress: (done, planned, busy) => `${planned ?? '전체'} 중 ${done}개 완료${busy > 0 ? `, ${busy}개 진행 중` : ''}`,
  failures: (count) => `${count}개 오류`,
  adjusted: (count) => `${count}개 과제 수정`,
  corrected: (count) => `${count}개 판정 정정`,
  ignored: (count) => `${count}개 점수 제외`,
  rerun: (count) => `${count}개 다시 실행`,
  wasReworded: '과제 수정', wasCorrected: '판정 정정', wasIgnored: '점수 제외', wasRerun: '다시 실행',
  noRuns: '이 벤치마크의 Sid 실행이 아직 없습니다. 먼저 과제 1개로 설정을 확인하세요.',
  kept: (folder) => `점수는 ${folder}에 저장됩니다.`,
  log: '로그', task: '과제', score: '점수', seconds: '초', cost: '비용', steps: '단계', ended: '종료 사유', close: '닫기',
  waiting: '아직 끝난 과제가 없습니다.',
  needs: {
    sid: 'Sid가 빌드되지 않았습니다.',
    'sid-old': '빌드된 Sid에 벤치 모드가 없습니다. 다시 빌드하세요.',
    'key:OPENROUTER_API_KEY': 'OpenRouter 키가 Sid에 없습니다. Sid 설정에 저장해 주세요.',
    'key:OPENAI_API_KEY': 'OpenAI 키가 Sid에 없습니다. Sid 설정에 저장해 주세요.',
    'key:GOOGLE_API_KEY': 'GOOGLE_API_KEY가 없습니다. keys.env에 넣어 주세요.',
    deps: '벤치마크의 Python 패키지가 설치되지 않았습니다.',
    pyarrow: 'Python 패키지 pyarrow가 설치되지 않았습니다.',
    gated: '접근 제한 데이터입니다. Hugging Face에서 약관에 동의한 뒤 keys.env에 HF_TOKEN을 넣어 주세요.',
    data: '데이터를 아직 내려받지 않았습니다.',
  },
};

export const RUN_WORDS: Record<Lang, typeof EN> = { en: EN, ko: KO };

export const needWords = (need: Need, lang: Lang): string => RUN_WORDS[lang].needs[need.id] ?? need.what;
