import type { ClaudeApiProviderPreset } from './claudeProviderPresets';

/** Initial form values of a provider preset: edited values first, then the defaults. */
export function getClaudeApiProviderTemplateInitialValues(
  preset?: ClaudeApiProviderPreset | null,
): Record<string, string> {
  return Object.fromEntries(
    Object.entries(preset?.templateValues ?? {}).map(([key, config]) => [
      key,
      config.editorValue ?? config.defaultValue ?? '',
    ]),
  );
}

/** Replaces the placeholders in the provider's environment variables with the form values. */
export function applyClaudeApiProviderTemplateValue(
  value: string,
  templateValues: Record<string, string>,
): string {
  return value.replace(/\$\{([A-Z0-9_]+)\}/g, (matched, key: string) => templateValues[key] ?? matched);
}

/** Extra environment variables of a provider preset, for saving an account and for launching. */
export function resolveClaudeApiProviderExtraEnv(
  preset: ClaudeApiProviderPreset | null | undefined,
  templateValues: Record<string, string>,
): Record<string, string> | null {
  const entries = Object.entries(preset?.extraEnv ?? {}).map(([key, value]) => [
    key,
    applyClaudeApiProviderTemplateValue(value, templateValues),
  ]);
  return entries.length > 0 ? Object.fromEntries(entries) : null;
}
