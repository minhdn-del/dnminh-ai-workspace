import assert from 'node:assert/strict';
import test from 'node:test';
import { MAIN_WINDOW_NAVIGABLE_PAGES } from '../../types/navigation';
import { rankCommands } from '../../ui/commandSearch';
import { entryFrom, placeOf, places, placesIn } from './places';

test('every page belongs to a section, and each Agent Hub view to its own place', () => {
  for (const page of MAIN_WINDOW_NAVIGABLE_PAGES) assert.ok(placeOf(page, 'agents'), page);
  assert.equal(placeOf('agent-hub', 'agents').section, 'sessions');
  for (const view of ['activity', 'board', 'review', 'plans', 'memory', 'shop'] as const) {
    assert.equal(placeOf('agent-hub', view).section, 'work', view);
  }
  assert.equal(placeOf('agent-hub', 'usage').section, 'accounts');
  assert.equal(placeOf('agent-hub', 'connections').section, 'tools');
  assert.equal(placeOf('antigravity-usage', 'agents').id, 'overview');
  // Claude Desktop and Claude Code are two choices on one tab.
  assert.equal(placeOf('claude-cli', 'agents').id, 'claude');
  // The hub keeps its last view while another page is open; that must not move the marker.
  assert.equal(placeOf('codex', 'board').id, 'codex');
});

test('a screen comes in from the side the user is heading to', () => {
  const at = (id: string) => places.find((place) => place.id === id)!;
  assert.deepEqual(entryFrom(at('activity'), at('review')), [18, 0]);
  assert.deepEqual(entryFrom(at('review'), at('activity')), [-18, 0]);
  assert.deepEqual(entryFrom(at('sessions'), at('settings')), [0, 18]);
  assert.deepEqual(entryFrom(at('settings'), at('usage')), [0, -18]);
});

test('places have distinct ids and every section leads somewhere', () => {
  assert.equal(new Set(places.map((place) => place.id)).size, places.length);
  for (const section of ['sessions', 'work', 'accounts', 'browser', 'tools', 'settings'] as const) {
    assert.ok(placesIn(section).length > 0, section);
  }
});

test('places are found by the words people use for them', () => {
  const first = (query: string) => rankCommands(places, query, 1)[0]?.id;
  assert.equal(first('cai dat'), 'settings');
  assert.equal(first('khoa api'), 'codex-api');
  assert.equal(first('chatgpt web'), 'browser');
  assert.equal(first('gemini'), 'overview');
  assert.equal(first('claude code'), 'claude');
  assert.equal(first('mcp'), 'tools');
  assert.equal(first('hen gio'), 'plans');
  assert.equal(first('ke toan'), 'shop');
  assert.equal(first('chi phi'), 'tokens');
});
