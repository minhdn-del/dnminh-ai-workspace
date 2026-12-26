import { useEffect, useLayoutEffect, useRef, type ComponentProps, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { cx } from './cx';
import { topModal } from '../hooks/modalStack';
import { placePopover, type PopoverPlacement } from './popoverPosition';
import { useLayer, usePresence } from './useLayer';

export interface PopoverProps extends Omit<ComponentProps<'div'>, 'ref'> {
  open: boolean;
  onClose: () => void;
  anchorRef: RefObject<HTMLElement | null>;
  label: string;
  /** Preferred side; it flips when there is not enough room. */
  placement?: PopoverPlacement;
}

export function Popover({
  open,
  onClose,
  anchorRef,
  label,
  placement = 'bottom-start',
  role = 'dialog',
  className,
  children,
  onClick,
  ...rest
}: PopoverProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const { mounted, closing } = usePresence(open);
  useLayer(panelRef, { open, onClose, modal: false });

  useLayoutEffect(() => {
    const panel = panelRef.current;
    if (!open || !panel) return;
    const place = () => {
      const anchor = anchorRef.current;
      if (!anchor) return;
      // offset sizes ignore the scale of the opening animation.
      const position = placePopover(
        anchor.getBoundingClientRect(),
        { width: panel.offsetWidth, height: panel.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        placement,
      );
      panel.style.left = `${position.left}px`;
      panel.style.top = `${position.top}px`;
      panel.dataset.side = position.side;
    };
    place();
    const resizes = new ResizeObserver(place);
    resizes.observe(panel);
    window.addEventListener('resize', place);
    window.addEventListener('scroll', place, true);
    return () => {
      resizes.disconnect();
      window.removeEventListener('resize', place);
      window.removeEventListener('scroll', place, true);
    };
  }, [open, placement, anchorRef]);

  useEffect(() => {
    const panel = panelRef.current;
    if (!open || !panel) return;
    const isOutside = (event: Event) => event.target instanceof Node
      && !panel.contains(event.target)
      && !anchorRef.current?.contains(event.target);
    let pressedOutside = false;
    const onPointerDown = (event: Event) => {
      pressedOutside = isOutside(event) && topModal(window)?.node() === panel;
    };
    // Closing on click rather than on press lets the pressed control take the focus
    // first, so focus returns to the opener only when nothing else asked for it.
    const onDocumentClick = (event: Event) => {
      if (pressedOutside && isOutside(event)) onCloseRef.current();
      pressedOutside = false;
    };
    document.addEventListener('pointerdown', onPointerDown, true);
    document.addEventListener('click', onDocumentClick, true);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown, true);
      document.removeEventListener('click', onDocumentClick, true);
    };
  }, [open, anchorRef]);

  if (!mounted) return null;
  return createPortal(
    <div
      {...rest}
      ref={panelRef}
      role={role}
      aria-label={label}
      tabIndex={-1}
      inert={closing}
      data-l-layer=""
      data-native-surface-overlay=""
      data-align={placement.endsWith('end') ? 'end' : 'start'}
      data-closing={closing || undefined}
      className={cx('l-layer', 'l-popover', className)}
      onClick={(event) => {
        // React bubbles through portals; keep clicks away from the opener's ancestors.
        event.stopPropagation();
        onClick?.(event);
      }}
    >
      {children}
    </div>,
    document.body,
  );
}
