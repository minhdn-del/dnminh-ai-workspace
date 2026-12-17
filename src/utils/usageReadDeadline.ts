/** Stop waiting in the UI; this does not cancel a native filesystem scan. */
export async function withUsageReadDeadline<T>(operation: Promise<T>, milliseconds = 30_000): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([operation, new Promise<never>((_, reject) => {
      timer = setTimeout(() => reject(new Error('Đọc số liệu quá thời gian chờ. Tác vụ trên máy có thể vẫn đang chạy; hãy thử cập nhật lại.')), milliseconds);
    })]);
  } finally { if (timer !== undefined) clearTimeout(timer); }
}
