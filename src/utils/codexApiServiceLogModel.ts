export interface CodexApiServiceLogModelInput {
  modelId?: string | null;
  requestedModel?: string | null;
  upstreamModel?: string | null;
}

export interface CodexApiServiceLogModelPair {
  /** Model the client asked for, shown on the first line. */
  requestedModel: string;
  /** Upstream model on the second line, also when both are equal; empty if not recorded. */
  upstreamModel: string;
}

const trimmed = (value: string | null | undefined): string => (value ?? "").trim();

/**
 * Always returns the upstream model, also when it equals the requested one, so the log confirms the forwarding.
 * Empty only for records without it; the caller then shows one line.
 */
export function resolveCodexApiServiceLogModelPair(
  event: CodexApiServiceLogModelInput,
): CodexApiServiceLogModelPair {
  const requestedModel = trimmed(event.requestedModel) || trimmed(event.modelId) || "--";
  const upstreamModel = trimmed(event.upstreamModel);
  return { requestedModel, upstreamModel };
}
