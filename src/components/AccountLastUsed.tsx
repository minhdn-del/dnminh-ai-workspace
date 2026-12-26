import { useTranslation } from "react-i18next";
import { Clock } from "lucide-react";
import { useUiConfigStore } from "../stores/useUiConfigStore";
import { SingleSelectDropdown } from "./SingleSelectDropdown";

interface AccountLastUsedProps {
  /** Account id, for an override of a single card (the store keeps it by id) */
  accountId: string;
  lastSwitchedAt?: number | null;
  createdAt: number;
  formatDate: (timestamp: number) => string;
  /** When the quota was refreshed. Without it the "refresh time" choice is off. */
  refreshAt?: number | null;
}

// Small dropdown that switches between "switch time" and "refresh time".
// - The general mode is useUiConfigStore.timeDisplayMode; a card's own choice is in store.cardTimeModes (not saved).
// - Each choice needs its value: last_switched_at or refreshAt.
// - Without either, plain text is shown.
export function AccountLastUsed({
  accountId,
  lastSwitchedAt,
  formatDate,
  refreshAt,
}: AccountLastUsedProps) {
  const { t } = useTranslation();
  const timeDisplayMode = useUiConfigStore((s) => s.timeDisplayMode);
  const cardTimeMode = useUiConfigStore((s) => s.cardTimeModes.get(accountId));
  const setCardTimeMode = useUiConfigStore((s) => s.setCardTimeMode);

  const hasRefresh = typeof refreshAt === "number" && refreshAt > 0;
  const switched = typeof lastSwitchedAt === "number" && lastSwitchedAt > 0;
  const mode = cardTimeMode ?? timeDisplayMode;
  const showRefresh = hasRefresh && (mode === "refresh" || !switched);

  if (!switched && !hasRefresh) {
    return (
      <span className="card-date account-last-used" onClick={(event) => event.stopPropagation()}>
        <Clock size={12} />
        <span>{t("common.none", "Không có")}</span>
      </span>
    );
  }

  return (
    <span
      className="card-date account-last-used"
      title={t("accounts.toggleTimeMode", "Hiển thị thời gian chuyển hoặc làm mới")}
      onClick={(event) => event.stopPropagation()}
    >
      <Clock size={12} />
      <SingleSelectDropdown
        className="alu-dropdown"
        menuWidth={220}
        value={showRefresh ? "refresh" : "switch"}
        ariaLabel={t("accounts.toggleTimeMode", "Hiển thị thời gian chuyển hoặc làm mới")}
        options={[
          {
            value: "refresh",
            disabled: !hasRefresh,
            label: hasRefresh
              ? t("accounts.refreshTimeFull", "Lần làm mới: {{time}}", { time: formatDate(refreshAt as number) })
              : `${t("accounts.refreshTime", "Lần làm mới")} (${t("common.none", "Không có")})`,
          },
          {
            value: "switch",
            disabled: !switched,
            label: switched
              ? t("accounts.lastSwitchTimeFull", "Lần chuyển: {{time}}", { time: formatDate(lastSwitchedAt!) })
              : t("common.none", "Không có"),
          },
        ]}
        onChange={(value) => setCardTimeMode(accountId, value as "switch" | "refresh")}
      />
    </span>
  );
}
