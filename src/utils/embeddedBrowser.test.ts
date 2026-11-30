import assert from 'node:assert/strict';
import test from 'node:test';
import { embeddedBrowserErrorKey, nativeViewportBounds, sameEmbeddedBounds } from './embeddedBrowser';
import { nextEmbeddedRequestId } from '../services/embeddedBrowserService';

const rect = { x: 240, y: 120, width: 800, height: 560 };
const viewport = { width: 1280, height: 800 };

test('native viewport removes OS DPI scaling but preserves independent shell zoom', () => {
  assert.deepEqual(nativeViewportBounds(rect, viewport, 1, 1), rect);
  assert.deepEqual(nativeViewportBounds(rect, viewport, 1.5, 1.5), rect);
  assert.deepEqual(nativeViewportBounds(rect, viewport, 1.875, 1.5), { x: 300, y: 150, width: 1000, height: 700 });
  assert.deepEqual(nativeViewportBounds(rect, viewport, 0.75, 1.5), { x: 120, y: 60, width: 400, height: 280 });
});

test('native viewport clips at the actual shell viewport and hides invisible/tiny surfaces', () => {
  assert.deepEqual(nativeViewportBounds({ x: -10, y: 120, width: 900, height: 900 }, viewport, 1, 1),
    { x: 0, y: 120, width: 890, height: 680 });
  assert.equal(nativeViewportBounds({ ...rect, y: 780 }, viewport, 1, 1), null);
  assert.equal(nativeViewportBounds({ ...rect, x: 1500 }, viewport, 1, 1), null);
  assert.equal(nativeViewportBounds({ ...rect, width: 0 }, viewport, 1, 1), null);
});

test('invalid geometry cannot reach native positioning', () => {
  for (const value of [NaN, Infinity, -Infinity]) {
    assert.equal(nativeViewportBounds({ ...rect, width: value }, viewport, 1, 1), null);
    assert.equal(nativeViewportBounds(rect, viewport, value, 1), null);
    assert.equal(nativeViewportBounds(rect, viewport, 1, value), null);
  }
  assert.equal(nativeViewportBounds(rect, viewport, 0, 1), null);
  assert.equal(nativeViewportBounds(rect, viewport, 1, 0), null);
});

test('subpixel layout noise does not trigger native bounds IPC but real resize does', () => {
  assert.equal(sameEmbeddedBounds(null, rect), false);
  assert.equal(sameEmbeddedBounds(rect, { ...rect, x: rect.x + 0.1 }), true);
  assert.equal(sameEmbeddedBounds(rect, { ...rect, width: rect.width - 1 }), false);
});

test('request ordering survives equal clock ticks and system clock moving backwards', () => {
  const now = Date.now;
  try {
    Date.now = () => 100;
    const first = nextEmbeddedRequestId();
    const second = nextEmbeddedRequestId();
    Date.now = () => 50;
    const cleanupHide = nextEmbeddedRequestId();
    assert.ok(first < second && second < cleanupHide);
    assert.ok(Number.isSafeInteger(cleanupHide));
  } finally { Date.now = now; }
});

test('embedded errors expose translated codes without paths, origins or private detail', () => {
  assert.equal(embeddedBrowserErrorKey('AI_BROWSER_EMBEDDED_NATIVE: C:/private/profile'), 'aiBrowser.embedded.errors.runtime');
  assert.equal(embeddedBrowserErrorKey('AI_BROWSER_EMBEDDED_NOT_OPEN'), 'aiBrowser.embedded.errors.closed');
  assert.equal(embeddedBrowserErrorKey('AI_BROWSER_EMBEDDED_LIMIT'), 'aiBrowser.embedded.errors.limit');
  assert.equal(embeddedBrowserErrorKey('unexpected private output'), 'aiBrowser.embedded.errors.unknown');
});
