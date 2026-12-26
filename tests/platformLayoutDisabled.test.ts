import assert from "node:assert/strict";
import test from "node:test";

import { ALL_PLATFORM_IDS, type PlatformId } from "../src/types/platform.ts";
import {
  isPlatformDisabled,
  makePlatformEntryId,
  parsePlatformEntryId,
  resolveEntryIdForPlatform,
  usePlatformLayoutStore,
} from "../src/stores/usePlatformLayoutStore.ts";

// Platforms with their own section in the settings, matching the uses of PlatformSettingsSection
const SETTINGS_PLATFORM_IDS: PlatformId[] = ["antigravity", "claude_manager", "codex"];

function resetState() {
  usePlatformLayoutStore.setState({
    hiddenPlatformIds: [],
    disabledPlatformIds: [],
  } as never);
}

test("hidden and disabled are independent", () => {
  resetState();

  // Hidden only: automatic activity goes on
  usePlatformLayoutStore.getState().setHiddenPlatform("codex", true);
  assert.equal(isPlatformDisabled("codex"), false, "hiding must not mean disabling");

  // Disabled: automatic activity stops
  usePlatformLayoutStore.getState().setDisabledPlatform("codex", true);
  assert.equal(isPlatformDisabled("codex"), true);
});

test("disabling does not hide the platform entry", () => {
  resetState();

  usePlatformLayoutStore.getState().setDisabledPlatform("claude_manager", true);

  const state = usePlatformLayoutStore.getState();
  assert.equal(isPlatformDisabled("claude_manager"), true);
  assert.equal(
    state.hiddenPlatformIds.includes("claude_manager"),
    false,
    "disabling must not hide the platform from the layout",
  );
});

test("toggling disabled twice restores the enabled state", () => {
  resetState();

  const store = usePlatformLayoutStore.getState();
  store.toggleDisabledPlatform("antigravity");
  assert.equal(isPlatformDisabled("antigravity"), true);

  usePlatformLayoutStore.getState().toggleDisabledPlatform("antigravity");
  assert.equal(isPlatformDisabled("antigravity"), false);
});

test("a switch stored for a removed platform is ignored", () => {
  resetState();
  for (const id of ["windsurf", "github-copilot", "trae_solo_cn", "minimaxcode"]) {
    usePlatformLayoutStore.getState().setDisabledPlatform(id as PlatformId, true);
    assert.equal(isPlatformDisabled(id), false, id);
  }
  assert.deepEqual(usePlatformLayoutStore.getState().disabledPlatformIds, []);
});

test("re-enabling a disabled platform only clears that platform", () => {
  resetState();

  const store = usePlatformLayoutStore.getState();
  store.setDisabledPlatform("codex", true);
  usePlatformLayoutStore.getState().setDisabledPlatform("claude_manager", true);
  usePlatformLayoutStore.getState().setDisabledPlatform("codex", false);

  assert.equal(isPlatformDisabled("codex"), false);
  assert.equal(isPlatformDisabled("claude_manager"), true);
});

// A disabled platform's section must be hidden; this tests the store predicate behind it.
test("disabled set reflects every platform having an App Settings section", () => {
  resetState();

  const store = usePlatformLayoutStore.getState();
  for (const id of SETTINGS_PLATFORM_IDS) {
    store.setDisabledPlatform(id, true);
  }

  const disabled = new Set(usePlatformLayoutStore.getState().disabledPlatformIds);
  for (const id of SETTINGS_PLATFORM_IDS) {
    assert.equal(disabled.has(id), true, `${id} must be marked as disabled`);
  }
});

// A platform can be a single entry or the child of a group.
// The switch must work for both, or platforms in a group could not be reached.
test("only supported platforms resolve to reachable layout entries", () => {
  resetState();

  const { orderedEntryIds, platformGroups } = usePlatformLayoutStore.getState();
  for (const id of ALL_PLATFORM_IDS) {
    const entry = resolveEntryIdForPlatform(id, platformGroups);
    assert.ok(orderedEntryIds.includes(entry), `${id} → ${entry}`);
  }
  assert.equal(
    resolveEntryIdForPlatform("antigravity_ide", platformGroups),
    resolveEntryIdForPlatform("antigravity", platformGroups),
  );
});

// In the layout dialog entry.id is `platform:xxx`, while the store holds bare ids.
// Passing entry.id unchanged is silently ignored and the switch seems dead.
test("disabling via a prefixed entry id takes effect", () => {
  resetState();

  const entryId = makePlatformEntryId("claude_manager");
  assert.equal(entryId, "platform:claude_manager");

  const platformId = parsePlatformEntryId(entryId);
  assert.equal(platformId, "claude_manager");
  usePlatformLayoutStore.getState().setDisabledPlatform(platformId!, true);

  assert.deepEqual(usePlatformLayoutStore.getState().disabledPlatformIds, ["claude_manager"]);
  assert.equal(isPlatformDisabled("claude_manager"), true);

  // The UI shows the state by entry id, so both must match
  const rendered = new Set(
    usePlatformLayoutStore.getState().disabledPlatformIds.map(makePlatformEntryId),
  );
  assert.equal(rendered.has(entryId), true);
});

test("a raw entry id is rejected instead of silently dropped", () => {
  resetState();

  const before = [...usePlatformLayoutStore.getState().disabledPlatformIds];
  usePlatformLayoutStore.getState().setDisabledPlatform("platform:claude_manager" as PlatformId, true);

  // The former mistake: it must have no effect, so callers know they have to parse first
  const after = usePlatformLayoutStore.getState().disabledPlatformIds;
  assert.deepEqual(after, before);
  assert.equal(parsePlatformEntryId("group:codex-suite"), null);
});

// The switch of a group row controls all of it: ticked when every platform is on,
// unticked when one is off.
test("group-level enable reflects every member platform", () => {
  resetState();

  const codexGroup = { id: "custom-codex", name: "Codex", platformIds: ["codex", "codex_api_service"] as PlatformId[] };
  usePlatformLayoutStore.setState({ platformGroups: [codexGroup] });
  assert.ok(codexGroup, "Cần có nhóm Codex");

  // All enabled: the group is ticked
  assert.equal(
    codexGroup!.platformIds.every((id) => !isPlatformDisabled(id)),
    true,
  );

  // One member disabled: the group is unticked
  usePlatformLayoutStore.getState().setDisabledPlatform(codexGroup!.platformIds[0], true);
  assert.equal(
    codexGroup!.platformIds.every((id) => !isPlatformDisabled(id)),
    false,
  );
});
