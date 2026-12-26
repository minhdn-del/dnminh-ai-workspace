import { foldText } from '../../ui/commandSearch';
import { masked } from './workspace';

/** What a project's own `CHECKPOINT.md` says about where the work stopped. */
export type Stop = { name?: string; summary?: string; where?: string; lines: string[] };

/** Headings that say where to go on, before the ones that only describe how things stand. */
const ways = [/lam tiep|dang do|con do|dung o|viec tiep|buoc tiep|ke tiep|next step/, /con lai|chua xong|chua lam|dang lam/, /tinh trang|trang thai|hien tai|status/];
const plain = (text: string) => masked(text.replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/<[^>]+>/g, '').replace(/[*_`~]{1,3}(?=\S)|(?<=\S)[*_`~]{1,3}/g, ''))
  .replace(/\s+/g, ' ').trim();
const cut = (text: string, max: number) => text.length > max ? text.slice(0, max - 1).trimEnd() + '…' : text;

export function lastStop(text: string): Stop {
  const stop: Stop = { lines: [] };
  const tag = text.match(/<!--\s*dn-resume\s+(\{[^\n]*\})\s*-->/);
  if (tag) try {
    const { name, summary } = JSON.parse(tag[1]) as Record<string, unknown>;
    if (typeof name === 'string' && name.trim()) stop.name = cut(plain(name), 80);
    if (typeof summary === 'string' && summary.trim()) stop.summary = cut(plain(summary), 240);
  } catch { /* A damaged tag. What follows it still reads. */ }
  const parts: { title: string; lines: string[] }[] = [{ title: '', lines: [] }];
  for (const raw of text.replace(/^\uFEFF/, '').replace(/<!--[\s\S]*?-->/g, '').split(/\r?\n/)) {
    const heading = raw.match(/^(#{1,3})\s+(.+)$/);
    if (heading) { parts.push({ title: heading[1].length === 1 ? '' : cut(plain(heading[2]).replace(/^\d+[a-z]?[.)]\s*/, ''), 120), lines: [] }); continue; }
    const line = plain(raw.replace(/^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ x]\]\s+)?/i, ''));
    if (line && !/^[-|:=\s]+$/.test(line)) parts[parts.length - 1].lines.push(cut(line, 200));
  }
  const told = parts.filter((part) => part.lines.length);
  const chosen = ways.map((way) => told.find((part) => way.test(foldText(part.title)))).find(Boolean) ?? told.find((part) => part.title) ?? told[0];
  if (!chosen) return stop;
  return { ...stop, ...(chosen.title ? { where: chosen.title } : {}), lines: chosen.lines.slice(0, 3) };
}
export const resumeMessage = (path: string) => 'Đọc tệp ' + path + ' rồi làm tiếp từ chỗ đang dở. ' +
  'Trước khi sửa gì, nói ngắn cho tôi biết lần trước dừng ở đâu và việc kế tiếp là gì.';
