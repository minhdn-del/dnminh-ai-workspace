import { useId, useRef, type ComponentProps, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import clsx from 'clsx';
import { X } from 'lucide-react';
import { topModal } from '../hooks/modalStack';
import { useModalScrollLock } from '../hooks/useModalScrollLock';
import { Button } from './Button';
import { useLayer, usePresence } from './useLayer';

const ignoreClose = () => {};

export interface ModalControlProps {
  open: boolean;
  onClose: () => void;
  /** Set to false while work that must not be interrupted is running. */
  dismissible?: boolean;
}

interface ModalSurfaceProps extends Omit<ComponentProps<'div'>, 'ref'>, ModalControlProps {
  variant: 'dialog' | 'drawer' | 'palette';
}

/** Scrim, portal, focus and closing rules behind Dialog, Drawer and CommandPalette. */
export function ModalSurface({
  open,
  onClose,
  dismissible = true,
  variant,
  className,
  children,
  role = 'dialog',
  ...rest
}: ModalSurfaceProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const pressedScrimRef = useRef(false);
  const { mounted, closing } = usePresence(open);
  const close = dismissible ? onClose : ignoreClose;
  useLayer(panelRef, { open, onClose: close, modal: true });
  useModalScrollLock(open);

  if (!mounted) return null;
  return createPortal(
    <div
      className={`l-layer l-scrim l-scrim--${variant}`}
      data-closing={closing || undefined}
      inert={closing}
      onPointerDown={(event) => {
        // Decided on press: a text selection released outside must not close the
        // dialog, and a press that dismisses a popover above it must not either.
        pressedScrimRef.current = event.target === event.currentTarget
          && topModal(window)?.node() === panelRef.current;
      }}
      onClick={(event) => {
        // React bubbles through portals; keep clicks away from the card that opened this.
        event.stopPropagation();
        const dismiss = pressedScrimRef.current && event.target === event.currentTarget;
        pressedScrimRef.current = false;
        if (dismiss) close();
      }}
    >
      <div
        {...rest}
        ref={panelRef}
        className={clsx(`l-${variant}`, className)}
        role={role}
        aria-modal="true"
        tabIndex={-1}
        data-l-layer=""
      >
        {children}
      </div>
    </div>,
    document.body,
  );
}

export interface SheetProps
  extends Omit<ComponentProps<'div'>, 'ref' | 'title' | 'role'>, ModalControlProps {
  title: ReactNode;
  description?: ReactNode;
  footer?: ReactNode;
  /** Accessible name of the close button. Without it no close button is shown. */
  closeLabel?: string;
}

interface TitledSurfaceProps extends SheetProps {
  variant: 'dialog' | 'drawer';
  role?: 'dialog' | 'alertdialog';
}

/** Heading, scrolling body and fixed footer shared by Dialog and Drawer. */
export function TitledSurface({
  title,
  description,
  footer,
  closeLabel,
  dismissible = true,
  children,
  ...surface
}: TitledSurfaceProps) {
  const id = useId();
  const titleId = `${id}-title`;
  const descriptionId = `${id}-description`;
  return (
    <ModalSurface
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      dismissible={dismissible}
      {...surface}
    >
      <header className="l-sheet__head">
        <div className="l-sheet__heading">
          <h2 id={titleId} className="l-sheet__title">{title}</h2>
          {description && (
            <p id={descriptionId} className="l-sheet__description">{description}</p>
          )}
        </div>
        {closeLabel && (
          <Button
            variant="quiet"
            iconOnly
            aria-label={closeLabel}
            disabled={!dismissible}
            onClick={surface.onClose}
          >
            <X size={17} aria-hidden="true" />
          </Button>
        )}
      </header>
      <div className="l-sheet__body">{children}</div>
      {footer && <footer className="l-sheet__footer">{footer}</footer>}
    </ModalSurface>
  );
}
