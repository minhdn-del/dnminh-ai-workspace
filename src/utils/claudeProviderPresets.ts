export type ClaudeApiKeyField = 'ANTHROPIC_AUTH_TOKEN' | 'ANTHROPIC_API_KEY';

export interface ClaudeApiProviderTemplateValue {
  label: string;
  placeholder: string;
  defaultValue?: string;
  editorValue?: string;
}

export interface ClaudeApiProviderPreset {
  id: string;
  name: string;
  baseUrls: string[];
  apiKeyField: ClaudeApiKeyField;
  website?: string;
  apiKeyUrl?: string;
  isOfficial?: boolean;
  modelCatalog?: string[];
  extraEnv?: Record<string, string>;
  templateValues?: Record<string, ClaudeApiProviderTemplateValue>;
}

export const CLAUDE_API_PROVIDER_CUSTOM_ID = 'custom';

const CLAUDE_MODEL_ENV_KEYS = [
  'ANTHROPIC_MODEL',
  'ANTHROPIC_DEFAULT_HAIKU_MODEL',
  'ANTHROPIC_DEFAULT_SONNET_MODEL',
  'ANTHROPIC_DEFAULT_OPUS_MODEL',
] as const;

function uniqueNonEmpty(values: Array<string | null | undefined>): string[] {
  return Array.from(new Set(values.map((value) => value?.trim() ?? '').filter(Boolean)));
}

function createClaudeApiProviderPreset(
  input: Omit<ClaudeApiProviderPreset, 'baseUrls' | 'apiKeyField' | 'modelCatalog'> & {
    baseUrl?: string;
    baseUrls?: string[];
    apiKeyField?: ClaudeApiKeyField;
    modelCatalog?: string[];
  },
): ClaudeApiProviderPreset {
  const baseUrls = input.baseUrls ?? [input.baseUrl ?? ''];
  const modelCatalog =
    input.modelCatalog ??
    uniqueNonEmpty(CLAUDE_MODEL_ENV_KEYS.map((key) => input.extraEnv?.[key]));
  return {
    ...input,
    baseUrls,
    apiKeyField: input.apiKeyField ?? 'ANTHROPIC_AUTH_TOKEN',
    ...(modelCatalog.length > 0 ? { modelCatalog } : {}),
  };
}

function modelEnv(
  model: string,
  overrides: Partial<Record<(typeof CLAUDE_MODEL_ENV_KEYS)[number], string>> = {},
  extraEnv: Record<string, string> = {},
): Record<string, string> {
  return {
    ANTHROPIC_MODEL: model,
    ANTHROPIC_DEFAULT_HAIKU_MODEL: overrides.ANTHROPIC_DEFAULT_HAIKU_MODEL ?? model,
    ANTHROPIC_DEFAULT_SONNET_MODEL: overrides.ANTHROPIC_DEFAULT_SONNET_MODEL ?? model,
    ANTHROPIC_DEFAULT_OPUS_MODEL: overrides.ANTHROPIC_DEFAULT_OPUS_MODEL ?? model,
    ...extraEnv,
  };
}

