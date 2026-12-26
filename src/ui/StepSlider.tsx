import type { ComponentProps, CSSProperties } from 'react';
import { cx } from './cx';

export interface SliderStep<T extends string> {
  value: T;
  label: string;
  /** One line under the track while this step is chosen. */
  hint?: string;
}

export interface StepSliderProps<T extends string>
  extends Omit<ComponentProps<'div'>, 'role' | 'children' | 'ref'> {
  label: string;
  /** Lowest first. Needs at least two steps. */
  steps: readonly SliderStep<T>[];
  value: T;
  onValueChange: (value: T) => void;
  disabled?: boolean;
}

/** A slider that stops at named steps, for settings that go from low to high. */
export function StepSlider<T extends string>({
  label,
  steps,
  value,
  onValueChange,
  disabled = false,
  className,
  style,
  ...rest
}: StepSliderProps<T>) {
  const last = Math.max(steps.length - 1, 1);
  const index = Math.max(steps.findIndex((step) => step.value === value), 0);
  const current = steps[index];

  return (
    <div
      {...rest}
      data-disabled={disabled || undefined}
      className={cx('l-steps', className)}
      style={{ ...style, '--l-at': index / last } as CSSProperties}
    >
      <div className="l-steps__head">
        <span>{label}</span>
        <span className="l-steps__value">{current?.label}</span>
      </div>
      <div className="l-steps__track">
        <span aria-hidden="true" className="l-steps__fill" />
        {steps.map((step, at) => (
          <span
            key={step.value}
            aria-hidden="true"
            className="l-steps__stop"
            data-passed={at <= index || undefined}
            style={{ left: `${(at / last) * 100}%` }}
          />
        ))}
        <span aria-hidden="true" className="l-steps__knob" />
        <input
          type="range"
          min={0}
          max={last}
          step={1}
          value={index}
          disabled={disabled}
          aria-label={label}
          aria-valuetext={current?.label}
          className="l-steps__input"
          onChange={(event) => {
            const next = steps[event.currentTarget.valueAsNumber];
            if (next && next.value !== value) onValueChange(next.value);
          }}
        />
      </div>
      {steps.some((step) => step.hint) && <div className="l-steps__hint">{current?.hint}</div>}
    </div>
  );
}
