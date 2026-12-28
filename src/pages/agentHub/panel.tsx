import { useId, type ReactNode, type Ref } from 'react';
import { ChevronDown } from 'lucide-react';
import { Switch } from '../../ui';
import { changeSide, useSide } from './side';

/** One part of the panel under a heading that folds it away. */
export function Part({ name, title, note, children }: { name: string; title: string; note?: ReactNode; children: ReactNode }) {
  const { folded } = useSide(), id = useId();
  const shut = folded.includes(name);
  return (
    <section className="dn-part">
      <h3><button type="button" aria-expanded={!shut} aria-controls={id}
        onClick={() => changeSide((side) => ({ ...side, folded: shut ? side.folded.filter((x) => x !== name) : [...side.folded, name] }))}>
        {title}<ChevronDown aria-hidden="true" />{note !== undefined && <em>{note}</em>}</button></h3>
      <div id={id} hidden={shut}>{children}</div>
    </section>
  );
}
export const Line = ({ icon, name, more, value, tone, title, open, anchor, pick }: { icon: ReactNode; name: ReactNode;
  /** A second, quieter line under the name. */
  more?: string;
  value?: ReactNode; tone?: string; title?: string; open?: boolean; anchor?: Ref<HTMLButtonElement>; pick: () => void }) => (
  <button ref={anchor} type="button" className="dn-line-pick" title={title} aria-expanded={open} onClick={pick}>
    <i aria-hidden="true">{icon}</i><span>{name}{more && <small>{more}</small>}</span>{value && <small data-tone={tone}>{value}</small>}</button>
);
export const Choice = ({ icon, name, on, set }: { icon: ReactNode; name: string; on: boolean; set: (on: boolean) => void }) => (
  <label className="dn-line-pick"><i aria-hidden="true">{icon}</i><span>{name}</span><Switch label={name} checked={on} onCheckedChange={set} /></label>
);
export const More = ({ count, all, show }: { count: number; all: boolean; show: (all: boolean) => void }) => (
  <button type="button" className="dn-part-more" onClick={() => show(!all)}>{all ? 'Thu gọn' : 'Hiện thêm ' + count}</button>
);
