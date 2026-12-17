type Part = { kind: 'text'; text: string } | { kind: 'code'; text: string; language: string };

export function splitMessage(text: string): Part[] {
  if (text.length > 160_000 || !/```|~~~/.test(text)) return [{kind: 'text', text}];
  const parts: Part[] = [];
  let cursor = 0;
  let block: { start: number; end: number; mark: string; language: string } | undefined;
  for (const line of text.matchAll(/^ {0,3}(`{3,}|~{3,})([^\r\n]*)(?:\r?\n|$)/gm)) {
    const start = line.index!;
    const end = start + line[0].length;
    if (!block) {
      block = { start, end, mark: line[1], language: line[2].trim().split(/\s/, 1)[0] };
    } else if (line[1].startsWith(block.mark) && !line[2].trim()) {
      if (block.start > cursor) parts.push({kind: 'text', text: text.slice(cursor, block.start)});
      parts.push({kind: 'code', language: block.language.slice(0, 36), text: text.slice(block.end, start)});
      cursor = end;
      block = undefined;
    }
  }
  if (cursor < text.length) parts.push({kind: 'text', text: text.slice(cursor)});
  return parts;
}

export function diffType(line: string) {
  if (/^(@@|diff --git |index |[+]{3} |--- )/.test(line)) return 'meta';
  return line.startsWith('+') ? 'add' : line.startsWith('-') ? 'remove' : '';
}
