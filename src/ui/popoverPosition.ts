export type PopoverPlacement = 'top-start' | 'top-end' | 'bottom-start' | 'bottom-end';

interface Size {
  width: number;
  height: number;
}

interface AnchorBox extends Size {
  left: number;
  top: number;
}

export interface PopoverPosition {
  left: number;
  top: number;
  side: 'top' | 'bottom';
}

/** Viewport position next to the anchor, on the other side when the asked one is too short. */
export function placePopover(
  anchor: AnchorBox,
  panel: Size,
  viewport: Size,
  placement: PopoverPlacement,
  gap = 8,
  margin = 8,
): PopoverPosition {
  const roomAbove = anchor.top - gap - margin;
  const roomBelow = viewport.height - (anchor.top + anchor.height) - gap - margin;
  const wantsTop = placement.startsWith('top');
  const asked = wantsTop ? roomAbove : roomBelow;
  const other = wantsTop ? roomBelow : roomAbove;
  const flips = asked < panel.height && other > asked;
  const side = wantsTop !== flips ? 'top' : 'bottom';

  const top = side === 'top' ? anchor.top - gap - panel.height : anchor.top + anchor.height + gap;
  const left = placement.endsWith('start')
    ? anchor.left
    : anchor.left + anchor.width - panel.width;

  return {
    left: keepInside(left, panel.width, viewport.width, margin),
    top: keepInside(top, panel.height, viewport.height, margin),
    side,
  };
}

/** A panel larger than the viewport keeps its start edge visible. */
function keepInside(start: number, size: number, available: number, margin: number): number {
  return Math.max(margin, Math.min(start, available - size - margin));
}
