import { useState } from "react";
import { useTranslation } from "react-i18next";
import { SingleSelectDropdown } from "../SingleSelectDropdown";
import { resolveProviderModelVisionState } from "../../utils/codexModelProviderVision";

interface CodexModelContextWindowTableProps {
  models: string[];
  drafts: Record<string, string>;
  onChange: (model: string, value: string) => void;
  /** Context presets per model; without them the column is hidden and the instance-wide context applies. */
  showContextWindow?: boolean;
  /** Vision switch per model; the column is hidden when omitted. */
  visionStates?: Record<string, boolean>;
  visionDefault?: boolean;
  onVisionChange?: (model: string, value: boolean) => void;
  disabled?: boolean;
}

/** Same presets as in the Codex context and threshold settings. */
const CONTEXT_PRESETS = {
  preset_516k: "516000",
  preset_1m: "1000000",
} as const;

function resolveContextPreset(value: string): string {
  const normalized = value.trim();
  if (!normalized) return "official";
  if (normalized === CONTEXT_PRESETS.preset_516k) return "preset_516k";
  if (normalized === CONTEXT_PRESETS.preset_1m) return "preset_1m";
  return "custom";
}

export function CodexModelContextWindowTable({
  models,
  drafts,
  onChange,
  showContextWindow = true,
  visionStates,
  visionDefault = false,
  onVisionChange,
  disabled = false,
}: CodexModelContextWindowTableProps) {
  const { t } = useTranslation();
  // "Custom" is an explicit choice. An empty value cannot tell it from "follow the official value", so store it.
  const [customModels, setCustomModels] = useState<Record<string, boolean>>({});
  if (models.length === 0) return null;
  const showContext = showContextWindow;
  const showVision = typeof onVisionChange === "function";
  const visionLabel = t("codex.modelProviders.vision.allModels", "Ảnh");
  const presetOptions = [
    {
      value: "official",
      label: t("codex.contextOverride.followOfficial", "Theo chính thức"),
    },
    { value: "preset_516k", label: "516K" },
    { value: "preset_1m", label: "1M" },
    { value: "custom", label: t("codex.experimentalModelCatalog.models.contextCustomShort", "Tùy chỉnh") },
  ];

  return (
    <div
      className={`api-model-context-window-panel ${
        showVision ? "with-vision" : ""
      } ${showContext ? "" : "no-context"}`}
    >
      <div className="api-model-context-window-head">
        <span>{t("common.codexUsage.model", "Mô hình")}</span>
        {showContext ? (
          <span>
            {t("codex.experimentalModelCatalog.models.contextWindow", "Cửa sổ ngữ cảnh")}
            <em className="api-model-context-window-optional">
              {t("instances.form.optional", "Tùy chọn")}
            </em>
          </span>
        ) : null}
        {showVision ? <span>{visionLabel}</span> : null}
      </div>
      <div className="api-model-context-window-rows">
        {models.map((model) => {
          const value = drafts[model] ?? "";
          const preset = customModels[model] ? "custom" : resolveContextPreset(value);
          return (
            <div key={model} className="api-model-context-window-row">
              <span title={model}>{model}</span>
              {showContext ? (
                <div className="api-model-context-window-preset">
                  <SingleSelectDropdown
                    value={preset}
                    options={presetOptions}
                    onChange={(next) => {
                      if (next === "official") {
                        setCustomModels((current) => ({
                          ...current,
                          [model]: false,
                        }));
                        return onChange(model, "");
                      }
                      if (next === "preset_516k") {
                        setCustomModels((current) => ({
                          ...current,
                          [model]: false,
                        }));
                        return onChange(model, CONTEXT_PRESETS.preset_516k);
                      }
                      if (next === "preset_1m") {
                        setCustomModels((current) => ({
                          ...current,
                          [model]: false,
                        }));
                        return onChange(model, CONTEXT_PRESETS.preset_1m);
                      }
                      setCustomModels((current) => ({
                        ...current,
                        [model]: true,
                      }));
                      return onChange(model, value.trim());
                    }}
                    className="api-model-context-window-select"
                    disabled={disabled}
                    ariaLabel={`${model} ${t(
                      "codex.experimentalModelCatalog.models.contextWindow",
                      "Cửa sổ ngữ cảnh",
                    )}`}
                    menuPlacement="up"
                  />
                  {preset === "custom" ? (
                    <input
                      type="text"
                      inputMode="numeric"
                      className="form-input"
                      value={value}
                      onChange={(event) => onChange(model, event.target.value)}
                      disabled={disabled}
                      aria-label={`${model} ${t(
                        "codex.experimentalModelCatalog.models.contextWindow",
                        "Cửa sổ ngữ cảnh",
                      )}`}
                    />
                  ) : null}
                </div>
              ) : null}
              {showVision ? (
                <label className="api-model-vision-toggle">
                  <input
                    type="checkbox"
                    checked={resolveProviderModelVisionState(model, visionStates, visionDefault)}
                    onChange={(event) =>
                      onVisionChange?.(model.trim().toLowerCase(), event.target.checked)
                    }
                    disabled={disabled}
                    aria-label={`${model} ${visionLabel}`}
                  />
                  <span className="api-model-vision-switch" />
                </label>
              ) : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
