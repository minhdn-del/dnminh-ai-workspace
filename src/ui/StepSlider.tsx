import type { CSSProperties, ReactNode } from 'react';

export interface SliderStep<T extends string> {
  value: T;
  label: string;
  hint?: ReactNode;
}

export interface StepSliderProps<T extends string> {
  label: string;
  steps: readonly SliderStep<T>[];
  value: T;
  onValueChange: (value: T) => void;
  disabled?: boolean;
}

/** A slider that rests only on named steps. */
export function StepSlider<T extends string>({ label, steps, value, onValueChange, disabled }: StepSliderProps<T>) {
  const at = Math.max(0, steps.findIndex((step) => step.value === value));
  const last = Math.max(1, steps.length - 1);
  return (
    <div className="l-slider" data-disabled={disabled || undefined}>
      <div className="l-slider__head"><span>{label}</span><strong>{steps[at]?.label}</strong></div>
      <div className="l-slider__track" style={{ '--l-at': at / last } as CSSProperties}>
        {steps.map((step, index) => (
          <i key={step.value} data-passed={index <= at || undefined} style={{ left: `${(index / last) * 100}%` }} />
        ))}
        <span className="l-slider__thumb" />
        <input
          type="range"
          min={0}
          max={steps.length - 1}
          step={1}
          value={at}
          disabled={disabled || steps.length < 2}
          aria-label={label}
          aria-valuetext={steps[at]?.label}
          onChange={(event) => onValueChange(steps[Number(event.target.value)].value)}
        />
      </div>
      {steps[at]?.hint && <small className="l-slider__hint">{steps[at].hint}</small>}
    </div>
  );
}
