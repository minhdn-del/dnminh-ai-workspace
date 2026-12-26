import {memo,useEffect,useLayoutEffect,useRef,useState} from 'react';
import {isReducedMotionEnabled} from '../../utils/reducedMotion';
import {tokenize} from './chatMarkdown';
import {cutAt,liveText,revealed,settled,splitBlocks,watchLiveText,type Blocks} from './liveText';
import {renderTokens,Writing} from './Message';

const plain=()=>document.hidden||isReducedMotionEnabled()||window.matchMedia('(prefers-reduced-motion: reduce)').matches;
/** Drawn at most this often. A faster screen would only be given the same letters in smaller steps. */
const FRAME=14;

/** What has arrived, handed out at an even pace. The clumps it came in are not seen. */
function useEvenText(id:string){
  const [shown,show]=useState(()=>liveText(id));
  const state=useRef({shown,frame:0,at:0});
  useEffect(()=>{
    const now=state.current;
    const put=(text:string)=>{now.shown=text;show(text)};
    const step=(time:number)=>{
      now.frame=0;
      const whole=liveText(id);
      const ms=now.at?time-now.at:16;
      if(ms>=FRAME){
        now.at=time;
        // Text that was taken back, such as a request to the Workspace, is not kept on screen.
        const here=now.shown.length;
        put(whole.slice(0,cutAt(whole,whole.startsWith(now.shown)?revealed(here,whole.length,Math.min(ms,60)):here)));
      }
      if(now.shown!==whole)now.frame=requestAnimationFrame(step);else now.at=0;
    };
    const wake=()=>{
      const whole=liveText(id);
      if(!whole||plain()){cancelAnimationFrame(now.frame);now.frame=0;now.at=0;put(whole)}
      else if(!now.frame&&now.shown!==whole)now.frame=requestAnimationFrame(step);
    };
    wake();
    const off=watchLiveText(id,wake);
    // Frames stop while the window is out of sight. Coming back, all of it is there.
    document.addEventListener('visibilitychange',wake);
    return ()=>{off();document.removeEventListener('visibilitychange',wake);cancelAnimationFrame(now.frame);now.frame=0};
  },[id]);
  return shown;
}

const Block=memo(function Block({raw}:{raw:string}){
  const tokens=tokenize(raw);
  return <>{tokens?renderTokens(tokens):raw}</>;
});
/** The answer while it is being written. Blocks that are finished are never drawn again. */
export const LiveAnswer=memo(function LiveAnswer({id,follow}:{id:string;follow:()=>void}){
  const text=settled(useEvenText(id));
  const last=useRef<Blocks>(undefined);
  const blocks=last.current=splitBlocks(text,last.current);
  useLayoutEffect(follow,[follow,text]);
  if(!text)return null;
  return <div className="dh-msg reply" data-answer=""><div className="dh-response dn-rich">
    {blocks.raw.map((raw,i)=><Writing.Provider key={i} value={i===blocks.raw.length-1}><Block raw={raw}/></Writing.Provider>)}
  </div></div>;
});
