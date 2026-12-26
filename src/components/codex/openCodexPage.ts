const OPEN = 'codex:open-builtin-page';
let wanted: string | null = null;

/** Asks for a tab of the Codex page. The page may still be loading, so the request waits until the page takes it. */
export function openCodexPage(id: string): void {
  wanted = id;
  window.dispatchEvent(new Event(OPEN));
}

export function onCodexPageAsked(open: (id: string) => void): () => void {
  const take = () => {
    if (wanted === null) return;
    const id = wanted;
    wanted = null;
    open(id);
  };
  take();
  window.addEventListener(OPEN, take);
  return () => window.removeEventListener(OPEN, take);
}
