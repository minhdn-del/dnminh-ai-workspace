import type {
  ClaudeDesktopGatewayConnectionMode,
  ClaudeDesktopGatewayModelMapping,
} from '../types/claude';

export type ClaudeDesktopGatewayAuthScheme = 'bearer' | 'x-api-key' | 'auto';
export type ClaudeDesktopGatewayApiKeyField = 'ANTHROPIC_AUTH_TOKEN' | 'ANTHROPIC_API_KEY';

export interface ClaudeDesktopGatewayProviderPreset {
  id: string;
  name: string;
  baseUrls: string[];
  authScheme: ClaudeDesktopGatewayAuthScheme;
  apiKeyField?: ClaudeDesktopGatewayApiKeyField;
  connectionMode: ClaudeDesktopGatewayConnectionMode;
  website?: string;
  apiKeyUrl?: string;
  isOfficial?: boolean;
  modelMappings: ClaudeDesktopGatewayModelMapping[];
}

export const CLAUDE_DESKTOP_GATEWAY_PROVIDER_CUSTOM_ID = 'custom';

export const CLAUDE_DESKTOP_GATEWAY_DEFAULT_MODELS = [
  'claude-opus-4-8',
  'claude-fable-5',
  'claude-opus-4-7',
  'claude-opus-4-6',
  'claude-sonnet-4-6',
  'claude-haiku-4-5',
] as const;

function uniqueNonEmpty(values: Array<string | null | undefined>): string[] {
  return Array.from(new Set(values.map((value) => value?.trim() ?? '').filter(Boolean)));
}

function createRoute(
  desktopModel: string,
  upstreamModel: string,
  options: { supports1m?: boolean } = {},
): ClaudeDesktopGatewayModelMapping {
  return {
    desktopModel,
    upstreamModel,
    ...(options.supports1m ? { supports1m: true } : {}),
  };
}

function directRoutes(
  models: readonly string[] = CLAUDE_DESKTOP_GATEWAY_DEFAULT_MODELS,
  options: { supports1m?: boolean } = {},
): ClaudeDesktopGatewayModelMapping[] {
  return uniqueNonEmpty([...models]).map((model) => ({
    desktopModel: model,
    upstreamModel: model,
    ...(options.supports1m ? { supports1m: true } : {}),
  }));
}

function roleMappedRoutes(
  sonnet: string,
  opus: string,
  haiku: string,
  options: { supports1m?: boolean } = {},
): ClaudeDesktopGatewayModelMapping[] {
  return [
    createRoute('claude-sonnet-4-6', sonnet, options),
    createRoute('claude-opus-4-8', opus, options),
    createRoute('claude-haiku-4-5', haiku, options),
  ].filter((mapping) => mapping.upstreamModel.trim());
}

export const CLAUDE_DESKTOP_GATEWAY_PROVIDER_PRESETS: readonly ClaudeDesktopGatewayProviderPreset[] = [
  {
    id: 'anthropic_official',
    name: 'Anthropic Official',
    baseUrls: ['https://api.anthropic.com'],
    authScheme: 'x-api-key',
    apiKeyField: 'ANTHROPIC_API_KEY',
    connectionMode: 'direct',
    website: 'https://www.anthropic.com',
    apiKeyUrl: 'https://console.anthropic.com/settings/keys',
    isOfficial: true,
    modelMappings: directRoutes(),
  },
  {
    id: 'openrouter',
    name: 'OpenRouter',
    baseUrls: ['https://openrouter.ai/api'],
    authScheme: 'bearer',
    connectionMode: 'local_mapping',
    website: 'https://openrouter.ai',
    apiKeyUrl: 'https://openrouter.ai/keys',
    modelMappings: roleMappedRoutes(
      'anthropic/claude-sonnet-4.6',
      'anthropic/claude-opus-4.8',
      'anthropic/claude-haiku-4.5',
      { supports1m: true },
    ),
  },
];

export function getDefaultClaudeDesktopGatewayProviderPresetId(): string {
  return 'anthropic_official';
}

export function findClaudeDesktopGatewayProviderPresetById(
  id?: string | null,
): ClaudeDesktopGatewayProviderPreset | null {
  if (!id) return null;
  return CLAUDE_DESKTOP_GATEWAY_PROVIDER_PRESETS.find((preset) => preset.id === id) ?? null;
}

export function inferClaudeDesktopGatewayApiKeyField(
  preset?: ClaudeDesktopGatewayProviderPreset | null,
  authScheme?: ClaudeDesktopGatewayAuthScheme | string | null,
): ClaudeDesktopGatewayApiKeyField {
  if (preset?.apiKeyField) return preset.apiKeyField;
  return authScheme?.trim().toLowerCase() === 'x-api-key'
    ? 'ANTHROPIC_API_KEY'
    : 'ANTHROPIC_AUTH_TOKEN';
}
