import assert from "node:assert/strict";
import test from "node:test";

import {
  CLAUDE_API_PROVIDER_PRESETS,
  findClaudeApiProviderPresetById,
  getDefaultClaudeApiProviderPresetId,
  inferClaudeApiKeyField,
} from "./claudeProviderPresets.ts";
import {
  CLAUDE_DESKTOP_GATEWAY_PROVIDER_PRESETS,
  findClaudeDesktopGatewayProviderPresetById,
  getDefaultClaudeDesktopGatewayProviderPresetId,
  inferClaudeDesktopGatewayApiKeyField,
} from "./claudeDesktopProviderPresets.ts";

test("only Anthropic, AWS Bedrock and OpenRouter are offered, starting with Anthropic", () => {
  assert.deepEqual(CLAUDE_API_PROVIDER_PRESETS.map((preset) => preset.id), [
    "anthropic_official", "openrouter", "aws_bedrock_aksk", "aws_bedrock_api_key",
  ]);
  assert.deepEqual(CLAUDE_DESKTOP_GATEWAY_PROVIDER_PRESETS.map((preset) => preset.id), [
    "anthropic_official", "openrouter",
  ]);
  assert.equal(getDefaultClaudeApiProviderPresetId(), "anthropic_official");
  assert.equal(getDefaultClaudeDesktopGatewayProviderPresetId(), "anthropic_official");
});

test("OpenRouter maps every Claude role", () => {
  const preset = findClaudeApiProviderPresetById("openrouter");
  assert.ok(preset);
  assert.equal(inferClaudeApiKeyField(preset), "ANTHROPIC_AUTH_TOKEN");
  assert.equal(preset.extraEnv?.ANTHROPIC_MODEL, "anthropic/claude-sonnet-4.6");
  const gateway = findClaudeDesktopGatewayProviderPresetById("openrouter");
  assert.ok(gateway);
  assert.equal(gateway.connectionMode, "local_mapping");
  assert.deepEqual(gateway.modelMappings.map((mapping) => mapping.upstreamModel), [
    "anthropic/claude-sonnet-4.6", "anthropic/claude-opus-4.8", "anthropic/claude-haiku-4.5",
  ]);
  assert.ok(gateway.modelMappings.every((mapping) => mapping.supports1m === true));
});

test("a saved account from a retired provider keeps the right key field", () => {
  assert.equal(findClaudeApiProviderPresetById("aigrow"), null);
  assert.equal(inferClaudeApiKeyField(null, "https://aigrow.gg"), "ANTHROPIC_AUTH_TOKEN");
  assert.equal(findClaudeDesktopGatewayProviderPresetById("aihubmix"), null);
  assert.equal(inferClaudeDesktopGatewayApiKeyField(null, "x-api-key"), "ANTHROPIC_API_KEY");
  assert.equal(inferClaudeDesktopGatewayApiKeyField(null, "bearer"), "ANTHROPIC_AUTH_TOKEN");
});
