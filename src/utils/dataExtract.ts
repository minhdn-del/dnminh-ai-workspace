/** 多种来源账号数据共用的解析工具函数。 */

/** 判断 value 是否为非空 plain object */
function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

/** 提取有效数字（支持 string 解析） */
function toNumber(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  if (typeof value === 'string') {
    const n = Number(value.trim());
    return Number.isFinite(n) ? n : null;
  }
  return null;
}

/**
 * 将多种格式的时间值统一为秒级 Unix 时间戳。
 * - 毫秒级自动 /1000
 * - 字符串自动尝试 Number / Date.parse
 * - 嵌套 { seconds, unixSeconds, ... } 自动递归提取
 */
export function normalizeTimestamp(value: unknown): number | null {
  if (typeof value === 'string') {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const asNumber = Number(trimmed);
    if (Number.isFinite(asNumber)) {
      if (asNumber <= 0) return null;
      if (asNumber > 1e12) return Math.floor(asNumber / 1000);
      return Math.floor(asNumber);
    }
    const parsed = Date.parse(trimmed);
    if (Number.isFinite(parsed) && parsed > 0) return Math.floor(parsed / 1000);
    return null;
  }

  const n = toNumber(value);
  if (n != null) {
    if (n <= 0) return null;
    if (n > 1e12) return Math.floor(n / 1000);
    return Math.floor(n);
  }

  // 嵌套结构 { seconds, unixSeconds, ... }
  if (isRecord(value)) {
    const candidates = ['seconds', 'unixSeconds', 'unix', 'timestamp', 'value'];
    for (const key of candidates) {
      const ts = normalizeTimestamp(value[key]);
      if (ts != null) return ts;
    }
  }

  return null;
}
