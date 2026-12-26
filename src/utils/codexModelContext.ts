import type { CodexExperimentalModelDefinition } from '../types/codex';
import modelTemplates from '../../resources/codex/codex_client_models.json';

/**
 * Known models use the context of the original template, Reserve that of Luna;
 * without a template the caller's fallback stays.
 */
export function getCodexModelContextTemplate(modelId: string) {
  const model = modelId.trim().toLowerCase();
  const slug = model === 'gpt-reserve' ? 'gpt-5.6-luna' : model;
  const template = modelTemplates.models.find((entry) => entry.slug === slug);
  if (!template) return undefined;
  const { context_window, max_context_window, auto_compact_token_limit } = template;
  if (!Number.isSafeInteger(context_window) || context_window <= 0 ||
      !Number.isSafeInteger(max_context_window) || max_context_window < context_window ||
      !Number.isSafeInteger(auto_compact_token_limit) || auto_compact_token_limit <= 0 ||
      auto_compact_token_limit >= context_window) {
    throw new Error(`Invalid context fields in codex_client_models.json: ${slug}`);
  }
  return { context_window, max_context_window, auto_compact_token_limit };
}

/** The compaction threshold is always 90% of the context (as in 1000000/900000). */
export const AUTO_COMPACT_PERCENT = 90;

/** Compaction threshold at 90%; NaN for an invalid context size. */
export function deriveAutoCompactTokenLimit(contextWindow: number): number {
  if (!Number.isSafeInteger(contextWindow) || contextWindow <= 0) {
    return Number.NaN;
  }
  return Math.floor((contextWindow * AUTO_COMPACT_PERCENT) / 100);
}

/** For forms: 90% of the context, or an empty string when the context is invalid. */
export function deriveAutoCompactTokenLimitInput(contextWindow: string): string {
  const derived = deriveAutoCompactTokenLimit(Number(contextWindow.trim()));
  return Number.isSafeInteger(derived) && derived > 0 ? String(derived) : '';
}

/**
 * Normalizes saved settings: a threshold that is missing, not positive or not below the context becomes 90%.
 * An invalid context stays and is reported by the caller.
 */
export function resolveStoredCompactLimitInput(
  contextWindow: number | null | undefined,
  compactLimit: number | null | undefined,
): string {
  const context = contextWindow ?? Number.NaN;
  const fallback = compactLimit === null || compactLimit === undefined ? '' : String(compactLimit);
  if (!Number.isSafeInteger(context) || context <= 0) {
    return fallback;
  }
  if (
    compactLimit === null ||
    compactLimit === undefined ||
    !Number.isSafeInteger(compactLimit) ||
    compactLimit <= 0 ||
    compactLimit >= context
  ) {
    return deriveAutoCompactTokenLimitInput(String(context));
  }
  return String(compactLimit);
}

export function validateModelContext(model: Pick<CodexExperimentalModelDefinition,
  'context_window' | 'auto_compact_token_limit'>): string | null {
  const context = model.context_window;
  const compact = model.auto_compact_token_limit;
  const prefix = 'codex.experimentalModelCatalog.models.validation.';
  if (context === undefined && compact === undefined) return null;
  if (context === undefined || compact === undefined) return prefix + 'contextPair';
  if (!Number.isSafeInteger(context) || context <= 0) return prefix + 'contextWindow';
  if (!Number.isSafeInteger(compact) || compact <= 0) return prefix + 'autoCompact';
  if (compact >= context) return prefix + 'autoCompactRange';
  return null;
}
