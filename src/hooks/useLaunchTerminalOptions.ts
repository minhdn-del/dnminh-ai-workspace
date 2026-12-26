import { invoke } from "@tauri-apps/api/core";
import { readGeneralConfig } from '../utils/generalConfig';
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

type GeneralConfig = {
  default_terminal: string;
};

export interface LaunchTerminalOption {
  value: string;
  label: string;
}

export function useLaunchTerminalOptions(enabled = true) {
  const { t } = useTranslation();
  const [availableTerminals, setAvailableTerminals] = useState<string[]>([
    "system",
  ]);
  const [selectedTerminal, setSelectedTerminal] = useState("system");

  useEffect(() => {
    if (!enabled) {
      setAvailableTerminals(["system"]);
      setSelectedTerminal("system");
      return;
    }

    let disposed = false;

    Promise.all([
      invoke<string[]>("get_available_terminals"),
      readGeneralConfig<GeneralConfig>(),
    ])
      .then(([terminals, config]) => {
        if (disposed) return;
        setAvailableTerminals(
          Array.isArray(terminals) && terminals.length > 0
            ? terminals
            : ["system"],
        );
        const configuredTerminal = config.default_terminal || "system";
        setSelectedTerminal(
          configuredTerminal.toLowerCase() === "powershell"
            ? "PowerShell"
            : configuredTerminal,
        );
      })
      .catch(() => {
        if (disposed) return;
        setAvailableTerminals(["system"]);
        setSelectedTerminal("system");
      });

    return () => {
      disposed = true;
    };
  }, [enabled]);

  const terminalOptions = useMemo<LaunchTerminalOption[]>(() => {
    const common = [
      {
        value: "system",
        label: t(
            "settings.general.terminalSystemWindowsCompatibility",
            "Tương thích hệ thống (PowerShell)",
          ),
      },
    ];

    const allOptions = [
        { value: "cmd", label: "Command Prompt (cmd)" },
        { value: "PowerShell", label: "PowerShell" },
        { value: "pwsh", label: "PowerShell Core (pwsh)" },
        { value: "wt", label: "Windows Terminal (wt)" },
      ];

    return [
      ...common,
      ...allOptions.filter((option) =>
        availableTerminals.includes(option.value),
      ),
    ];
  }, [availableTerminals, t]);

  useEffect(() => {
    if (terminalOptions.some((option) => option.value === selectedTerminal)) {
      return;
    }
    setSelectedTerminal(terminalOptions[0]?.value ?? "system");
  }, [selectedTerminal, terminalOptions]);

  return {
    terminalOptions,
    selectedTerminal,
    setSelectedTerminal,
  };
}
