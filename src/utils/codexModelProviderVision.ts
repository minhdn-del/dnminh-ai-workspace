import modelCatalog from "../../resources/codex/models.json";
import codexCatalog from "../../resources/codex/codex_client_models.json";
import {
  DEEPSEEK_API_PROVIDER_ID,
  resolveCodexApiProviderPresetId,
} from "./codexProviderPresets";

export interface CodexModelProviderVisionInput {
  baseUrl: string;
  supportsVision?: boolean;
  modelCapabilities?: Record<string, { supportsVision?: boolean }>;
  modelCatalog?: string[];
}

export function resolveProviderModelVisionState(
  modelId: string,
  states: Record<string, boolean> | undefined,
  providerDefault = false,
): boolean {
  return states?.[modelId.trim().toLowerCase()] ??
    (providerDefault || providerModelDefaultsToVisionInput(modelId));
}

/** Complete ability table from the catalog; explicit model values win over provider and model defaults. */
export function buildProviderModelVisionCapabilities(
  modelText: string,
  states: Record<string, boolean>,
  modelCatalog: string[] = [],
  providerDefault = false,
): Record<string, { supportsVision: boolean }> {
  const capabilities: Record<string, { supportsVision: boolean }> = {};
  if (modelCatalog.length > 0) {
    for (const model of modelCatalog) {
      const key = model.trim().toLowerCase();
      if (!key) continue;
      capabilities[key] = {
        supportsVision: resolveProviderModelVisionState(model, states, providerDefault),
      };
    }
    return capabilities;
  }
  for (const model of modelText.split(/[\n,]+/)) {
    const key = model.trim().toLowerCase();
    if (key) capabilities[key] = { supportsVision: true };
  }
  for (const [model, supportsVision] of Object.entries(states)) {
    const key = model.trim().toLowerCase();
    if (key) capabilities[key] = { supportsVision };
  }
  return capabilities;
}

/**
 * Default vision support, the same rule as `codex_account::model_defaults_to_vision_input` in Rust:
 * the full model id is looked up in the built-in Codex and provider catalogs; it needs an image input type.
 * Unknown models default to false. A prefix such as `openai/gpt-5.6-sol` is allowed; explicit settings win.
 */
export function providerModelDefaultsToVisionInput(modelId: string): boolean {
  const normalized = (modelId ?? "").trim().toLowerCase();
  const name = normalized.split("/").pop() ?? "";
  const codexModel = codexCatalog.models.find((model) => model.slug === name);
  if (codexModel) return codexModel.input_modalities?.includes("image") === true;
  return Object.values(modelCatalog).some((models) =>
    models.some((model) =>
      model.id.trim().toLowerCase() === name &&
      "supportedInputModalities" in model &&
      model.supportedInputModalities?.includes("image") === true,
    ),
  );
}

/**
 * Before v1.3.49 the vision switch belonged to the provider, now it is set per model. An old provider may only have
 * `supportsVision`, and the gateway would drop `input_image` (issue #2535).
 *
 * Expands the old switch to the models and returns whether anything changed; the caller saves it.
 * Official DeepSeek has its own defaults and is left out.
 */
export function expandLegacyProviderVisionCapabilities(
  provider: CodexModelProviderVisionInput,
): boolean {
  if (provider.supportsVision !== true) return false;
  if (resolveCodexApiProviderPresetId(provider.baseUrl) === DEEPSEEK_API_PROVIDER_ID) {
    return false;
  }
  const catalog = provider.modelCatalog ?? [];
  if (catalog.length === 0) return false;

  const next: Record<string, { supportsVision?: boolean }> = {
    ...(provider.modelCapabilities ?? {}),
  };
  let changed = false;
  for (const rawModel of catalog) {
    const key = rawModel.trim().toLowerCase();
    if (!key || Object.prototype.hasOwnProperty.call(next, key)) continue;
    next[key] = { supportsVision: true };
    changed = true;
  }
  if (!changed) return false;
  provider.modelCapabilities = next;
  return true;
}

/** Expands catalog and defaults of other providers into a complete, saved ability table. */
export function materializeProviderModelVisionCapabilities(
  provider: CodexModelProviderVisionInput,
): boolean {
  if (resolveCodexApiProviderPresetId(provider.baseUrl) === DEEPSEEK_API_PROVIDER_ID) {
    return false;
  }
  const catalog = provider.modelCatalog ?? [];
  if (catalog.length === 0) return false;
  const states = Object.fromEntries(
    Object.entries(provider.modelCapabilities ?? {}).map(([model, capability]) => [
      model.trim().toLowerCase(),
      capability.supportsVision === true,
    ]),
  );
  const next = buildProviderModelVisionCapabilities(
    "",
    states,
    catalog,
    provider.supportsVision === true,
  );
  const previous = provider.modelCapabilities ?? {};
  const changed =
    Object.keys(previous).length !== Object.keys(next).length ||
    Object.entries(next).some(
      ([model, capability]) => previous[model]?.supportsVision !== capability.supportsVision,
    );
  if (!changed) return false;
  provider.modelCapabilities = next;
  return true;
}
