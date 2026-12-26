// Colours short, complete lines of code. All of it stays React text, including HTML.
const tokens = /(\/\/.*|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|\b(?:function|export|type|class|const|let|var|import|from|default|async|await|return|if|else|throw|new|for|of|in|true|false|null|undefined|interface|def|fn|pub|use|mut|match|struct|try|catch|void|number|string|boolean)\b|\b\d+(?:\.\d+)?\b|\b[A-Za-z_$][\w$]*(?=\())/g;
export function paint(text: string) {
  if (text.length > 600) return text;
  return text.split(tokens).map((piece, index) => {
    if (index % 2 === 0) return piece;
    const kind = piece.startsWith('//') ? 'comment' : /^["'`]/.test(piece) ? 'string'
      : /^\d/.test(piece) ? 'number' : /^(?!if$|for$|catch$)\w/.test(piece) && text.includes(piece + '(') ? 'fn' : 'keyword';
    return <span className={'dh-token-' + kind} key={index}>{piece}</span>;
  });
}
/** Languages whose words the colours above fit. */
export const paintable = (language: string) => /^(?:[cm]?[jt]sx?|javascript|typescript|json|rs|rust|py|python|java|css|go|cs|kt|swift|php)$/i.test(language);
