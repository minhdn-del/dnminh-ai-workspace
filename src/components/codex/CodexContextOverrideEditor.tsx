import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { SingleSelectDropdown } from "../SingleSelectDropdown";
import { deriveAutoCompactTokenLimitInput } from "../../utils/codexModelContext";

export type CodexContextOverridePreset =
  | "official"
  | "preset_516k"
  | "preset_1m"
  | "custom";

interface CodexContextOverrideEditorProps {
  enabled: boolean;
  contextWindow: string;
  compactLimit: string;
  disabled?: boolean;
  onChange: (value: {
    enabled: boolean;
    contextWindow: string;
    compactLimit: string;
  }) => void;
}

const CONTEXT_PRESETS = {
  preset_516k: {
    contextWindow: "516000",
    compactLimit: "464400",
  },
  preset_1m: {
    contextWindow: "1000000",
    compactLimit: "900000",
  },
} as const;

export function resolveCodexContextOverridePreset(
  enabled: boolean,
  contextWindow: string,
  compactLimit: string,
): CodexContextOverridePreset {
  if (!enabled) return "official";
  const normalizedContext = contextWindow.trim();
  const normalizedCompact = compactLimit.trim();
  if (
    normalizedContext === CONTEXT_PRESETS.preset_516k.contextWindow &&
    normalizedCompact === CONTEXT_PRESETS.preset_516k.compactLimit
  ) {
    return "preset_516k";
  }
  if (
    normalizedContext === CONTEXT_PRESETS.preset_1m.contextWindow &&
    normalizedCompact === CONTEXT_PRESETS.preset_1m.compactLimit
  ) {
    return "preset_1m";
  }
  return "custom";
}

export function CodexContextOverrideEditor({
  enabled,
  contextWindow,
  compactLimit,
  disabled = false,
  onChange,
}: CodexContextOverrideEditorProps) {
  const { t } = useTranslation();
  // Editing intent must not be inferred from numbers that may still match a preset.
  const [customEditing, setCustomEditing] = useState(false);
  useEffect(() => {
    if (!enabled) setCustomEditing(false);
  }, [enabled]);
  const preset = enabled && customEditing ? "custom" : resolveCodexContextOverridePreset(
    enabled,
    contextWindow,
    compactLimit,
  );
  const options = useMemo(
    () => [
      {
        value: "official",
        label: t("codex.contextOverride.followOfficial", "Theo chính thức"),
      },
      { value: "preset_516k", label: "516K / 464K" },
      { value: "preset_1m", label: "1M / 900K" },
      {
        value: "custom",
        label: t("codex.contextOverride.custom", "Ngữ cảnh tùy chỉnh"),
      },
    ],
    [t],
  );

  const handlePresetChange = (nextPreset: string) => {
    setCustomEditing(nextPreset === "custom");
    if (nextPreset === "official") {
      onChange({ enabled: false, contextWindow, compactLimit });
      return;
    }
    if (nextPreset === "preset_516k" || nextPreset === "preset_1m") {
      onChange({ enabled: true, ...CONTEXT_PRESETS[nextPreset] });
      return;
    }
    onChange({ enabled: true, contextWindow, compactLimit });
  };

  return (
    <div className="codex-context-override-editor">
      <SingleSelectDropdown
        value={preset}
        options={options}
        onChange={handlePresetChange}
        className="codex-context-override-preset"
        menuClassName="codex-context-override-preset-menu"
        disabled={disabled}
        ariaLabel={t("codex.contextOverride.title", "Quản lý ngữ cảnh")}
      />
      {preset === "custom" && (
        <div className="codex-context-override-fields">
          <label>
            <span>
              {t("codex.experimentalModelCatalog.models.contextWindow")}
            </span>
            <input
              type="number"
              className="form-input"
              min={1}
              step={1}
              value={contextWindow}
              onChange={(event) => {
                setCustomEditing(true);
                const nextContextWindow = event.target.value;
                // Custom mode always needs a threshold: with only a context size it is 90%,
                // and a value typed by the user stays.
                const nextCompactLimit =
                  compactLimit.trim() === "" ||
                  compactLimit ===
                    deriveAutoCompactTokenLimitInput(contextWindow)
                    ? deriveAutoCompactTokenLimitInput(nextContextWindow)
                    : compactLimit;
                onChange({
                  enabled: true,
                  contextWindow: nextContextWindow,
                  compactLimit: nextCompactLimit,
                });
              }}
              disabled={disabled}
            />
          </label>
          <label>
            <span>
              {t("codex.experimentalModelCatalog.models.autoCompactLimit")}
            </span>
            <input
              type="number"
              className="form-input"
              min={1}
              step={1}
              value={compactLimit}
              placeholder={t("codex.contextOverride.automatic", "Tự động")}
              onChange={(event) => {
                setCustomEditing(true);
                // An empty field falls back to 90% so no empty threshold is passed on.
                const rawCompactLimit = event.target.value;
                onChange({
                  enabled: true,
                  contextWindow,
                  compactLimit:
                    rawCompactLimit.trim() === ""
                      ? deriveAutoCompactTokenLimitInput(contextWindow)
                      : rawCompactLimit,
                });
              }}
              disabled={disabled}
            />
          </label>
        </div>
      )}
    </div>
  );
}
