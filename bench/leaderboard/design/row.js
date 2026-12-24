// One row of a board as the template reads it, on a card, in the table and in a sheet.

const MAKERS = {
  openai: 'OpenAI', anthropic: 'Anthropic', google: 'Google', deepseek: 'DeepSeek', moonshot: 'Moonshot', xai: 'xAI',
  alibaba: 'Alibaba', zai: 'Z.ai', microsoft: 'Microsoft', browseruse: 'Browser Use', sid: 'Sid', other: '',
};

// A model or a harness as words and a class: what the source does not state, or what there is no such thing as, is muted.
function named(value, text) {
  if (value === 'n/a') return { words: text.na, muted: ' muted' };
  return value ? { words: value, muted: '' } : { words: text.notStated, muted: ' muted' };
}

function rowView(row, board, text, lang, picked, hover, act) {
  const word = (map, value) => (lang === 'ko' && map[value]) || value;
  const about = board.words;
  const model = named(row.model, text);
  const harness = named(row.harness, text);
  const facts = (board.extras || []).filter(([key]) => row[key] !== undefined)
    .map(([key]) => `${about.extras[key]} ${row[key]}`);
  const partial = row.partial && `${text.partial(...row.partial)}. ${text.partialNote}`;
  const badge = row.sid ? (row.partial ? text.partialBadge : text.yourRun)
    : row.rank === 1 ? (board.lower ? text.safest : text.topScore) : '';
  const note = [partial, row.note && word(NOTES_KO, row.note), row.run && `${text.file}: ${row.run}`].filter(Boolean).join(' ');
  const cost = money(row.cost);
  const judged = row.costNote === 'with judge' ? text.withJudge : row.costNote === 'model only' ? text.modelOnly : '';
  const minutes = row.minutes === undefined ? '' : `${row.minutes} ${text.min}`;
  const perfect = row.perfect === undefined ? '' : text.perfect(row.perfect);
  const chosen = picked.includes(row.id);
  const name = [title(row), row.test, row.selfReported && text.selfReported].filter(Boolean).join(' · ');
  const setting = word(SETTINGS_KO, row.setting || '');
  const hue = `hue-${row.provider}`;
  const lit = hover === row.id ? ' lit' : '';
  const width = `${Math.max(0, Math.min(100, row.score))}%`;
  return {
    id: row.id,
    added: row.added,
    source: row.source || board.source,
    score: row.score,
    name,
    model: model.words,
    harness: harness.words,
    modelCls: `model${model.muted}`,
    harnessCls: `harness${harness.muted}${row.sid ? ' mine' : ''}`,
    dotCls: `maker-dot ${hue}`,
    maker: MAKERS[row.provider] || '',
    org: row.org && row.org !== row.harness ? row.org : '',
    setting,
    settingCell: setting || '—',
    cls: `card${row.sid ? ' sid' : ''}${lit}`,
    rowCls: `${row.sid ? 'mine' : ''}${lit}`,
    coverCls: `cover ${hue}${board.lower ? ' lower' : ''}`,
    pickCls: `pick${chosen ? ' on' : ''}`,
    pickMark: chosen ? '✓' : '+',
    pickLabel: `${chosen ? text.drop : text.add}: ${name}`,
    picked: chosen,
    badge,
    // What a maker measured itself says so wherever it is shown; a row from another test names it.
    selfChip: row.selfReported ? text.selfReported : '',
    testChip: row.test ? word(SETTINGS_KO, row.test) : '',
    rankText: row.rank ? `#${row.rank}` : '',
    rankCell: row.rank ? String(row.rank) : '—',
    scoreText: String(row.score),
    width,
    lowerCls: board.lower ? 'bar lower' : 'bar',
    unit: about.metric,
    label: `${name}: ${about.metric} ${row.score}. ${text.open}.`,
    cost,
    costTail: cost ? `${text.per}${judged ? ` (${judged})` : ''}` : '',
    time: minutes ? `${cost ? ' · ' : ''}${minutes}` : '',
    hasPrice: Boolean(cost || minutes),
    when: row.date || '',
    perfect,
    facts: facts.join(' · '),
    note,
    costCell: cost || '—',
    minutesCell: row.minutes === undefined ? '—' : String(row.minutes),
    dateCell: row.date || '—',
    detail: [perfect, ...facts, judged, note].filter(Boolean).join(' · '),
    open: () => act.open(row.id),
    toggle: () => act.pick(row.id),
    enter: () => act.hover(row.id),
  };
}
