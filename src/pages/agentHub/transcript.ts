import {progressOf, elapsed, type ActivityRow} from './activity';
import type {Line} from './workspace';

// A conversation as a Markdown file the person can keep or share: what was said, and under each
// message what the AI did. It is built from what is on screen and written where they choose.
const fence = (text: string, lang = '') => {
  const ticks = '`'.repeat(Math.max(3, ...[...text.matchAll(/`{3,}/g)].map(m => m[0].length + 1)));
  return ticks + lang + '\n' + text.replace(/\s+$/, '') + '\n' + ticks;
};
const tail = (text: string, lines: number) => {
  const all = text.replace(/\s+$/, '').split('\n');
  return all.length > lines ? '… (' + (all.length - lines) + ' dòng phía trên)\n' + all.slice(-lines).join('\n') : all.join('\n');
};
const head = (text: string, lines: number) => {
  const all = text.replace(/\s+$/, '').split('\n');
  return all.length > lines ? all.slice(0, lines).join('\n') + '\n… (thêm ' + (all.length - lines) + ' dòng)' : all.join('\n');
};
/** One thing the AI did, with what came out of it. */
export function step(row: ActivityRow): string {
  const who = row.source ? '[' + row.source + '] ' : '';
  if (row.kind === 'note') return who + row.text;
  if (row.kind === 'think') return '> ' + who + 'Suy nghĩ: ' + row.text.replace(/\n/g, '\n> ');
  if (row.kind === 'plan') return who + '**' + row.text + '**\n' + (row.steps || []).map(s => '- [' + (s.status === 'done' ? 'x' : ' ') + '] ' + s.text + (s.status === 'doing' ? ' *(đang làm)*' : '')).join('\n');
  const time = row.end && row.end - row.at >= 2000 ? ' · ' + elapsed(row.end - row.at) : '';
  const title = '- ' + who + (row.kind === 'error' ? '✗ ' : '') + '`' + row.text.replace(/`/g, "'").replace(/\n/g, ' ').slice(0, 400) + '`' + time;
  if (!row.detail) return title;
  const body = row.tool === 'edit' ? fence(head(row.detail, 120), 'diff') : fence(tail(row.detail, 60));
  return title + '\n\n' + body.replace(/^/gm, '  ');
}
export type Sheet = {title: string; cli: string; folder: string; model?: string; log: Line[]; steps?: boolean};
export function transcript({title, cli, folder, model, log, steps = true}: Sheet, now = new Date()) {
  const out = ['# ' + (title || 'Hội thoại'), '',
    [cli, model, folder, now.toLocaleString('vi-VN')].filter(Boolean).join(' · '), ''];
  for (const row of log) {
    out.push('## ' + (row.type === 'you' ? 'Bạn' : row.type === 'reply' ? cli : row.type === 'error' ? 'Lỗi' : 'Workspace'), '', row.text.trim(), '');
    const feed = steps && (row.type === 'you' || row.type === 'note') ? progressOf(row)?.snapshot() : undefined;
    if (feed?.rows.length) {
      out.push('<details><summary>' + feed.rows.length + ' bước' + (feed.ended ? ' · ' + elapsed(feed.ended - feed.started) : '') + '</summary>', '');
      for (const item of feed.rows) out.push(step(item), '');
      out.push('</details>', '');
    }
  }
  return out.join('\n').replace(/\n{3,}/g, '\n\n').trimEnd() + '\n';
}
