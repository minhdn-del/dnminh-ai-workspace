import type {Line} from './workspace';

// What the composer offers while typing, as in the CLIs: "/" lists commands, "@" finds files,
// ↑ brings back earlier messages. None of this reads a prompt for intent: a command only runs
// when the whole message is that command, and everything else goes to the AI as typed.
export type Command = {
  name: string;
  hint: string;
  /** 'session' commands act on the conversation; 'window' ones open something in the pane. */
  where: 'session' | 'window';
  /** Needs a conversation that already exists. */
  thread?: boolean;
};
export const commands: Command[] = [
  {name: '/new', hint: 'Hội thoại mới trong phiên này', where: 'session'},
  {name: '/clear', hint: 'Giống /new: xóa màn hình, bắt đầu lại', where: 'session'},
  {name: '/compact', hint: 'Nén hội thoại để ngữ cảnh có chỗ trống', where: 'session', thread: true},
  {name: '/resume', hint: 'Tiếp tục một hội thoại cũ của CLI trong thư mục này', where: 'window'},
  {name: '/rewind', hint: 'Bỏ lượt cuối khỏi hội thoại và sửa lại tin nhắn', where: 'session', thread: true},
  {name: '/export', hint: 'Xuất hội thoại và các bước ra tệp .md (Markdown)', where: 'session'},
  {name: '/model', hint: 'Chọn mô hình, mức suy luận và quyền của phiên', where: 'window'},
  {name: '/help', hint: 'Lệnh và phím tắt', where: 'window'},
];
/** The command this whole message is, if it is one. */
export const commandOf = (draft: string) => {
  const word = draft.trim().toLowerCase();
  return commands.find(c => c.name === word);
};
/** What is typed so far when the message is one word that starts with "/", for the list of commands. */
export function slashQuery(draft: string) {
  return /^\/[\w-]*$/.test(draft) ? draft.toLowerCase() : null;
}
/** Commands for what is typed, the Workspace's own first and then the CLI's, which go to it as typed. */
export function matchCommands(query: string, own: string[] = []) {
  const mine = commands.filter(c => c.name.startsWith(query));
  const rest = [...new Set(own)].filter(name => /^\/[\w:.-]+$/.test(name) && name.toLowerCase().startsWith(query) && !commands.some(c => c.name === name.toLowerCase()))
    .sort().slice(0, 40).map(name => ({name, hint: 'Lệnh của CLI, gửi nguyên văn', where: 'cli' as const}));
  return [...mine, ...rest];
}

export type Mention = {start: number; end: number; query: string};
/** The "@word" the caret is in, when it starts the text or follows a space. */
export function mentionAt(text: string, caret: number): Mention | null {
  if (caret < 0 || caret > text.length) return null;
  let start = caret;
  while (start > 0 && !/\s/.test(text[start - 1])) start--;
  if (text[start] !== '@') return null;
  let end = caret;
  while (end < text.length && !/\s/.test(text[end])) end++;
  const query = text.slice(start + 1, caret);
  // An address is not a file: a second "@" ends the search.
  return query.includes('@') || query.length > 120 ? null : {start, end, query};
}
/**
 * Puts the chosen path where "@word" was. Claude Code keeps the "@" and attaches the file itself;
 * the other CLIs take the path as plain text, as their own "@" does.
 */
export function insertMention(text: string, at: Mention, path: string, kind: string) {
  const quoted = /\s/.test(path) ? '"' + path + '"' : path;
  const word = (kind === 'claude' ? '@' : '') + quoted + (path.endsWith('/') ? '' : ' ');
  const next = text.slice(0, at.start) + word + text.slice(at.end).replace(/^ /, path.endsWith('/') ? ' ' : '');
  return {text: next, caret: at.start + word.length};
}

/** Messages the person sent in this session, oldest first, without repeats next to each other. */
export function sent(log: Line[]) {
  const out: string[] = [];
  for (const row of log) if (row.type === 'you' && row.text.trim() && out[out.length - 1] !== row.text) out.push(row.text);
  return out;
}
/**
 * ↑ and ↓ through earlier messages. `at` is how far back the composer is (0 = the person's own draft).
 * Returns the new position and text, or nothing when the key should move the caret as usual.
 */
export function recall(log: Line[], at: number, step: 1 | -1, draft: string) {
  const past = sent(log);
  // Never over what the person is typing: only an empty box, or a message that was recalled, is replaced.
  if (at === 0 ? draft.trim() !== '' : past[past.length - at] !== draft) return undefined;
  const next = at + step;
  if (next < 0 || next > past.length) return undefined;
  return {at: next, text: next === 0 ? '' : past[past.length - next]};
}
