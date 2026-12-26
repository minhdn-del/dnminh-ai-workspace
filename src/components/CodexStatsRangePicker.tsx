import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  buildCodexStatsTimeRange,
  parseCodexStatsTimeRange,
  type CodexStatsRangeKey,
  type CodexStatsTimeRange,
} from "../utils/codexStatsRange";
import { Segmented } from "../ui";
import "./CodexStatsRangePicker.css";

interface CodexStatsRangePickerProps {
  value: CodexStatsRangeKey;
  range: CodexStatsTimeRange;
  onPresetChange: (
    key: Exclude<CodexStatsRangeKey, "custom">,
    range: CodexStatsTimeRange,
  ) => void;
  onCustomApply: (range: CodexStatsTimeRange) => void;
  disabled?: boolean;
  error?: string;
  compact?: boolean;
}

export function CodexStatsRangePicker({
  value,
  range,
  onPresetChange,
  onCustomApply,
  disabled = false,
  error,
  compact = false,
}: CodexStatsRangePickerProps) {
  const { t } = useTranslation();
  const [startInput, setStartInput] = useState(range.startInput);
  const [endInput, setEndInput] = useState(range.endInput);
  const [validationError, setValidationError] = useState("");

  useEffect(() => {
    setStartInput(range.startInput);
    setEndInput(range.endInput);
    setValidationError("");
  }, [range.endInput, range.startInput]);

  const presets: { key: CodexStatsRangeKey; label: string }[] = [
    { key: "daily", label: t("codex.apiService.statsRange.today", "Hôm nay") },
    { key: "rolling7d", label: t("codex.sessionUsage.range.7d", "7 ngày") },
    { key: "weekly", label: t("codex.apiService.statsRange.thisWeek", "Tuần này") },
    { key: "monthly", label: t("codex.apiService.statsRange.thisMonth", "Tháng này") },
    { key: "custom", label: t("codex.localAccess.statsRange.custom", "Tự chọn") },
  ];

  const applyCustomRange = (nextStartInput: string, nextEndInput: string) => {
    if (!nextStartInput || !nextEndInput) return;
    const next = parseCodexStatsTimeRange(nextStartInput, nextEndInput);
    if (!next) {
      setValidationError(
        t("codex.localAccess.statsRange.invalid", "Thời gian kết thúc không được sớm hơn thời gian bắt đầu"),
      );
      return;
    }
    setValidationError("");
    onCustomApply(next);
  };

  return (
    <div className={`codex-stats-range-picker${compact ? " is-compact" : ""}`}>
      <Segmented compact label={t("codex.localAccess.statsRange.label", "Khoảng thống kê")} value={value}
        options={presets.map(({ key, label }) => ({ value: key, label, disabled }))}
        onValueChange={(key) => key === "custom" ? applyCustomRange(startInput, endInput) : onPresetChange(key, buildCodexStatsTimeRange(key))} />
      {value === "custom" && <div className="codex-stats-range-fields">
        <label>
          <span>{t("codex.localAccess.statsRange.start", "Bắt đầu")}</span>
          <input
            type="date"
            value={startInput}
            disabled={disabled}
            onChange={(event) => {
              const nextValue = event.target.value;
              setStartInput(nextValue);
              setValidationError("");
              applyCustomRange(nextValue, endInput);
            }}
          />
        </label>
        <span className="codex-stats-range-separator">—</span>
        <label>
          <span>{t("codex.localAccess.statsRange.end", "Kết thúc")}</span>
          <input
            type="date"
            value={endInput}
            disabled={disabled}
            onChange={(event) => {
              const nextValue = event.target.value;
              setEndInput(nextValue);
              setValidationError("");
              applyCustomRange(startInput, nextValue);
            }}
          />
        </label>
      </div>}
      {(validationError || error) && (
        <div className="codex-stats-range-error" role="alert">
          {validationError || error}
        </div>
      )}
    </div>
  );
}
