const day = 86_400_000;
const two = (value: number) => String(value).padStart(2, '0');
const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** A moment the way people say it: the hour, then yesterday, today, tomorrow or the date. */
export function when(at: number, now = Date.now()): string {
  const date = new Date(at);
  const hour = two(date.getHours()) + ':' + two(date.getMinutes());
  const near = [' hôm qua', ' hôm nay', ' ngày mai'][Math.round((midnight(at) - midnight(now)) / day) + 1];
  if (near) return hour + near;
  const year = date.getFullYear();
  return hour + ', ' + two(date.getDate()) + '/' + two(date.getMonth() + 1) + (year === new Date(now).getFullYear() ? '' : '/' + year);
}

/** A large number in two or three figures, for a place where the exact one says nothing more. */
export function amount(value: number): string {
  const round = (n: number) => n.toLocaleString('vi-VN', { maximumFractionDigits: n < 100 ? 1 : 0 });
  return value >= 1e6 ? round(value / 1e6) + ' triệu' : value >= 1e4 ? round(value / 1e3) + ' nghìn' : value.toLocaleString('vi-VN');
}

export const gigabytes = (bytes: number) => (bytes / 1073741824).toLocaleString('vi-VN', { maximumFractionDigits: 1 });

/** How long ago, for the end of a row: "2 phút", "3 giờ", "Hôm qua", "12/12". */
export function ago(at: number, now = Date.now()): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'Vừa xong';
  if (minutes < 60) return minutes + ' phút';
  const days = Math.round((midnight(now) - midnight(at)) / day);
  if (days < 1) return Math.floor(minutes / 60) + ' giờ';
  if (days < 2) return 'Hôm qua';
  const date = new Date(at);
  return two(date.getDate()) + '/' + two(date.getMonth() + 1);
}
