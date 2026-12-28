// Changing the AI of a session by saying so. The app reads only a message that is
// plainly that request; anything said in a roundabout way is left to the AI, which
// can ask for the same move with {"switch": "..."}.
import type { Identity } from './hub';
import type { DraftFiles } from './attachments';
import { effortName, modelChoices, modelsOf } from './modelChoices';
import { calledBy, callName, emailOf, keyFor, pool, signature, spent, successor } from './workspace';

type Kind = Identity['kind'];
export type Wish = {
  kind?: Kind; slot?: string;
  /** The email of an account, or the name in it. */
  name?: string;
  /** "Another account", whichever it is; with a vendor, another one of that vendor. */
  other?: boolean;
  /** What names the model: "opus", "5.6". */
  words: string[];
  effort?: string;
  /** Do not wait for the AI to finish its step. */
  now: boolean;
  /** The message also says what to do next. */
  more: boolean;
};
export type Goal = {key: string; model: string; effort: string};
/** A session that goes to another AI once the one at work has finished its step. */
export type Moving = Goal & DraftFiles & {/** The person's own message, or nothing when it was picked from the menu. */ words: string};

/** Lower case without accents, one character for one, so places in it are places in the message. */
const plain = (text: string) => [...text.normalize('NFC')].map(c => c === 'đ' || c === 'Đ' ? 'd' : c.length > 1 ? ' ' : c.normalize('NFD')[0].toLowerCase()[0] || ' ').join('');

const end = '(?![a-z0-9])';
const lead = /^\s*(?:(?:nay|oke?|the|thoi|ban|em|oi|a|hay|vui long|lam on|giup(?: (?:minh|toi|em|anh|chi))?|cho (?:minh|toi)|(?:bay )?gio|(?:(?:minh|toi|em|anh|chi) )?muon|please)[\s,.!]+)*/;
const about = '(?:(?:phien|viec|cuoc tro chuyen|hoi thoai|tk|tai khoan|acc|account|ai|mo hinh|model)(?: nay)? +)*';
const now = '(?<now>(?:ngay|lien|lap tuc|now) +)?';
/** "Chuyển … sang": the words after the name may be anything that goes on from it. */
const go = new RegExp('(?:chuyen(?: giao)?|doi|ban giao|quay|tro|switch|move) +(?:lai +(?=sang|qua|ve))?' + now + about + '(?<to>(?:sang|qua|to|ve|lai) +)?(?<cho>cho +)?', 'y');
/** "Dùng Claude làm tiếp": a request only together with going on. */
const use = new RegExp('(?:dung|xai|cho|nho|de|giao cho) +' + about, 'y');
const skip = '[ \\t,·()\\[\\]–-]*';
const at = (source: string) => new RegExp(skip + '(?:' + source + ')' + end, 'y');
const other = at('(?:tk|tai khoan|acc|account|ai|con ai) khac');
const slot = at('(?:codex +)?tk ?(\\d{1,2})');
const email = at('([\\w.+-]+@[\\w-]+(?:\\.[\\w-]+)+)');
const vendor = at('(claude(?: code)?|codex|chatgpt|openai|anti(?:gravity)?|gpt|gemini)');
const another = at('khac');
const word = at('([a-z0-9](?:[\\w.+-]*[a-z0-9])?)');
const version = at('(\\d{1,2}(?:\\.\\d{1,2})?|1m)');
const levels: [string, string][] = [['rat cao', 'xhigh'], ['cuc cao', 'ultra'], ['toi da', 'max'], ['cao nhat', 'max'], ['toi thieu', 'minimal'], ['trung binh', 'medium'],
  ['extra high', 'xhigh'], ['xhigh', 'xhigh'], ['high', 'high'], ['medium', 'medium'], ['minimal', 'minimal'], ['low', 'low'], ['max', 'max'], ['ultra', 'ultra'], ['cao', 'high'], ['thap', 'low']];
