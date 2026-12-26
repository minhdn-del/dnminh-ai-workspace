import {useCallback,useEffect,useRef,useState} from 'react';
import {isReducedMotionEnabled} from '../../utils/reducedMotion';

/** Room left above an answer that rests on its first line. */
const LEAD=14;
/** How gently the view follows what is being written: most of the way in this many milliseconds. */
const SOFT=90;
const still=()=>document.hidden||isReducedMotionEnabled()||window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * Where a conversation rests. It follows what is new until the answer (`data-answer`) fills the
 * frame; then the first line stays where it is, to be read from the start. Someone who scrolls
 * away is left alone until they come back to the end. While the AI works the view glides after
 * new lines instead of stepping one line at a time.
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
    /** The glide after new lines, and when it last moved. */
    glide:0,at:0,
  });
  const live=useRef(running);live.current=running;
  const [away,setAway]=useState(false);
  const follow=useCallback(()=>{
    const el=box.current,now=state.current;
    if(!el)return;
    const end=el.scrollHeight-el.clientHeight;
    const rest=()=>{
      const answer=now.past?null:flow.current?.querySelector('[data-answer]');
      const top=answer?el.scrollTop+answer.getBoundingClientRect().top-el.getBoundingClientRect().top-LEAD:Infinity;
      return Math.min(el.scrollHeight-el.clientHeight,top);
    };
    const put=(top:number)=>{el.scrollTop=top;now.put=el.scrollTop};
    if(!paused&&!now.free&&!now.frame){
      const left=rest()-el.scrollTop;
      // Something above got shorter, or a whole conversation opened: the view is simply there.
      if(!live.current||left<2||left>el.clientHeight||still()){
        cancelAnimationFrame(now.glide);now.glide=0;put(el.scrollTop+left);
      }else if(!now.glide){
        now.at=performance.now();
        const step=(time:number)=>{
          now.glide=0;
          if(now.free||now.frame)return;
          const more=rest()-el.scrollTop,ms=Math.min(50,Math.max(1,time-now.at));
          now.at=time;
          if(more<1.5||more>el.clientHeight)return put(el.scrollTop+more);
          put(el.scrollTop+Math.max(1,more*(1-Math.exp(-ms/SOFT))));
          now.glide=requestAnimationFrame(step);
        };
        now.glide=requestAnimationFrame(step);
      }
    }
    setAway(end-el.scrollTop>140+(now.glide?el.clientHeight:0));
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
  // Their hand on the wheel or the scroll bar always wins over the glide.
  useEffect(()=>{
    const el=box.current;
    if(!el)return;
    const take=(e:Event)=>{
      const now=state.current;
      if(e instanceof WheelEvent?e.deltaY>=0||el.scrollTop<=0:e.type==='pointerdown'&&e.target!==el)return;
      cancelAnimationFrame(now.glide);now.glide=0;
      if(now.past||e instanceof WheelEvent)now.free=true;
    };
    const kinds=['wheel','pointerdown','touchmove'];
    for(const kind of kinds)el.addEventListener(kind,take,{passive:true});
    return ()=>{for(const kind of kinds)el.removeEventListener(kind,take)};
  },[]);
  useEffect(()=>()=>{cancelAnimationFrame(state.current.frame);cancelAnimationFrame(state.current.glide)},[]);
  return {box,flow,away,follow,onScroll,begin,toEnd};
}
