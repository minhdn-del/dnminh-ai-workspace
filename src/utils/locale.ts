import i18n from 'i18next';

/** Locale for dates and numbers: the language of the app, not the one Windows is set to. */
export function uiLocale(): string {
  return i18n.language?.startsWith('en') ? 'en' : 'vi';
}

const vietnamese = () => Boolean(i18n.language?.startsWith('vi'));

/** Quota windows as people say them: "Gemini (5h)" is "Gemini (5 giờ)", "Weekly" is "Tuần". English keeps the short form. */
export function quotaWindowText(label: string): string {
  if (!vietnamese()) return label;
  return label
    .replace(/\b(\d+)h\b/, '$1 giờ').replace(/\b(\d+)d\b/, '$1 ngày').replace(/\b(\d+) Week\b/, '$1 tuần')
    .replace(/\bWeekly\b/, '7 ngày');
}

/** A quota is said as what has been used: 82 left is "đã dùng 18%". */
export function quotaUsedText(left: number): string {
  const used = 100 - Math.max(0, Math.min(100, Math.round(left)));
  return vietnamese() ? `đã dùng ${used}%` : `${used}% used`;
}

/** Time left in its two largest units: "2 ngày 23 giờ", "1 giờ 59 phút". English: "2d 23h". */
export function durationText(minutes: number): string {
  const units = vietnamese() ? [' ngày', ' giờ', ' phút'] : ['d', 'h', 'm'];
  const parts = [Math.floor(minutes / 1440), Math.floor((minutes % 1440) / 60), Math.floor(minutes % 60)]
    .map((value, index) => (value > 0 ? value + units[index] : '')).filter(Boolean).slice(0, 2);
  return parts.join(' ') || (vietnamese() ? 'dưới 1 phút' : '<1m');
}

/** Hour and day of a moment close to now: "18:40 26/12". English: "12/26 18:40". */
export function clockText(date: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  const time = `${two(date.getHours())}:${two(date.getMinutes())}`;
  const day = two(date.getDate()), month = two(date.getMonth() + 1);
  return vietnamese() ? `${time} ${day}/${month}` : `${month}/${day} ${time}`;
}

/** Date with the time, without seconds. */
export function dateTimeText(date: Date): string {
  return date.toLocaleString(uiLocale(), { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}