export const CLAUDE_API_PROVIDER_PRESETS: readonly ClaudeApiProviderPreset[] = [
  {
    id: 'anthropic_official',
    name: 'Anthropic Official',
    baseUrls: [''],
    apiKeyField: 'ANTHROPIC_API_KEY',
    website: 'https://www.anthropic.com/claude-code',
    apiKeyUrl: 'https://console.anthropic.com/settings/keys',
    isOfficial: true,
  },
  createClaudeApiProviderPreset({
    id: 'openrouter',
    name: 'OpenRouter',
    baseUrl: 'https://openrouter.ai/api',
    website: 'https://openrouter.ai',
    apiKeyUrl: 'https://openrouter.ai/keys',
    extraEnv: modelEnv('anthropic/claude-sonnet-4.6', {
      ANTHROPIC_DEFAULT_HAIKU_MODEL: 'anthropic/claude-haiku-4.5',
      ANTHROPIC_DEFAULT_OPUS_MODEL: 'anthropic/claude-opus-4.8',
    }),
  }),
  createClaudeApiProviderPreset({
    id: 'aws_bedrock_aksk',
    name: 'AWS Bedrock (AKSK)',
    baseUrl: 'https://bedrock-runtime.${AWS_REGION}.amazonaws.com',
    website: 'https://aws.amazon.com/bedrock/',
    extraEnv: modelEnv('global.anthropic.claude-opus-4-8', {
      ANTHROPIC_DEFAULT_HAIKU_MODEL: 'global.anthropic.claude-haiku-4-5-20251001-v1:0',
      ANTHROPIC_DEFAULT_SONNET_MODEL: 'global.anthropic.claude-sonnet-4-6',
    }, {
      AWS_ACCESS_KEY_ID: '${AWS_ACCESS_KEY_ID}',
      AWS_SECRET_ACCESS_KEY: '${AWS_SECRET_ACCESS_KEY}',
      AWS_REGION: '${AWS_REGION}',
      CLAUDE_CODE_USE_BEDROCK: '1',
    }),
    templateValues: {
      AWS_REGION: { label: 'AWS Region', placeholder: 'us-west-2', editorValue: 'us-west-2' },
      AWS_ACCESS_KEY_ID: { label: 'Access Key ID', placeholder: 'AKIA...', editorValue: '' },
      AWS_SECRET_ACCESS_KEY: { label: 'Secret Access Key', placeholder: 'your-secret-key', editorValue: '' },
    },
  }),
  createClaudeApiProviderPreset({
    id: 'aws_bedrock_api_key',
    name: 'AWS Bedrock (API Key)',
    baseUrl: 'https://bedrock-runtime.${AWS_REGION}.amazonaws.com',
    website: 'https://aws.amazon.com/bedrock/',
    extraEnv: modelEnv('global.anthropic.claude-opus-4-8', {
      ANTHROPIC_DEFAULT_HAIKU_MODEL: 'global.anthropic.claude-haiku-4-5-20251001-v1:0',
      ANTHROPIC_DEFAULT_SONNET_MODEL: 'global.anthropic.claude-sonnet-4-6',
    }, {
      AWS_REGION: '${AWS_REGION}',
      CLAUDE_CODE_USE_BEDROCK: '1',
    }),
    templateValues: {
      AWS_REGION: { label: 'AWS Region', placeholder: 'us-west-2', editorValue: 'us-west-2' },
    },
  }),
];

export function findClaudeApiProviderPresetById(
  id?: string | null,
): ClaudeApiProviderPreset | null {
  if (!id) return null;
  return CLAUDE_API_PROVIDER_PRESETS.find((preset) => preset.id === id) ?? null;
}

export function normalizeClaudeApiProviderBaseUrl(value?: string | null): string | null {
  const trimmed = value?.trim() ?? '';
  if (!trimmed) return '';
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;
    return `${parsed.origin}${parsed.pathname}`.replace(/\/+$/, '');
  } catch {
    return null;
  }
}

export function inferClaudeApiKeyField(
  provider: ClaudeApiProviderPreset | null | undefined,
  baseUrl?: string | null,
): ClaudeApiKeyField {
  if (provider && provider.id !== CLAUDE_API_PROVIDER_CUSTOM_ID) {
    return provider.apiKeyField;
  }

  const normalizedBaseUrl = normalizeClaudeApiProviderBaseUrl(baseUrl);
  if (normalizedBaseUrl === '') {
    return 'ANTHROPIC_API_KEY';
  }
  if (normalizedBaseUrl === null) {
    return 'ANTHROPIC_AUTH_TOKEN';
  }

  try {
    const host = new URL(normalizedBaseUrl).hostname.toLowerCase();
    return host === 'api.anthropic.com' || host === 'api.claude.com'
      ? 'ANTHROPIC_API_KEY'
      : 'ANTHROPIC_AUTH_TOKEN';
  } catch {
    return 'ANTHROPIC_AUTH_TOKEN';
  }
}

export function getDefaultClaudeApiProviderPresetId(): string {
  return 'anthropic_official';
}
