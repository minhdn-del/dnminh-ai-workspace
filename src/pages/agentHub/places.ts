import { progressOf, type ActivityRow, type Snapshot } from './activity';
import { baseName } from './fileRef';

const slashes = (path: string) => path.replace(/\\/g, '/').replace(/^\/([a-z])(?=\/|$)/i, (_, drive: string) => drive.toUpperCase() + ':');
const full = (path: string) => /^[a-z]:\//i.test(path);
// `cd` at the start of a command or of one of its parts, and `git -C`, with the folder that follows.
const goes = /(?:^|[;&|(\n])\s*(?:\$ )?(?:(?:cd|chdir|pushd|Set-Location|Push-Location)(?:\s+\/d(?=\s))?|git\s+-C)\s+(?:"([^"\n]+)"|'([^'\n]+)'|([^\s;&|()"']+))/gi;

/** A file's folder. Only full paths say where they are. */
const folderOf = (path: string) => path.replace(/\/[^/]*$/, '');
function placesOfRow(row: ActivityRow): string[] {
  const text = row.text.replace(/^↳ /, '');
  if (row.tool === 'edit') return [...new Set(((/^(?:Sửa|Ghi) (.+)$/.exec(text)?.[1] || '').replace(/ và \d+ tệp khác$/, '')).split(', ').map(slashes).filter(full).map(folderOf))];
  if (row.tool !== 'command' || !text.startsWith('$ ')) return row.dir ? [slashes(row.dir)].filter(full) : [];
  const named = [...text.slice(2).matchAll(goes)].map((hit) => slashes(hit[1] || hit[2] || hit[3])).filter(full);
  return named.length ? named : row.dir ? [slashes(row.dir)].filter(full) : [];
}
const known = new WeakMap<ActivityRow | Snapshot, string[]>();
const remember = <T extends ActivityRow | Snapshot>(of: T, read: (of: T) => string[]) => {
  let places = known.get(of);
  if (!places) known.set(of, places = read(of));
  return places;
};
/** The folders one turn worked in, in order: where its commands ran and where it changed files. */
export const placesIn = (turn: Snapshot): string[] => remember(turn, () => turn.rows.flatMap((row) => remember(row, placesOfRow)));

/** The folders a session worked in, the latest first. Files it only read do not count. */
export function placesOf(log: object[], most = 60): string[] {
  const seen = new Map<string, string>();
  for (let at = log.length - 1; at >= 0 && seen.size < most; at--) {
    const turn = progressOf(log[at])?.snapshot();
    if (!turn) continue;
    const places = placesIn(turn);
    for (let i = places.length - 1; i >= 0; i--) if (!seen.has(places[i].toLowerCase())) seen.set(places[i].toLowerCase(), places[i]);
  }
  return [...seen.values()].slice(0, most);
}

/** The project, and the name of this work folder of it when that is another one. */
export function placeName({ name, root }: { name: string; root: string }): [string, string] {
  const folder = baseName(root);
  return [name || folder, name && folder.toLowerCase() !== name.toLowerCase() ? folder : ''];
}
