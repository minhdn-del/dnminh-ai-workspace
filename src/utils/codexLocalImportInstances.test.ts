import assert from "node:assert/strict";
import test from "node:test";
import { buildCodexLocalImportInstanceOptions } from "./codexLocalImportInstances.ts";
import type { InstanceProfile } from "../types/instance.ts";

function instance(partial: Partial<InstanceProfile>): InstanceProfile {
  return {
    id: partial.id || "instance-1",
    name: partial.name || "Tài khoản công việc",
    userDataDir: partial.userDataDir || "/tmp/codex-instances/work",
    extraArgs: "",
    createdAt: 0,
    running: false,
    ...partial,
  } as InstanceProfile;
}

test("the default instance comes first in the candidate list", () => {
  const options = buildCodexLocalImportInstanceOptions([
    instance({ id: "__default__", name: "", isDefault: true }),
    instance({ id: "inst-b", name: "Phiên bản B" }),
    instance({ id: "inst-a", name: "Phiên bản A" }),
  ]);

  assert.deepEqual(
    options.map((option) => option.id),
    ["__default__", "inst-a", "inst-b"],
  );
  assert.equal(options[0].isDefault, true);
});

test("candidates keep the profile folder and running state so same-named instances can be told apart", () => {
  const options = buildCodexLocalImportInstanceOptions([
    instance({
      id: "inst-a",
      name: "Tài khoản công việc",
      userDataDir: "/tmp/codex-instances/work-a",
      running: true,
    }),
  ]);

  assert.equal(options.length, 1);
  assert.equal(options[0].userDataDir, "/tmp/codex-instances/work-a");
  assert.equal(options[0].running, true);
});

test("entries without an id are ignored", () => {
  const options = buildCodexLocalImportInstanceOptions([
    instance({ id: "" }),
    instance({ id: "inst-a", name: "Phiên bản A" }),
  ]);

  assert.deepEqual(
    options.map((option) => option.id),
    ["inst-a"],
  );
});
