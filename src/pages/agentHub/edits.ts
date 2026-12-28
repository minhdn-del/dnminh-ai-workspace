import { changed, progressOf, type ActivityRow, type Snapshot, type Step } from './activity';
import { baseName, fileRef } from './fileRef';

/** A file the AI changed in this session, with the lines added and removed over all of its edits. */
export type Edited = { path: string; added: number; removed: number; gone?: boolean };

const same = (path: string) => path.replace(/\\/g, '/').replace(/^\.\//, '').toLowerCase();
// Codex names every file in front of its changes. Lines of a change start with a space, a sign or @@.
const header = /^(add|create|update|move|rename|delete) (\S.*)$/;

function parts(text: string, detail: string): Edited[] {
  const found: { path: string; gone: boolean; lines: string[] }[] = [];
  for (const line of detail.split('\n')) {
    const named = header.exec(line);
    if (named) found.push({ path: named[2], gone: named[1] === 'delete', lines: [] });
    else found[found.length - 1]?.lines.push(line);
  }
  if (found.length) return found.map(({ path, gone, lines }) => ({ path, ...changed(lines.join('\n')), ...(gone ? { gone } : {}) }));
  // Claude edits one file at a time and says which in the label.
  const path = /^(?:↳ )?(?:Sửa|Ghi) (.+)$/.exec(text)?.[1];
  return path ? [{ path, ...changed(detail) }] : [];
}

// A turn is a new snapshot at every step, but its finished rows stay the same objects.
const counted = new WeakMap<ActivityRow | Snapshot, Edited[]>();
function editsOf(row: ActivityRow) {
  if (row.tool !== 'edit' || row.kind !== 'done') return none;
  let edits = counted.get(row);
  if (!edits) counted.set(row, edits = parts(row.text, row.detail || ''));
  return edits;
}
const none: Edited[] = [];
/** What one turn changed, in order. Nothing is counted twice. */
export function editsIn(turn: Snapshot): Edited[] {
  let edits = counted.get(turn);
  if (!edits) {
    edits = turn.rows.flatMap(editsOf);
    counted.set(turn, edits);
  }
  return edits;
}

/** Every file the session changed, the latest first. */
export function editedFiles(log: object[]): Edited[] {
  const files = new Map<string, Edited>();
  for (const line of log) for (const edit of editsIn(progressOf(line)?.snapshot() ?? nothing)) {
    const key = same(edit.path), old = files.get(key);
    files.delete(key);
    files.set(key, { path: edit.path, added: edit.added + (old?.added || 0), removed: edit.removed + (old?.removed || 0), ...(edit.gone ? { gone: true } : {}) });
  }
  return [...files.values()].reverse();
}

// What people are handed: a document, a picture, a page, something to install or unpack.
const handed = /\.(?:pdf|docx?|xlsx?|pptx?|csv|html?|png|jpe?g|gif|webp|svg|mp[34]|mov|wav|zip|7z|rar|gz|apk|aab|ipa|exe|msix?|dmg|iso)$/i;
const named = /`([^`\n]+)`|\]\(<?([^)>\n]+)>?\)|(?:^|[\s("'])([a-z]:[\\/][^\s"'<>|*?`]+)/gim;
const mentioned = new WeakMap<object, string[]>();
function filesNamed(line: { type?: string; text?: string }): string[] {
  let paths = mentioned.get(line);
  if (!paths) mentioned.set(line, paths = line.type !== 'reply' ? [] : [...(line.text || '').matchAll(named)].flatMap((hit) => {
    const file = fileRef((hit[1] || hit[2] || hit[3]).replace(/[.,;:)]+$/, ''));
    return file && handed.test(file.path) ? [file.path] : [];
  }));
  return paths;
}
/** What came out of the session: the files its answers hand over, the latest answer first, then every file it changed. */
export function madeFiles(log: object[]): Edited[] {
  const edits = editedFiles(log), own = new Set(edits.map((edit) => baseName(edit.path).toLowerCase())), seen = new Set<string>();
  const files = [...log].reverse().flatMap(filesNamed).filter((path) => {
    const name = baseName(path).toLowerCase();
    return !own.has(name) && !seen.has(name) && !!seen.add(name);
  });
  return [...files.map((path) => ({ path, added: 0, removed: 0 })), ...edits];
}
/** The checklist as the AI last left it. */
export function lastPlan(log: object[]): Step[] {
  for (const line of [...log].reverse()) {
    const plan = [...(progressOf(line)?.snapshot().rows ?? [])].reverse().find((row) => row.kind === 'plan' && !row.source);
    if (plan?.steps?.length) return plan.steps;
  }
  return [];
}
const nothing: Snapshot = { started: 0, phase: 'finished', rows: [], trimmed: false, status: '' };
