import type { ReactNode } from 'react';
import { Row } from './Row';
import { Switch } from './Switch';

export interface ToggleRowProps {
  title: string;
  subtitle?: ReactNode;
  tone?: 'muted' | 'active' | 'attention';
  leading?: ReactNode;
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  className?: string;
}

/** A setting with its switch at the end. */
export function ToggleRow({ title, checked, onCheckedChange, disabled, ...rest }: ToggleRowProps) {
  return (
    <Row
      {...rest}
      title={title}
      trailing={<Switch label={title} checked={checked} disabled={disabled} onCheckedChange={onCheckedChange} />}
    />
  );
}