const effort = at('(?:o +|voi +)?(?:(?:muc|che do|effort)(?: (?:suy luan|suy nghi))? +|suy luan +)?(' + levels.map(l => l[0]).join('|') + ')');
const middling = at('(?:muc|suy luan)(?: suy luan)? +vua');
const urgent = at('ngay(?: (?:bay gio|lap tuc))?|lien|lap tuc|now');
const filler = at('tk|tai khoan|acc|account|phien|mo hinh|model|ban|cua (?:toi|minh|em|anh|chi)|ay|di|nhe|nha|gium|giup(?: (?:toi|minh))?|voi|luon|tren may');
/** Going on with the work, whatever led up to it. */
const onward = /^\s*(?:lam (?:tiep|not|cho xong|xong|di)|tiep|hoan (?:thanh|thien)|xu ly (?:tiep|not))(?![a-z0-9])/;
const after = /^\s*(?:lam|tiep|roi|de|va|xu ly|hoan (?:thanh|thien))(?![a-z0-9])/;
const question = /^[\s,]*(?:co )?(?:duoc|dc|on) (?:khong|ko|k|chua|chu)(?![a-z0-9])|^[\s,]*\?/;

const families = ['opus', 'sonnet', 'haiku', 'fable'];
const isLevel = (word: string) => levels.some(l => l[0].split(' ').includes(word));
/** The words the models on this computer go by. New models are known the moment a CLI lists them. */
function vocabulary(accounts: Identity[]) {
  const words = accounts.flatMap(a => modelsOf(a).flatMap(m => plain(m.label + ' ' + m.id).split(/[^a-z]+/)));
  return [...new Set([...families, ...words])].filter(w => w.length > 2 && !isLevel(w) && !['claude', 'codex', 'gpt', 'gemini', 'default', 'antigravity'].includes(w));
}

export function moveRequest(text: string, accounts: Identity[]): Wish | undefined {
  const said = plain(text), typed = [...text.normalize('NFC')];
  let i = lead.exec(said)![0].length;
  const read = (rule: RegExp) => { rule.lastIndex = i; const hit = rule.exec(said); if (hit) i = rule.lastIndex; return hit; };
  const moved = read(go), used = moved ? null : read(use);
  if (!moved && !used) return;
  const wish: Wish = {words: [], now: !!moved?.groups?.now, more: false};
  // "đổi tk khác": the word before "khác" was taken for part of the opening.
  if (moved && !moved.groups!.to && /(?:tk|tai khoan|acc|account|ai) +$/.test(said.slice(0, i)) && read(another)) wish.other = true;
  const named = new Set<string>(), family = at('(' + vocabulary(accounts).join('|') + ')');
  for (;;) {
    let hit: RegExpExecArray | null;
    if (read(other)) wish.other = true;
    else if ((hit = read(slot))) wish.slot = 'tk' + hit[1];
    else if ((hit = read(email))) wish.name = hit[1];
    else if ((hit = read(vendor))) named.add(hit[1].startsWith('anti') ? 'antigravity' : hit[1].split(' ')[0]);
    else if (named.size && read(another)) wish.other = true;
    else if ((hit = read(family))) wish.words.push(hit[1]);
    else if (read(middling)) wish.effort = 'medium';
    else if ((hit = read(effort))) wish.effort = levels.find(l => l[0] === hit![1])![1];
    else if (read(urgent)) wish.now = true;
    else {
      // "Claude 5.6" and "Opus 5" name a version. "Claude 2 việc còn lại" does not.
      const from = i;
      hit = named.size || wish.words.length ? read(version) : null;
      if (hit && (wish.words.length || /\.|m/.test(hit[1]) || named.has('gpt') || named.has('gemini'))) { wish.words.push(hit[1]); continue; }
      i = from;
      if (read(filler)) continue;
      // The name in an email has no accents, so "mình" is never the account "minh".
      hit = !wish.name && !wish.slot && (named.size || moved?.groups?.to) ? read(word) : null;
      if (hit && !after.test(hit[1]) && typed.slice(i - hit[1].length, i).join('').toLowerCase() === hit[1] && calledBy(hit[1], accounts).length) { wish.name = hit[1]; continue; }
      i = from;
      break;
    }
  }
  if (named.has('gpt')) wish.words.unshift('gpt');
  if (named.has('gemini')) wish.words.unshift('gemini');
  wish.kind = named.has('antigravity') ? 'agy' : named.has('claude') ? 'claude' : ['codex', 'chatgpt', 'openai', 'gpt'].some(n => named.has(n)) ? 'codex' : undefined;
  if (wish.kind === 'agy' && named.has('claude')) wish.words.unshift('claude');
  if (!wish.kind && !wish.slot && !wish.name && !wish.other && !wish.words.length) return;
  const rest = said.slice(i);
  // "codex.rs" is a file.
  if (question.test(rest) || /^\.[a-z0-9]/.test(rest)) return;
  const free = !!moved?.groups?.to && !moved.groups.cho;
  if (!rest.trim()) { if (used) return; }
  else if (/^\s*[.,;:!\n]/.test(rest)) { if (used) return; wish.more = /[a-z0-9]/.test(rest); }
  else if ((free ? after : onward).test(rest)) wish.more = true;
  else return;
  return wish;
}

