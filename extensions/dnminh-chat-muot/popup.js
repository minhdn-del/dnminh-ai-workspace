'use strict';
const toggle = document.querySelector('#enabled');
const status = document.querySelector('#status');
const counts = document.querySelector('#counts');
const error = document.querySelector('#error');
const setting = 'dnminhSmoothChatEnabled';
const usageSetting = 'dnminhUsageEstimateEnabled';
const recordPrefix = 'dnminhUsageRecord:';
const usageToggle = document.querySelector('#usage-enabled');
const usageStatus = document.querySelector('#usage-status');
const exportButton = document.querySelector('#export-usage');
const clearButton = document.querySelector('#clear-usage');

async function activeMessage(message) {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab?.id) throw new Error('no active tab');
  return chrome.tabs.sendMessage(tab.id, message);
}

async function refresh(enabled) {
  counts.textContent = '';
  try {
    const message = typeof enabled === 'boolean'
      ? { type: 'dnminh:smooth-chat:set-enabled', enabled }
      : { type: 'dnminh:smooth-chat:status' };
    const result = await activeMessage(message);
    if (!result?.supported) { status.textContent = 'Trình duyệt chưa hỗ trợ chế độ tối ưu này.'; return; }
    status.textContent = result.enabled ? 'Đang tối ưu cuộc trò chuyện này' : 'Đã tắt tối ưu';
    if (result.enabled) counts.textContent = `${result.optimized.toLocaleString('vi-VN')} / ${result.turns.toLocaleString('vi-VN')} lượt được tối ưu. Giữ nguyên 12 lượt mới nhất.`;
  } catch {
    status.textContent = 'Mở một cuộc trò chuyện ChatGPT để xem trạng thái.';
  }
}

toggle.addEventListener('change', async () => {
  error.hidden = true;
  toggle.disabled = true;
  try {
    await chrome.storage.local.set({ [setting]: toggle.checked });
    await refresh(toggle.checked);
  } catch {
    toggle.checked = !toggle.checked;
    error.textContent = 'Chưa lưu được lựa chọn. Vui lòng thử lại.';
    error.hidden = false;
  } finally { toggle.disabled = false; }
});
document.querySelector('#refresh').addEventListener('click', () => refresh());
usageToggle.addEventListener('change', async () => {
  error.hidden = true;
  usageToggle.disabled = true;
  try {
    await chrome.storage.local.set({ [usageSetting]: usageToggle.checked });
    await activeMessage({ type: 'dnminh:smooth-chat:usage-toggle', enabled: usageToggle.checked }).catch(() => null);
    usageStatus.textContent = usageToggle.checked
      ? 'Đã bật. Chỉ số được lưu trên máy khi cuộc trò chuyện có mã trong địa chỉ. Nội dung lời nhắn không được lưu.'
      : 'Đã tắt đọc và đếm nội dung. Các số liệu cũ vẫn có thể xuất hoặc xóa.';
  } catch {
    usageToggle.checked = !usageToggle.checked;
    error.textContent = 'Chưa lưu được lựa chọn ước tính. Vui lòng thử lại.';
    error.hidden = false;
  } finally { usageToggle.disabled = false; }
});

function metadataRecords(stored) {
  return Object.entries(stored).filter(([key, record]) => key.startsWith(recordPrefix)
    && record?.measurement === 'loaded-content' && record?.confidence === 'estimated'
    && record?.channel === 'chatgpt-web' && /^sha256:[a-f0-9]{64}$/.test(record?.sessionId)
    && typeof record.timestamp === 'string' && Number.isFinite(Date.parse(record.timestamp))
    && Number.isSafeInteger(record.inputTokens) && record.inputTokens >= 0
    && Number.isSafeInteger(record.outputTokens) && record.outputTokens >= 0)
    .map(([, record]) => ({ id: 'loaded-content-v1', channel: 'chatgpt-web', sessionId: record.sessionId,
      timestamp: record.timestamp, inputTokens: record.inputTokens, outputTokens: record.outputTokens,
      cachedInputTokens: 0, confidence: 'estimated', measurement: 'loaded-content', method: 'chars-div-4-v1',
      unit: 'tokens', evidence: 'local-dom', provenance: 'DNMINH Chat mượt — nội dung đã tải' }))
    .sort((a, b) => String(b.timestamp).localeCompare(String(a.timestamp))).slice(0, 200);
}

exportButton.addEventListener('click', async () => {
  error.hidden = true;
  exportButton.disabled = true;
  try {
    const latest = usageToggle.checked
      ? await activeMessage({ type: 'dnminh:smooth-chat:usage-snapshot' }).catch(() => null) : null;
    const records = metadataRecords(await chrome.storage.local.get(null));
    if (!records.length) {
      usageStatus.textContent = 'Chưa có số liệu. Bật ước tính, mở cuộc trò chuyện ChatGPT đã lưu rồi xuất lại.';
      return;
    }
    const url = URL.createObjectURL(new Blob([JSON.stringify({ version: 1, records }, null, 2)], { type: 'application/json' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = 'DNMINH-uoc-tinh-noi-dung-' + new Date().toISOString().slice(0, 10) + '.json';
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    usageStatus.textContent = `Đã tạo tệp gồm ${records.length.toLocaleString('vi-VN')} cuộc trò chuyện. `
      + (latest ? 'Đã cập nhật tab hiện tại. ' : 'Dùng số liệu đã lưu; tab hiện tại chưa có bản chụp mới. ')
      + 'Nhập tệp trong Quản lý phiên của app.';
  } catch {
    error.textContent = 'Chưa xuất được số liệu. Vui lòng thử lại.';
    error.hidden = false;
  } finally { exportButton.disabled = false; }
});

clearButton.addEventListener('click', async () => {
  error.hidden = true;
  clearButton.disabled = true;
  try {
    // Disable first so ongoing streaming cannot immediately recreate records.
    await chrome.storage.local.set({ [usageSetting]: false });
    usageToggle.checked = false;
    await activeMessage({ type: 'dnminh:smooth-chat:usage-toggle', enabled: false }).catch(() => null);
    const keys = Object.keys(await chrome.storage.local.get(null)).filter((key) => key.startsWith(recordPrefix));
    if (keys.length) await chrome.storage.local.remove(keys);
    usageStatus.textContent = 'Đã tắt ước tính và xóa số liệu đã lưu trên máy. Lịch sử ChatGPT vẫn được giữ nguyên.';
  } catch {
    error.textContent = 'Chưa xóa được toàn bộ số liệu. Vui lòng thử lại.';
    error.hidden = false;
  } finally { clearButton.disabled = false; }
});

chrome.storage.local.get({ [setting]: true, [usageSetting]: false }).then((settings) => {
  toggle.checked = settings[setting] === true;
  usageToggle.checked = settings[usageSetting] === true;
  return refresh();
}).catch(() => {
  toggle.checked = false;
  error.textContent = 'Chưa đọc được cài đặt. Hãy đóng và mở lại tiện ích.';
  error.hidden = false;
});
