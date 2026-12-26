import { TitledSurface, type SheetProps } from './ModalSurface';

export type DrawerProps = SheetProps;

export function Drawer(props: DrawerProps) {
  return <TitledSurface {...props} variant="drawer" />;
}
