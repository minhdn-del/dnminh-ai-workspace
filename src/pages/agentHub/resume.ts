export type Stop = {name?: string; summary?: string; where?: string; lines: string[]};
export function lastStop(_text: string): Stop { return {lines: []}; }
export function resumeMessage(_path: string) { return ''; }
