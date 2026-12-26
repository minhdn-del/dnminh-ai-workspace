import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';
import type { LogSnapshot } from '../services/logService';

type Element = { type: unknown; props: Record<string, unknown> & { onClick?: () => void } };
const line = (text: string) => `2026-12-27T01:23:45.678+07:00  INFO ${text}\n`;

function nodes(tree: unknown): Element[] {
  if (Array.isArray(tree)) return tree.flatMap(nodes);
  if (typeof tree !== 'object' || tree === null || !('props' in tree)) return [];
  const node = tree as Element;
  return [node, ...nodes(node.props.children)];
}

test('unchanged log polls preserve visible and cleared output, while refresh fetches the full tail', async () => {
  const snapshot: LogSnapshot = {
    log_dir_path: '/logs',
    log_file_path: '/logs/app.log',
    log_file_name: 'app.log',
    content: line('first line'),
    content_revision: 'first',
    line_limit: 200,
    file_size: 11,
    modified_at_ms: null,
    available_files: [],
  };
  const revisions: Array<string | undefined> = [];
  let poll: (() => void) | undefined;
  const h = loadHookModule(new URL('./LogViewer.tsx', import.meta.url), {
    'react-i18next': { useTranslation: () => ({ t: (key: string) => key }) },
    '../ui': { Button: 'button', Card: 'section', Segmented: 'segmented', Select: 'select-box' },
    '../hooks/useLogContentFilter': {
      useLogContentFilter: (_open: boolean, { content }: { content: string }) => ({ content }),
    },
    '../services/logService': {
      async getLogSnapshot(_name?: string, _limit?: number, known?: string) {
        revisions.push(known);
        return { ...snapshot, content: known === snapshot.content_revision ? null : snapshot.content };
      },
    },
  }, {
    window: {
      setInterval(callback: () => void) { poll = callback; return 1; },
      clearInterval() { poll = undefined; },
    },
  });
  const displayed = () => {
    const rows = nodes(h.flush()).filter(({ props }) => props.className === 'log-line' && props['data-level']);
    return rows.map((row) => nodes(row).find(({ type }) => type === 'span')?.props.children);
  };
  const click = (label: string) => {
    const button = nodes(h.flush()).find(({ type, props }) =>
      type === 'button' && [props.children].flat().includes(label));
    assert.ok(button?.props.onClick);
    button.props.onClick();
  };

  h.render(() => h.exports.LogViewer());
  await settlePromises();
  assert.deepEqual(displayed(), ['first line']);
  poll?.();
  await settlePromises();
  assert.deepEqual(displayed(), ['first line']);

  click('logViewer.clear');
  poll?.();
  await settlePromises();
  assert.deepEqual(displayed(), []);
  snapshot.content = line('first line') + line('second line');
  snapshot.content_revision = 'second';
  poll?.();
  await settlePromises();
  assert.deepEqual(displayed(), ['second line']);

  click('common.refresh');
  await settlePromises();
  assert.deepEqual(revisions, [undefined, 'first', 'first', 'first', undefined]);
  h.unmount();
  assert.equal(poll, undefined);
  h.unmount();
});
