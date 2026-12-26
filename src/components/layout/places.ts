import type { Page } from '../../types/navigation';
import type { View } from '../../pages/agentHub/hub';

/** The entries of the side rail. */
export type Section = 'sessions' | 'work' | 'accounts' | 'browser' | 'tools' | 'settings';

/** Somewhere the app can take the user: a page, and for the Agent Hub also one of its views. */
export interface Place {
  id: string;
  section: Section;
  page: Page;
  view?: View;
  label: string;
  /** Other words people type when they look for it. */
  keywords?: string;
}

export const sectionLabels: Record<Section, string> = {
  sessions: 'Phiên',
  work: 'Việc',
  accounts: 'Tài khoản',
  browser: 'Trình duyệt',
  tools: 'Tiện ích',
  settings: 'Cài đặt',
};

export const places: readonly Place[] = [
  { id: 'sessions', section: 'sessions', page: 'agent-hub', view: 'agents', label: 'Phiên làm việc', keywords: 'agent hub cli chat dự án' },
  { id: 'activity', section: 'work', page: 'agent-hub', view: 'activity', label: 'Hoạt động', keywords: 'đang chạy tiến độ' },
  { id: 'board', section: 'work', page: 'agent-hub', view: 'board', label: 'Bảng việc', keywords: 'hàng chờ giao việc' },
  { id: 'review', section: 'work', page: 'agent-hub', view: 'review', label: 'Kết quả', keywords: 'nghiệm thu xong' },
  { id: 'plans', section: 'work', page: 'agent-hub', view: 'plans', label: 'Lịch', keywords: 'hẹn giờ hàng đợi chờ gửi' },
  { id: 'memory', section: 'work', page: 'agent-hub', view: 'memory', label: 'Ghi nhớ', keywords: 'ghi chú dùng chung quy ước' },
  { id: 'shop', section: 'work', page: 'agent-hub', view: 'shop', label: 'Cửa hàng', keywords: 'kinh doanh tra cứu kế toán báo cáo' },
  { id: 'usage', section: 'accounts', page: 'agent-hub', view: 'usage', label: 'Hạn mức', keywords: 'quota sử dụng còn lại' },
  { id: 'claude', section: 'accounts', page: 'claude', label: 'Claude', keywords: 'anthropic claude desktop claude code cli' },
  { id: 'codex', section: 'accounts', page: 'codex', label: 'Codex', keywords: 'openai chatgpt gpt' },
  { id: 'overview', section: 'accounts', page: 'overview', label: 'Antigravity', keywords: 'google gemini agy' },
  { id: 'codex-api', section: 'accounts', page: 'codex-api-service', label: 'Dịch vụ API', keywords: 'codex khóa api cổng máy này' },
  { id: 'tokens', section: 'accounts', page: 'token-usage', label: 'Token', keywords: 'mức dùng mô hình chi phí tiền thống kê' },
  { id: 'browser', section: 'browser', page: 'ai-browser', label: 'Trình duyệt AI', keywords: 'chatgpt web hồ sơ' },
  { id: 'tools', section: 'tools', page: 'agent-hub', view: 'connections', label: 'Tiện ích và MCP', keywords: 'plugin kết nối' },
  { id: 'settings', section: 'settings', page: 'settings', label: 'Cài đặt', keywords: 'tuỳ chọn giao diện sao lưu' },
];

/** Pages without a tab of their own, and the tab they are opened from. */
const openedFrom: Partial<Record<Page, string>> = {
  'antigravity-usage': 'overview',
  instances: 'overview',
  accounts: 'overview',
  dashboard: 'sessions',
  'codex-instances': 'codex',
  'claude-cli': 'claude',
};

const claudeAppKey = 'dnminh.workspace.claude-app';

/** Claude Desktop and Claude Code share one tab; it reopens on the one used last. */
export const claudePage = (): Page => (localStorage.getItem(claudeAppKey) === 'claude-cli' ? 'claude-cli' : 'claude');
export function rememberClaudePage(page: Page) {
  if (page === 'claude' || page === 'claude-cli') localStorage.setItem(claudeAppKey, page);
}

export const placesIn = (section: Section): Place[] => places.filter((place) => place.section === section);

/** Where the next screen comes in from, in pixels: along the rail between sections, along the tabs inside one. */
export function entryFrom(from: Place, to: Place): [x: number, y: number] {
  const step = Math.sign(places.indexOf(to) - places.indexOf(from)) * 18;
  return from.section === to.section ? [step, 0] : [0, step];
}

/** Which place the app is showing. */
export function placeOf(page: Page, view: View): Place {
  const id = openedFrom[page];
  return places.find((place) => (id ? place.id === id : place.page === page && (!place.view || place.view === view)))
    ?? places[0];
}
