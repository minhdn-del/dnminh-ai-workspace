type Kept = {id: string; draft?: string; queuedMessages?: {text: string}[]};
export type Drafts = Record<string, {draft: string; queue: string[]}>;
export function packDrafts(_sessions: Kept[]) { return ''; }
export function unpackDrafts(_text: string): Drafts { return {}; }
