import type { ReactNode } from 'react';
import { Dialog, Drawer } from '../../ui';
import './pop.css';

/** A dialog or a drawer of the hub. */
export function Pop({ title, description, footer, wide, drawer, children, close }: {
  title: string; description?: ReactNode; footer?: ReactNode;
  /** Room for two columns. */
  wide?: boolean;
  /** Slides in from the side: for settings and lists you go back and forth with. */
  drawer?: boolean;
  children: ReactNode; close: () => void;
}) {
  const Surface = drawer ? Drawer : Dialog;
  return (
    <Surface open title={title} description={description} footer={footer} closeLabel="Đóng" onClose={close}
      className={wide ? 'dn-wide' : undefined}>
      {children}
    </Surface>
  );
}
