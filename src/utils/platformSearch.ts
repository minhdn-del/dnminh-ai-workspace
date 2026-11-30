import type { PlatformId } from '../types/platform';

const aliases: Partial<Record<PlatformId, string>> = {
  claude_manager: 'Claude Code Claude Desktop Anthropic',
  codex: 'OpenAI ChatGPT',
  'github-copilot': 'GitHub Copilot',
};

function normalize(value: string): string {
  return value.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/đ/g, 'd').trim();
}

export function matchesPlatformSearch(query: string, id: PlatformId, label: string): boolean {
  const candidate = normalize(`${label} ${id} ${aliases[id] ?? ''}`);
  return normalize(query).split(/\s+/).every((term) => candidate.includes(term));
}

export function matchesAiBrowserSearch(query: string, label: string): boolean {
  const candidate = normalize(`${label} AI Browser ChatGPT Chrome Edge trình duyệt hồ sơ tài khoản`);
  return normalize(query).split(/\s+/).every((term) => candidate.includes(term));
}
