import { memo, type CSSProperties } from 'react';

/** Fine lines between the two folds of the ribbon. */
const threads = 'M0 392C170 300 290 392 452 268S712 176 960 18M0 396C173 305 293 389 453 272S711 182 960 29M0 400C175 310 295 386 454 276S709 187 960 39M0 404C178 314 298 384 456 280S708 193 960 50M0 408C181 319 301 381 457 285S706 199 960 60M0 412C183 324 303 378 458 289S705 205 960 71M0 416C186 329 306 375 459 293S703 210 960 81M0 420C189 334 309 372 460 297S702 216 960 92M0 424C191 338 311 370 462 301S700 222 960 102M0 428C194 343 314 367 463 305S699 228 960 113M0 432C197 348 317 364 464 309S697 233 960 123M0 436C199 353 319 361 465 313S696 239 960 134M0 440C202 358 322 358 466 318S694 245 960 144M0 444C205 362 325 356 468 322S693 251 960 155M0 448C207 367 327 353 469 326S691 256 960 165M0 452C210 372 330 350 470 330S690 262 960 176';

/** The silk ribbon behind the app. It drifts a little with each section and is never read out. */
export const SilkBackdrop = memo(function SilkBackdrop({ step }: { step: number }) {
  return (
    <div className="ws-ribbon" aria-hidden="true" style={{ '--ws-step': step } as CSSProperties}>
      <svg viewBox="0 0 960 460" preserveAspectRatio="none">
        <defs>
          <linearGradient id="ws-silk" x1="0" y1="1" x2="1" y2="0">
            <stop offset="0" stopColor="#7a4df0" stopOpacity="0" />
            <stop offset=".22" stopColor="#7a4df0" />
            <stop offset=".6" stopColor="#d65cc6" />
            <stop offset="1" stopColor="#ff8a70" />
          </linearGradient>
          <linearGradient id="ws-silk-fade" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#fff" />
            <stop offset="1" stopColor="#fff" stopOpacity="0" />
          </linearGradient>
          <mask id="ws-silk-mask"><rect width="960" height="460" fill="url(#ws-silk-fade)" /></mask>
        </defs>
        <g mask="url(#ws-silk-mask)" fill="url(#ws-silk)">
          <path opacity=".34" d="M0 392C170 300 290 392 452 268S712 176 960 18V460H0Z" />
          <path opacity=".3" d="M0 452C210 372 330 350 470 330S690 262 960 176V460H0Z" />
        </g>
        <path className="ws-ribbon__threads" fill="none" stroke="url(#ws-silk)" vectorEffect="non-scaling-stroke" d={threads} />
      </svg>
    </div>
  );
});
