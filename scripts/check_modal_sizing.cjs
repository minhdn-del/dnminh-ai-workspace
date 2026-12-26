#!/usr/bin/env node
/**
 * Dialog sizing conflict check, so sizes never depend on the CSS load order.
 *
 * Background: the global `.modal { max-width: 560px }` and a component `.xxx-modal { max-width: … }`,
 * or two component classes (`.codex-add-modal` 480px and `.codex-oauth-binding-modal` 700px),
 * have the same specificity. The later one in the bundled CSS wins, so adding or removing a
 * CSS import silently changes a dialog size.
 *
 * Rules:
 * 1. The global base uses `:where(.modal)` with zero specificity, so a single component class always wins.
 * 2. One dialog root may carry **at most one sizing class without the `.modal.` prefix**.
 *    To beat a shared class such as `.codex-add-modal`, write the dialog's own rule as
 *    `.modal.<own-class>` (specificity 0,2,0, independent of load order).
 * 3. Dialog bodies must not use `overflow: visible` or `max-height: none`; overflowing content
 *    would push the title, close button or footer actions out of the viewport.
 *
 * Parsing: CSS blocks are matched by braces, at-rules such as `@media` are entered recursively,
 * and every class of a selector list (`.a, .b { … }`) is checked.
 *
 * Usage:
 *   node scripts/check_modal_sizing.cjs           # print possible conflicts (exit code 0)
 *   node scripts/check_modal_sizing.cjs --strict  # exit code 1 on a conflict (for CI)
 */

const fs = require("node:fs");
const path = require("node:path");

const repoRoot = path.resolve(__dirname, "..");
const sizeProps = ["width", "max-width", "min-width", "height", "max-height", "min-height"];
const structuralClasses = new Set([
  "modal",
  "modal-content",
  "modal-overlay",
  "modal-body",
  "modal-header",
  "modal-footer",
  "modal-close",
  "modal-tab",
  "modal-tabs",
  "modal-title",
]);

function walk(dir, extensions, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === "node_modules" || entry.name === "dist" || entry.name.startsWith(".")) {
      continue;
    }
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(full, extensions, out);
    } else if (extensions.some((ext) => entry.name.endsWith(ext))) {
      out.push(full);
    }
  }
  return out;
}

function hasSizeDeclaration(body) {
  return sizeProps.some((prop) =>
    new RegExp(`(^|[;{\\s])${prop}\\s*:`).test(body),
  );
}

