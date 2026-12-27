import { changed, progressOf, type ActivityRow, type Snapshot } from './activity';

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
const nothing: Snapshot = { started: 0, phase: 'finished', rows: [], trimmed: false, status: '' };
