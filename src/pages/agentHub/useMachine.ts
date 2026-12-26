import { useEffect, useState } from 'react';
import { sampleResources, type Resources } from './hub';

/** CPU and memory of this computer, read every few seconds while the window is in view. */
export function useMachine(): Resources | undefined {
  const [machine, set] = useState<Resources>();
  useEffect(() => {
    let active = true, pending = false;
    async function update() {
      if (pending || document.hidden) return;
      pending = true;
      try { const value = await sampleResources(); if (active) set(value); }
      catch { if (active) set(undefined); }
      finally { pending = false; }
    }
    void update();
    const timer = window.setInterval(update, 6000);
    document.addEventListener('visibilitychange', update);
    return () => { active = false; clearInterval(timer); document.removeEventListener('visibilitychange', update); };
  }, []);
  return machine;
}