/** Whether the person's own words name this move, for a move an AI asks for. */
export function moveSaid(text: string, wish: Wish) {
  const said = plain(text), has = (word: string) => new RegExp('(?<![a-z0-9])' + word + end).test(said);
  if (!/(?<![a-z0-9])(?:chuyen|doi|ban giao|dung|xai|sang|qua|giao|switch)(?![a-z0-9])/.test(said)) return false;
  const names = wish.kind === 'claude' ? ['claude', ...families] : wish.kind === 'codex' ? ['codex', 'gpt', 'chatgpt', 'tk ?\\d+'] : wish.kind === 'agy' ? ['antigravity', 'anti', 'gemini'] : [];
  if (wish.name) names.push(wish.name.replace(/[^a-z0-9]/g, '\\$&'));
  return has('khac') || [...names, ...wish.words.filter(w => /^[a-z]+$/.test(w)), ...(wish.slot ? [wish.slot.replace('tk', 'tk ?')] : [])].some(has);
}

const nameOf = (kind: Kind) => kind === 'codex' ? 'Codex' : kind === 'claude' ? 'Claude Code' : 'Antigravity';
function modelFor(words: string[], a: Identity) {
  const fits = modelChoices({model: ''}, a).models.flatMap(m => {
    const label = plain(m.label || m.id).split(/[^a-z0-9.]+/).filter(Boolean), all = [...label, ...plain(m.id).split(/[^a-z0-9.]+/)];
    const versions = label.filter(w => /^\d/.test(w) && w !== '1m');
    const ok = words.every(w => /^\d/.test(w) && w !== '1m' ? !versions.length || versions.some(v => v === w || v.startsWith(w + '.')) : all.includes(w));
    return ok ? [{m, spare: label.length}] : [];
  });
  // "Opus 5.6" is the plain one, not a variant of it.
  return fits.sort((a, b) => a.spare - b.spare)[0]?.m;
}

