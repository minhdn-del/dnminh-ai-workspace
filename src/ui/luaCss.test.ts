import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

interface Block {
  prelude: string;
  body: string;
}

function readBlocks(source: string): Block[] {
  const blocks: Block[] = [];
  let depth = 0;
  let start = 0;
  let open = 0;
  for (let index = 0; index < source.length; index += 1) {
    if (source[index] === '{') {
      if (depth === 0) open = index;
      depth += 1;
    } else if (source[index] === '}') {
      depth -= 1;
      if (depth === 0) {
        blocks.push({ prelude: source.slice(start, open).trim(), body: source.slice(open + 1, index) });
        start = index + 1;
      }
    }
  }
  assert.equal(depth, 0, 'unbalanced braces');
  return blocks;
}

function declarations(body: string): [property: string, value: string][] {
  return body.split(';').map((line) => line.trim()).filter(Boolean).map((line) => {
    const colon = line.indexOf(':');
    return [line.slice(0, colon).trim(), line.slice(colon + 1).trim()];
  });
}

/** Splits a selector list without breaking the commas inside `:is(...)`. */
const selectors = (prelude: string) => prelude.split(/,(?![^(]*\))/).map((part) => part.trim());

const css = readFileSync(new URL('./lua.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const topLevel = readBlocks(css);
const keyframes = topLevel.filter((block) => block.prelude.startsWith('@keyframes'));
const rules = topLevel
  .filter((block) => !block.prelude.startsWith('@keyframes'))
  .flatMap((block) => (block.prelude.startsWith('@') ? readBlocks(block.body) : [block]));

test('only Popover, Dialog, Drawer and CommandPalette blur what is behind them', () => {
  const blurred = rules.filter((rule) => declarations(rule.body).some(
    ([property, value]) => property.endsWith('backdrop-filter') && value !== 'none',
  ));
  assert.ok(blurred.length > 0);
  for (const selector of blurred.flatMap((rule) => selectors(rule.prelude))) {
    assert.match(selector, /^\.l-(popover|dialog|drawer|palette)$/);
  }
});

test('keyframes only change transform and opacity', () => {
  assert.ok(keyframes.length > 0);
  for (const animation of keyframes) {
    for (const step of readBlocks(animation.body)) {
      for (const [property] of declarations(step.body)) {
        assert.ok(['transform', 'opacity'].includes(property), `${animation.prelude} changes ${property}`);
      }
    }
  }
});

test('every rule is tied to an l- class, so older screens are never restyled', () => {
  for (const selector of rules.flatMap((rule) => selectors(rule.prelude))) {
    assert.ok(selector.startsWith(':root') || /\.l-|\[class\^="l-"\]/.test(selector), selector);
  }
});
