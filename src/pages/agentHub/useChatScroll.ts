import {useCallback,useEffect,useRef,useState} from 'react';
import {isReducedMotionEnabled} from '../../utils/reducedMotion';

/** Room left above an answer that rests on its first line. */
const LEAD=14;
const still=()=>document.hidden||isReducedMotionEnabled()||window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * Where a conversation rests. It follows what is new until the answer (`data-answer`) fills the
 * frame; then the first line stays where it is, to be read from the start. Someone who scrolls
 * away is left alone until they come back to the end.
 */
export function useChatScroll(paused:boolean,running:boolean){
  const box=useRef<HTMLDivElement>(null),flow=useRef<HTMLDivElement>(null);
  const state=useRef({
    /** The person is reading somewhere else. */
    free:false,
    /** The person asked for the end of the answer, not its start. */
    past:true,
    /** Where the last scroll made here left the view, to tell it from one of theirs. */
    put:0,frame:0,
  });
  const [away,setAway]=useState(false);
  const follow=useCallback(()=>{
    const el=box.current,now=state.current;
    if(!el)return;
    const end=el.scrollHeight-el.clientHeight;
    if(!paused&&!now.free&&!now.frame){
      const answer=now.past?null:flow.current?.querySelector('[data-answer]');
      const top=answer?el.scrollTop+answer.getBoundingClientRect().top-el.getBoundingClientRect().top-LEAD:end;
      el.scrollTop=Math.min(end,top);
      now.put=el.scrollTop;
    }
    setAway(end-el.scrollTop>140);
  },[paused]);
  const onScroll=useCallback(()=>{
    const el=box.current,now=state.current;
    if(!el)return;
    const left=el.scrollHeight-el.clientHeight-el.scrollTop;
    setAway(left>140);
    if(now.frame||!now.free&&Math.abs(el.scrollTop-now.put)<2)return;
    now.free=left>=48;
    if(!now.free)now.past=true;
  },[]);
  /** A new message goes out: follow it, and rest on the first line of what comes back. */
  const begin=useCallback(()=>{
    Object.assign(state.current,{free:false,past:false});
    follow();
  },[follow]);
  const toEnd=useCallback(()=>{
    const el=box.current,now=state.current;
    if(!el)return;
    cancelAnimationFrame(now.frame);
    Object.assign(now,{free:false,past:true,frame:0});
    const goal=()=>el.scrollHeight-el.clientHeight;
    if(still()||goal()<=el.scrollTop)return follow();
    // A long way is covered from one screen before the end.
    const from=Math.max(el.scrollTop,goal()-el.clientHeight),began=performance.now();
    const step=(time:number)=>{
      const t=Math.min(1,Math.max(0,(time-began)/280));
      el.scrollTop=from+(goal()-from)*(1-(1-t)**3);
      now.frame=t<1?requestAnimationFrame(step):0;
      if(!now.frame)follow();
    };
    now.frame=requestAnimationFrame(step);
  },[follow]);
  useEffect(()=>{if(running)state.current.past=false},[running]);
  // A window that changes size, or an answer that grows, keeps the view where it rests.
  useEffect(()=>{
    if(typeof ResizeObserver==='undefined')return;
    const watch=new ResizeObserver(follow);
    if(box.current)watch.observe(box.current);
    if(flow.current)watch.observe(flow.current);
    return ()=>watch.disconnect();
  },[follow]);
  useEffect(()=>()=>cancelAnimationFrame(state.current.frame),[]);
  return {box,flow,away,follow,onScroll,begin,toEnd};
}
