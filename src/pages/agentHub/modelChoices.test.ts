import assert from 'node:assert/strict';
import test from 'node:test';
import { claudeFallback, claudeModelName, modelChoices, modelsOf, speedOf } from './modelChoices';

// What Claude Code 2.1.358 answers, as the app's own status hands it on.
const asked = [
  { id: 'default', label: 'Default (recommended)', resolved: 'claude-opus-5-6', base: true, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: [] },
  { id: 'opus', label: 'Opus', resolved: 'claude-opus-5-6', base: false, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: [] },
  { id: 'fable', label: 'Fable', resolved: 'claude-fable-5-2', base: false, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: ['fast'] },
  { id: 'sonnet', label: 'Sonnet', resolved: 'claude-sonnet-5-6', base: false, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: [] },
  { id: 'haiku', label: 'Haiku', resolved: 'claude-haiku-5-5', base: false, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: [] },
];
const claude = { kind: 'claude' as const, models: asked };

test('a Claude model is named with the version Claude Code resolves it to', () => {
  assert.equal(claudeModelName(asked[1]), 'Claude Opus 5.6');
  assert.equal(claudeModelName({ id: 'x', resolved: 'claude-haiku-5-5' }), 'Claude Haiku 5.5');
  assert.equal(claudeModelName({ id: 'x', resolved: 'claude-opus-4-1-20250805' }), 'Claude Opus 4.1');
  assert.equal(claudeModelName({ id: 'x', resolved: 'claude-sonnet-5-6[1m]' }), 'Claude Sonnet 5.6 [1m]');
  assert.equal(claudeModelName({ id: 'x', resolved: 'claude-opus-5' }), 'Claude Opus 5');
  // A shape the app does not know is shown as given, never guessed into a version.
  assert.equal(claudeModelName({ id: 'opus', label: 'Opus', resolved: 'some-other-name' }), 'Claude Opus');
  assert.equal(claudeModelName({ id: 'tuy-chinh', label: 'Custom (beta)' }), 'Custom (beta)');
  assert.equal(claudeModelName({ id: 'tuy-chinh' }), 'tuy-chinh');
  assert.equal(claudeModelName({ id: 'default', label: 'Default (recommended)' }), '');
});

test('the list Claude Code gives is used as it is, and the account default is one row, not two', () => {
  const chosen = modelChoices({ model: '' }, claude);
  assert.deepEqual(chosen.models.map((m) => [m.id, m.label]), [
    ['opus', 'Claude Opus 5.6'], ['fable', 'Claude Fable 5.2'], ['sonnet', 'Claude Sonnet 5.6'], ['haiku', 'Claude Haiku 5.5'],
  ]);
  assert.equal(chosen.base?.label, 'Claude Opus 5.6');
  assert.equal(chosen.label, 'Tự chọn mô hình');
  assert.deepEqual(chosen.efforts, ['low', 'medium', 'high', 'xhigh', 'max']);
  assert.deepEqual(chosen.speeds, []);
  const haiku = modelChoices({ model: 'haiku' }, claude);
  assert.equal(haiku.label, 'Claude Haiku 5.5');
  assert.deepEqual(haiku.efforts, ['low', 'medium', 'high', 'xhigh', 'max']);
  assert.deepEqual(modelChoices({ model: 'fable' }, claude).speeds, ['fast']);
  // A code typed by hand stays what was typed.
  const typed = modelChoices({ model: 'claude-opus-5-6[1m]' }, claude);
  assert.equal(typed.model, undefined);
  assert.equal(typed.label, 'claude-opus-5-6[1m]');
});

test('without an answer from Claude Code the fallback names no version and promises a fast mode only for Fable', () => {
  for (const models of [undefined, [], [{ label: 'no id' }], [null]]) {
    const list = modelsOf({ kind: 'claude' as const, models: models as never });
    assert.equal(list, claudeFallback);
  }
  assert.deepEqual(claudeFallback.map((m) => m.label), ['Claude Opus', 'Claude Sonnet', 'Claude Haiku', 'Claude Fable']);
  for (const m of claudeFallback) {
    assert.doesNotMatch(m.label, /\d/);
    assert.deepEqual(m.efforts, ['low', 'medium', 'high', 'xhigh', 'max']);
    assert.deepEqual(m.tiers, m.id === 'fable' ? ['fast'] : []);
  }
  assert.equal(modelChoices({ model: '' }, { kind: 'claude' as const }).base, undefined);
});

test('an entry with missing fields is still a usable row', () => {
  const list = modelsOf({ kind: 'claude' as const, models: [{ id: 'opus' }, { id: 'moi', label: 'Moi', resolved: 'claude-moi-7-1' }] as never });
  assert.deepEqual(list.map((m) => [m.id, m.label, m.efforts, m.tiers]), [['opus', 'opus', [], []], ['moi', 'Claude Moi 7.1', [], []]]);
});

test('a fast mode saved earlier is dropped once the model no longer offers it', () => {
  assert.equal(speedOf({ model: 'opus', speed: 'fast' }, claude), '');
  assert.equal(speedOf({ model: '', speed: 'fast' }, claude), '');
  assert.equal(speedOf({ model: 'fable', speed: 'fast' }, claude), 'fast');
  assert.equal(speedOf({ model: 'opus', speed: 'default' }, claude), 'default');
  assert.equal(speedOf({ model: 'opus', speed: '' }, claude), '');
  assert.equal(speedOf({ model: 'opus' }, claude), '');
  // Codex speeds are the tiers Codex itself listed, and are left alone here.
  assert.equal(speedOf({ model: 'gpt', speed: 'priority' }, { kind: 'codex' as const, models: [] }), 'priority');
});

test('Codex keeps the list its own model/list gave', () => {
  const codex = { kind: 'codex' as const, models: [{ id: 'gpt-6.3-astra', label: 'GPT-6.3 Astra', base: true, efforts: ['low', 'ultra', 'persistent'], tiers: ['fast', 'priority'] }] };
  const chosen = modelChoices({ model: '' }, codex);
  assert.deepEqual(chosen.models, codex.models);
  assert.deepEqual(chosen.efforts, ['low', 'ultra', 'persistent']);
  assert.deepEqual(chosen.speeds, ['priority']);
});