/** Which account, model and effort a wish comes down to, or why it cannot be done. */
export function resolveMove(wish: Wish, from: Goal, accounts: Identity[], busy: string[] = []): Goal | {error: string} {
  const me = accounts.find(a => keyFor(a) === from.key), usable = pool(accounts), open = (a?: Identity) => !!a && (usable.includes(a) || a === me);
  const call = (list: Identity[]) => list.map(a => callName(a, accounts)).join(', '), mine = wish.kind ? accounts.filter(a => a.kind === wish.kind) : accounts;
  let to: Identity | undefined;
  if (wish.slot && wish.kind === 'claude') return {error: 'Tài khoản Claude không gọi theo số TK.' + (mine.length ? ' Đang có: ' + call(mine) + '.' : '')};
  if (wish.slot) {
    to = accounts.find(a => a.kind === 'codex' && a.slot === wish.slot);
    if (!to) return {error: 'Không có tài khoản ' + wish.slot.toUpperCase() + '.'};
  } else if (wish.name) {
    const found = calledBy(wish.name, mine), people = new Set(found.map(a => a.kind + emailOf(a)));
    if (!found.length) return {error: 'Không có tài khoản ' + (wish.kind ? nameOf(wish.kind) + ' ' : '') + 'tên “' + wish.name + '”.' + (mine.length ? ' Đang có: ' + call(mine) + '.' : '')};
    if (people.size > 1) return {error: 'Có ' + people.size + ' tài khoản hợp với “' + wish.name + '”: ' + call(found) + '. Bạn gọi rõ hơn giúp mình.'};
    // One login may be kept in several places.
    to = found.find(a => a === me) || usable.find(a => found.includes(a)) || found[0];
  } else if (wish.other && (!wish.kind || wish.kind === me?.kind)) {
    to = me && successor(me, mine, new Set([signature(me)]), busy);
    if (!to) return {error: 'Chưa có tài khoản ' + (wish.kind ? nameOf(wish.kind) + ' ' : '') + 'nào khác còn hạn mức để chuyển sang.'};
  } else if (wish.kind) {
    to = me?.kind === wish.kind ? me : usable.find(a => a.kind === wish.kind) || accounts.find(a => a.kind === wish.kind);
    if (!to) return {error: 'Chưa có tài khoản ' + nameOf(wish.kind) + ' nào trong app.'};
  } else {
    to = [me, ...usable].find(a => a && modelFor(wish.words, a));
    if (!to) {
      if (families.includes(wish.words[0])) return resolveMove({...wish, kind: 'claude'}, from, accounts, busy);
      return {error: 'Không có tài khoản nào dùng được mô hình “' + wish.words.join(' ') + '”.'};
    }
  }
  const name = callName(to, accounts);
  if (!open(to) || !to.installed || !to.logged || to.error) return {error: 'Tài khoản ' + name + ' chưa sẵn sàng. Hãy đăng nhập lại rồi chuyển.'};
  if (to !== me && spent(to)) return {error: name + ' đã hết hạn mức nên chưa chuyển sang được.'};
  const stays = keyFor(to) === from.key;
  let model = stays ? from.model : '';
  if (wish.words.length) {
    const found = modelFor(wish.words, to);
    if (!found) {
      const offered = modelChoices({model: ''}, to).models.map(m => m.label || m.id).slice(0, 8).join(', ');
      return {error: name + ' không có mô hình “' + wish.words.join(' ') + '”.' + (offered ? ' Đang có: ' + offered + '.' : '')};
    }
    model = found.id;
  }
  const offered = modelChoices({model}, to).efforts, wanted = wish.effort ?? (stays && model === from.model ? from.effort : '');
  return {key: keyFor(to), model, effort: offered.includes(wanted) ? wanted : ''};
}

/** "Claude Opus 5.6 · Cao", "Claude minh · Opus 5.6 · Cao" while there are several, "Codex TK2 · GPT-6.2-Sol". */
export function goalName(to: Goal, a: Identity | undefined, all: Identity[]) {
  if (!a) return to.key.toUpperCase();
  const model = to.model ? modelChoices({model: to.model}, a).label : '';
  const name = callName(a, all), alone = name === nameOf(a.kind);
  return [a.kind === 'claude' && /^claude/i.test(model) ? (alone ? model : name + ' · ' + model.replace(/^claude\s+/i, '')) : [name, model].filter(Boolean).join(' · '), to.effort && effortName(to.effort)].filter(Boolean).join(' · ');
}
/** What the AI is asked once the session is there, on top of the conversation a new one is given. */
export const goOn = (words: string, same = false) => same ? words || 'Làm tiếp từ chỗ đang dở.' : (words ? words + '\n\n' : '') +
  '(Workspace đã chuyển phiên này sang bạn. Làm tiếp từ chỗ đang dở. Nếu không còn gì dở thì nói ngắn gọn việc đang ở đâu.)';
