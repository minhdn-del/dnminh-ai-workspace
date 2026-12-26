/** A number whose changed characters roll in. Keys count from the right, so 999 turning into 1000 keeps its places. */
export function RollingText({ children }: { children: string | number }) {
  const text = String(children);
  return (
    <span className="l-roll">
      {[...text].map((character, index, all) => (
        <span key={`${all.length - index}${character}`} className="l-roll__cell">
          <span className="l-roll__face">{character === ' ' ? '\u00a0' : character}</span>
        </span>
      ))}
    </span>
  );
}
