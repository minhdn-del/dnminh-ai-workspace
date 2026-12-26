import {X} from 'lucide-react';
import {Button} from '../../ui';
import type {Next} from './workspace';

/** What the AI ends with: a recap, one question, and answers that are sent as they are written. */
export function NextStep({next,send,hide}:{next:Next;send:(text:string)=>void;hide:()=>void}){
  return <section className="dn-dock dn-next" aria-label="Bước tiếp theo">
    <p>{next.summary||next.ask}</p>
    <Button variant="quiet" iconOnly aria-label="Ẩn ô này" title="Ẩn ô này" onClick={hide}><X size={16} aria-hidden="true"/></Button>
    {next.summary&&next.ask&&<strong>{next.ask}</strong>}
    {/* The first answer is the one the AI recommends. It stands last, where the main button always is. */}
    {next.actions.length>0&&<div className="dn-dock-acts">{next.actions.map((label,i)=>
      <Button key={label} variant={i?i===1?'soft':'quiet':'primary'} onClick={()=>send(label)}>{label}</Button>).reverse()}</div>}
  </section>;
}
