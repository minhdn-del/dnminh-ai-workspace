import { useEffect, useState } from 'react';

/** Visibility of a kept-alive page, including window minimization. This only
 * controls UI reads; backend jobs and web conversations continue independently. */
export function usePageVisibility(active: boolean) {
  const [visible, setVisible] = useState(() => document.visibilityState !== 'hidden');
  useEffect(() => {
    if (!active) return;
    const update = () => setVisible(document.visibilityState !== 'hidden');
    update();
    document.addEventListener('visibilitychange', update);
    return () => document.removeEventListener('visibilitychange', update);
  }, [active]);
  return active && visible && document.visibilityState !== 'hidden';
}
