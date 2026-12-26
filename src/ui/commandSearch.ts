export interface CommandItem {
  id: string;
  label: string;
  /** Shown at the end of the row, for example the kind of thing this opens. */
  kind?: string;
  /** Extra words that should find this item without being shown. */
  keywords?: string;
}

/** Lower-case text without Vietnamese marks, so "cai dat" finds "Cài đặt". */
export function foldText(text: string): string {
  // Unicode decomposition leaves đ whole: it is its own letter, not d plus a mark.
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/đ/g, 'd');
}

function foldedWords(text: string): string[] {
  return foldText(text).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
}

function withMarks(text: string): string {
  return text.normalize('NFC').toLowerCase().trim();
}

/** Lower is better: whole phrase first, then scattered words, then hidden keywords. */
function matchTier(label: string, terms: readonly string[]): number {
  const phrase = terms.join(' ');
  if (label.startsWith(phrase)) return 0;
  if (` ${label}`.includes(` ${phrase}`)) return 1;
  if (terms.every((term) => ` ${label}`.includes(` ${term}`))) return 2;
  if (terms.every((term) => label.includes(term))) return 3;
  return 4;
}

/**
 * Items matching every typed word, best match first; equal matches keep the
 * caller's order. An empty query returns the first items as given.
 */
export function rankCommands<T extends CommandItem>(
  items: readonly T[],
  query: string,
  limit: number,
): T[] {
  const terms = foldedWords(query);
  if (terms.length === 0) return items.slice(0, limit);

  const typed = withMarks(query);
  const matches: { item: T; score: number }[] = [];
  for (const item of items) {
    const label = foldedWords(item.label).join(' ');
    const haystack = [label, ...foldedWords(`${item.keywords ?? ''} ${item.kind ?? ''}`)].join(' ');
    if (!terms.every((term) => haystack.includes(term))) continue;
    // Someone who types "cài" with its mark means "Cài đặt" rather than "Cái kho".
    const missesMarks = withMarks(item.label).includes(typed) ? 0 : 1;
    matches.push({ item, score: matchTier(label, terms) * 2 + missesMarks });
  }
  return matches
    .sort((a, b) => a.score - b.score)
    .slice(0, limit)
    .map((match) => match.item);
}