function hasUnboundedMaxHeight(body) {
  return /(^|[;{\s])max-height\s*:\s*none/.test(body);
}

function hasVisibleOverflow(body) {
  return /(^|[;{\s])overflow(?:-y)?\s*:\s*visible/.test(body);
}

function isDialogBodySelector(selector) {
  return /(?:^|[\s>+~,.])\.[\w-]*(?:modal|dialog)(?:-body|__body)\b/.test(selector)
    || /(?:^|[\s>+~,.])\.modal-body\b/.test(selector);
}

/** Read the whole declaration block that matches `{`. */
function readBlock(text, start) {
  let depth = 1;
  let index = start;
  while (index < text.length) {
    if (text[index] === "{") {
      depth += 1;
    } else if (text[index] === "}") {
      depth -= 1;
      if (depth === 0) {
        return { body: text.slice(start, index), nextIndex: index + 1 };
      }
    }
    index += 1;
  }
  return { body: text.slice(start), nextIndex: text.length };
}

/**
 * Collect every style rule, entering at-rules (`@media` / `@supports` …) recursively.
 * Each rule keeps its at-rule condition so the report can say when a size only applies in a media query.
 */
function parseStyleRules(text, atRule = null, rules = []) {
  let buffer = "";
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    if (char === "{") {
      const header = buffer.trim();
      buffer = "";
      const { body, nextIndex } = readBlock(text, index + 1);
      if (header.startsWith("@")) {
        parseStyleRules(body, header, rules);
      } else if (header) {
        rules.push({ header, body, atRule });
      }
      index = nextIndex;
      continue;
    }
    if (char !== "}") {
      buffer += char;
    }
    index += 1;
  }
  return rules;
}

function collectSizedClasses() {
  const map = new Map();
  for (const file of walk(path.join(repoRoot, "src"), [".css"])) {
    const raw = fs
      .readFileSync(file, "utf8")
      .replace(/\/\*[\s\S]*?\*\//g, "");
    const relativeFile = path.relative(repoRoot, file);
    for (const rule of parseStyleRules(raw)) {
      const body = rule.body;
      if (!hasSizeDeclaration(body)) continue;
      // Check the whole selector list, not only its last line.
      for (const part of rule.header.split(",")) {
        const selector = part.trim();
        const simple = /^\.(\w[\w-]*)$/.exec(selector);
        const prefixed = /^\.modal(?:-content)?\.(\w[\w-]*)$/.exec(selector);
        const className = simple ? simple[1] : prefixed ? prefixed[1] : null;
        if (!className) continue;
        const previous = map.get(className) ?? {
          sized: false,
          prefixed: false,
          file: relativeFile,
          mediaOnly: true,
        };
        map.set(className, {
          sized: true,
          prefixed: previous.prefixed || Boolean(prefixed),
          file: relativeFile,
          files: [...new Set([...(previous.files ?? []), relativeFile])],
          unbounded: previous.unbounded || hasUnboundedMaxHeight(body),
          mediaOnly: previous.mediaOnly && Boolean(rule.atRule),
        });
      }
    }
  }
  return map;
}

function collectDialogRoots(sizedClasses) {
  const roots = [];
  for (const file of walk(path.join(repoRoot, "src"), [".tsx"])) {
    const raw = fs.readFileSync(file, "utf8");
    for (const match of raw.matchAll(/className=(?:"([^"]+)"|\{`([^`]+)`\})/g)) {
      const text = match[1] ?? match[2] ?? "";
      if (!/(^|\s|\{)(modal|modal-content)(\s|$|\})/.test(text)) continue;
      const tokens = text.match(/[\w-]+/g) ?? [];
      const sized = [];
      for (const token of tokens) {
        if (structuralClasses.has(token)) continue;
        if (!/(modal|dialog|picker)/.test(token)) continue;
        const entry = sizedClasses.get(token);
        if (!entry) continue;
        sized.push({
          token,
          prefixed: entry.prefixed,
          files: entry.files ?? [],
          unbounded: Boolean(entry.unbounded),
          mediaOnly: Boolean(entry.mediaOnly),
        });
      }
      if (sized.length >= 2) {
        const unprefixed = sized.filter((item) => !item.prefixed);
        const prefixed = sized.filter((item) => item.prefixed);
        // The higher specificity tier decides. A tier with one class, or with all classes in one
        // CSS file (stable order inside a file), is not a conflict.
        const winningTier = prefixed.length > 0 ? prefixed : unprefixed;
        const winningFiles = new Set(winningTier.flatMap((item) => item.files));
        if (winningTier.length >= 2 && winningFiles.size >= 2) {
          roots.push({
            file: path.relative(repoRoot, file),
            classes: sized.map(
              (item) =>
                `${item.token}${item.prefixed ? " (prefixed)" : ""}${
                  item.mediaOnly ? " (media query only)" : ""
                }`,
            ),
            reason: "sizes of equal specificity are spread over several CSS files",
          });
        }
      }
      const unbounded = sized.filter((item) => item.unbounded);
      if (unbounded.length > 0) {
        roots.push({
          file: path.relative(repoRoot, file),
          classes: unbounded.map((item) => `${item.token} (max-height: none)`),
          reason: "the height is not limited by the viewport, the dialog may leave the window",
        });
      }
    }
  }
  const seen = new Set();
  return roots.filter((root) => {
    const key = `${root.file}:${root.reason}:${root.classes.join(",")}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

function collectUnsafeDialogBodies() {
  const risks = [];
  for (const file of walk(path.join(repoRoot, "src"), [".css"])) {
    const raw = fs
      .readFileSync(file, "utf8")
      .replace(/\/\*[\s\S]*?\*\//g, "");
    const relativeFile = path.relative(repoRoot, file);
    for (const rule of parseStyleRules(raw)) {
      const unsafeDeclarations = [];
      if (hasVisibleOverflow(rule.body)) {
        unsafeDeclarations.push("overflow: visible");
      }
      if (hasUnboundedMaxHeight(rule.body)) {
        unsafeDeclarations.push("max-height: none");
      }
      if (unsafeDeclarations.length === 0) continue;

      for (const part of rule.header.split(",")) {
        const selector = part.trim();
        if (!isDialogBodySelector(selector)) continue;
        risks.push({
          file: relativeFile,
          classes: [selector],
          reason: `the dialog body uses ${unsafeDeclarations.join(" / ")}`,
        });
      }
    }
  }
  return risks;
}

const sizedClasses = collectSizedClasses();
const conflicts = [
  ...collectDialogRoots(sizedClasses),
  ...collectUnsafeDialogBodies(),
];

if (conflicts.length === 0) {
  console.log("✅ No dialog sizing or scrolling risk found.");
  process.exit(0);
}

console.log(`⚠️  Found ${conflicts.length} dialog sizing or scrolling risks:`);
for (const conflict of conflicts) {
  console.log(`   - ${conflict.file}: ${conflict.classes.join(" + ")} (${conflict.reason})`);
}
console.log(
  "\nFix: 1) write the size as `.modal.<dialog-class>` (or exclude the dialog from the shared class with `:not(...)`), " +
    "so one dialog root has a single unprefixed sizing class; " +
    "2) replace `max-height: none` with a viewport limit such as `calc(100vh - …)` so the content scrolls and the title and footer stay reachable.",
);

if (process.argv.includes("--strict")) {
  process.exit(1);
}
