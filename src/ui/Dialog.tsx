import { TitledSurface, type SheetProps } from './ModalSurface';

export interface DialogProps extends SheetProps {
  /** Use `alertdialog` when the dialog interrupts with a warning that needs an answer. */
  role?: 'dialog' | 'alertdialog';
}

export function Dialog(props: DialogProps) {
  return <TitledSurface {...props} variant="dialog" />;
}
