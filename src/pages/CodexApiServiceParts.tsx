import { useEffect, useState, type ReactNode } from "react";
import { ArrowLeftRight, Check, ChevronRight, Copy, Eye, EyeOff, MessageSquare, Plus, RefreshCw, Search, SlidersHorizontal } from "lucide-react";
import { useTranslation } from "react-i18next";
import { CodexServiceEmptyMembers } from "../components/codex/CodexServiceEmptyMembers";
import { CodexServiceProviderQuotaRows } from "../components/codex/CodexServiceProviderQuotaRows";
import { CodexApiModelRefreshButton } from "../components/codex/CodexApiModelRefreshButton";
import { CodexClaudeCodeSettings } from "../components/codex/CodexClaudeCodeSettings";
import { CodexImageForwardConfig } from "../components/CodexImageForwardConfig";
import { CodexImageModelSelect } from "../components/CodexImageModelConfig";
import { CodexStatsRangePicker } from "../components/CodexStatsRangePicker";
import { metersFromMetrics, quotaUsed, planName } from "../components/accounts/accountMeters";
import { buildCodexAccountPresentation } from "../presentation/platformAccountPresentation";
import * as codexLocalAccessService from "../services/codexLocalAccessService";
import type { CodexAccount } from "../types/codex";
import type { CodexInstanceGatewayView, CodexLocalAccessAccountPool, CodexLocalAccessUsageStats } from "../types/codexLocalAccess";
import { CODEX_LOCAL_ACCESS_STATUS_KEYS, resolveCodexLocalAccessRuntimeStatus } from "../utils/codexLocalAccessStatus";
import { appendClaudeCodeModelAliases } from "../utils/codexServiceModelAliases";
import { uiLocale } from "../utils/locale";
import { Button, Card, confirmAction, Dialog, Meter, RollingText, Row, Segmented, Select, Switch } from "../ui";
import type { CodexApiServiceViewProps } from "./CodexApiServiceView";
import "./token-usage.css";
import "./api-service.css";

/** Large counts as people say them: "6,4 triệu", "12 nghìn". */
export function useAmount() {
  const { t } = useTranslation();
  const short = new Intl.NumberFormat(uiLocale(), { maximumFractionDigits: 1 });
  return (value: number) => value >= 1e9 ? t("tokenUsage.billion", { value: short.format(value / 1e9) })
    : value >= 1e6 ? t("tokenUsage.million", { value: short.format(value / 1e6) })
      : value >= 1e4 ? t("tokenUsage.thousand", { value: short.format(Math.round(value / 1e3)) }) : short.format(value);
}

export const money = (value: number) => {
  const text = new Intl.NumberFormat(uiLocale(), { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return value > 0 && value < 0.01 ? `< ${text.format(0.01)} USD` : `${text.format(value)} USD`;
};
const rate = (part: number, whole: number) => whole > 0 ? `${Math.round((part / whole) * 100)}%` : "–";

/** A part of a card that stays closed until it is asked for. */
export function Fold({ title, onOpen, children }: { title: string; onOpen?: () => void; children: ReactNode }) {
  return (
    <details className="api-fold" onToggle={(event) => { if (event.currentTarget.open) onOpen?.(); }}>
      <summary><ChevronRight size={15} aria-hidden="true" />{title}</summary>
      <div className="api-fold__body">{children}</div>
    </details>
  );
}

/** What the service is doing, and the few things people do with it. */
export function ServiceStatusCard({ props, onSettings }: { props: CodexApiServiceViewProps; onSettings: () => void }) {
  const {
    accessScope, activating, apiServiceIsCurrent, collection, busy, handleActivateService,
    handleOpenTestDialog, handleToggleEnabled, sidecarRestarting, state, t, testDialogRunning,
  } = props;
  const status = resolveCodexLocalAccessRuntimeStatus(collection, state);
  const starting = !state?.running && collection?.enabled && (state?.preparing || state?.recovering);
  const title = starting
    ? t("codex.apiService.card.starting")
    : status === "running" ? t("codex.apiService.card.running")
      : collection?.enabled ? t(CODEX_LOCAL_ACCESS_STATUS_KEYS[status]) : t("codex.apiService.card.off");
  const progress = state?.preparing && state.preparationTotal > 0
    ? ` ${state.preparationCompleted}/${state.preparationTotal}`
    : state?.refreshingAccounts && state.accountRefreshTotal > 0
      ? `, ${t("codex.apiService.card.refreshing", { done: state.accountRefreshCompleted, total: state.accountRefreshTotal })}` : "";
  const hint = collection?.enabled
    ? t(accessScope === "lan" ? "codex.apiService.card.lanHint" : "codex.apiService.card.localHint", { port: collection.port })
    : t("codex.apiService.card.offHint");
  return (
    <Card className="api-status">
      <Row
        title={title + progress}
        subtitle={hint}
        trailing={<>
          <Button variant="quiet" onClick={handleOpenTestDialog}
            disabled={!collection || busy || activating || state?.preparing || testDialogRunning}>
            <MessageSquare size={16} aria-hidden="true" />{t("codex.apiService.card.test")}
          </Button>
          <Button variant={apiServiceIsCurrent ? "quiet" : "soft"} onClick={() => void handleActivateService()}
            title={t("codex.apiService.card.useHint")}
            disabled={!collection || busy || activating || state?.preparing || testDialogRunning}>
            {activating ? <RefreshCw size={16} aria-hidden="true" className="l-spin" />
              : apiServiceIsCurrent ? <Check size={16} aria-hidden="true" /> : <ArrowLeftRight size={16} aria-hidden="true" />}
            {t(apiServiceIsCurrent ? "codex.apiService.card.inUse" : "codex.apiService.card.use")}
          </Button>
          <Button variant="quiet" onClick={onSettings}>
            <SlidersHorizontal size={16} aria-hidden="true" />{t("codex.apiService.card.settings")}
          </Button>
          <Switch label={t("codex.apiService.card.switch")} checked={Boolean(collection?.enabled)}
            onCheckedChange={() => void handleToggleEnabled()}
            disabled={!collection || busy || activating || sidecarRestarting || (!collection.enabled && testDialogRunning)} />
        </>}
      />
    </Card>
  );
}

const gatewayStatusKeys: Record<CodexInstanceGatewayView["status"], string> = {
  running: CODEX_LOCAL_ACCESS_STATUS_KEYS.running,
  stopped: CODEX_LOCAL_ACCESS_STATUS_KEYS.stopped,
  unreachable: "codex.instanceGateways.statusUnreachable",
  portConflict: "codex.instanceGateways.statusPortConflict",
  notStarted: "codex.instanceGateways.statusNotStarted",
};

/** The ports of single Codex copies; read only when the part is opened. */
function InstanceGateways({ onError }: { onError: (message: string) => void }) {
  const { t } = useTranslation();
  const [gateways, setGateways] = useState<CodexInstanceGatewayView[] | null>(null);
  const [busyId, setBusyId] = useState("");
  const load = async () => {
    try { setGateways(await codexLocalAccessService.listCodexInstanceGateways()); }
    catch (error) { setGateways([]); onError(String(error).replace(/^Error:\s*/, "")); }
  };
  const change = async (gateway: CodexInstanceGatewayView, run: () => Promise<void>) => {
    setBusyId(gateway.id);
    try { await run(); await load(); }
    catch (error) { onError(String(error).replace(/^Error:\s*/, "")); }
    finally { setBusyId(""); }
  };
  const stop = async (gateway: CodexInstanceGatewayView) => {
    if (!await confirmAction({
      title: t("codex.instanceGateways.stopConfirmTitle"),
      text: t("codex.instanceGateways.stopConfirmDescription"),
      action: t("codex.instanceGateways.stop"),
    })) return;
    await change(gateway, () => codexLocalAccessService.stopCodexInstanceGateway(gateway.instanceId, gateway.kind));
  };
  return (
    <Card>
      <Fold title={t("codex.apiService.overview.instancePorts")} onOpen={() => void load()}>
        {gateways === null ? <p className="api-note">{t("common.loading", "Đang tải...")}</p>
          : gateways.length === 0 ? <p className="api-note">{t("codex.apiService.overview.noInstancePorts")}</p>
            : gateways.map((gateway) => {
              const running = gateway.status === "running";
              const name = gateway.isDefault ? t("instances.defaultName") : gateway.instanceName || gateway.instanceId;
              return <Row key={gateway.id} title={name}
                subtitle={[gateway.port ? t("codex.apiService.overview.port", { port: gateway.port }) : "",
                  t(gatewayStatusKeys[gateway.status])].filter(Boolean).join(", ")}
                trailing={<>
                  {gateway.baseUrl && <Button variant="quiet" iconOnly title={t("common.copy", "Sao chép")} aria-label={`${t("common.copy", "Sao chép")} ${name}`}
                    onClick={() => void navigator.clipboard.writeText(gateway.baseUrl ?? "")}><Copy size={16} /></Button>}
                  <Button variant="quiet" disabled={busyId !== ""}
                    onClick={() => void change(gateway, () => codexLocalAccessService.restartCodexInstanceGateway(gateway.instanceId, gateway.kind))}>
                    {t(running ? "codex.apiService.overview.rerun" : "codex.apiService.overview.run")}
                  </Button>
                  {running && <Button variant="quiet" disabled={busyId !== ""} onClick={() => void stop(gateway)}>{t("codex.instanceGateways.stop")}</Button>}
                </>} />;
            })}
      </Fold>
    </Card>
  );
}

interface UsageRow { key: string; name: string; note?: string; usage: CodexLocalAccessUsageStats | undefined }

/** How to connect, who serves, and how much was used. */
export function ServiceOverview({ props, accounts, health, accountUsage, overloads, onAccounts }: {
  props: CodexApiServiceViewProps;
  accounts: CodexAccount[];
  health: { available: number; total: number };
  accountUsage: (id: string) => CodexLocalAccessUsageStats | undefined;
  overloads: Record<string, number> | null | undefined;
  onAccounts: () => void;
}) {
  const {
    accessScope, accessScopeOptions, baseUrl, clientBaseUrlHost, clientBaseUrlHostOptions, collection, compatibilityExamples,
    busy, cooldownCount, copiedField, displayBaseUrl, handleCopy, handleCustomStatsRangeApply, handleSavePort,
    handleSaveProxy, handleStatsPresetChange, handleUpdateAccessScope, handleUpdateClientBaseUrlHost, keyVisible, maskAccountText,
    memberAccounts, memberIds, openPortRecovery, portInput, portKilling, proxyInput, reloadState, selectedStatsWindow, setError,
    setHealthModalOpen, setKeyVisible, setMemberModalOpen, setPortInput, setProxyInput, state, statsRange, statsRangeError,
    statsTimeRange, t,
  } = props;
  const amount = useAmount();
  const [by, setBy] = useState<"account" | "model" | "key">("account");
  const totals = selectedStatsWindow?.totals;
  const copyLabel = (field: string) => copiedField === field
    ? <><Check size={16} aria-hidden="true" />{t("common.copied", "Đã sao chép")}</>
    : <><Copy size={16} aria-hidden="true" />{t("codex.apiService.overview.copy")}</>;

  const trend = selectedStatsWindow?.trend ?? [];
  const hourly = selectedStatsWindow?.trendHourly ?? false;
  const tallest = Math.max(1, ...trend.map((point) => point.usage.requestCount));
  const dayOf = (at: number) => {
    const date = new Date(at);
    if (hourly) return `${date.getHours()}h`;
    return trend.length > 7 ? `${date.getDate()}/${date.getMonth() + 1}`
      : uiLocale() === "vi" ? (date.getDay() ? `T${date.getDay() + 1}` : "CN") : date.toLocaleDateString("en", { weekday: "short" });
  };
  // Long ranges keep every column but name only some of them.
  const nameEvery = Math.max(1, Math.ceil(trend.length / 12));

  const rows: UsageRow[] = by === "account"
    ? accounts.map((account) => ({
      key: account.id,
      name: maskAccountText(buildCodexAccountPresentation(account, t).displayName),
      note: overloads?.[account.id] ? t("codex.overload.count", { count: overloads[account.id] }) : undefined,
      usage: accountUsage(account.id),
    }))
    : by === "model"
      ? (selectedStatsWindow?.models ?? []).map((item) => ({ key: item.modelId, name: item.modelId, usage: item.usage }))
      : (selectedStatsWindow?.apiKeys ?? []).map((item) => ({ key: item.apiKeyId, name: item.label || item.apiKeyId, usage: item.usage }));

  const tiles = [
    [t("codex.apiService.overview.requests"), amount(totals?.requestCount ?? 0),
      t("codex.apiService.overview.success", { rate: rate(totals?.successCount ?? 0, totals?.requestCount ?? 0) })],
    ["Token", amount(totals?.totalTokens ?? 0),
      t("codex.apiService.overview.inOut", { input: amount(totals?.inputTokens ?? 0), output: amount(totals?.outputTokens ?? 0), images: totals?.imageRequestCount ?? 0 })],
    [t("codex.apiService.overview.cached"), rate(totals?.cachedTokens ?? 0, totals?.inputTokens ?? 0), t("codex.apiService.overview.cachedHint")],
    [t("codex.apiService.overview.cost"), money(totals?.estimatedCostUsd ?? 0),
      t("codex.apiService.overview.wait", { value: totals?.successCount
        ? new Intl.NumberFormat(uiLocale(), { maximumFractionDigits: 1 }).format(totals.totalLatencyMs / totals.successCount / 1000) : "–" })],
  ];

  return (
    <div className="api-overview">
      <div className="api-two">
        <Card title={t("codex.apiService.overview.connect")} subtitle={t("codex.apiService.overview.connectHint")}>
          <Row title={t("codex.apiService.overview.address")} subtitle={<code>{baseUrl || "–"}</code>}
            trailing={<Button variant="quiet" disabled={!baseUrl} onClick={() => void handleCopy("baseUrl", baseUrl)}>{copyLabel("baseUrl")}</Button>} />
          <Row title={t("codex.localAccess.apiKey", "Khóa")}
            subtitle={<code>{collection ? (keyVisible ? collection.apiKey : "••••••••••••") : "–"}</code>}
            trailing={<>
              <Button variant="quiet" iconOnly disabled={!collection} onClick={() => setKeyVisible((current) => !current)}
                title={t(keyVisible ? "codex.apiService.overview.hideKey" : "codex.apiService.overview.showKey")}
                aria-label={t(keyVisible ? "codex.apiService.overview.hideKey" : "codex.apiService.overview.showKey")}>
                {keyVisible ? <EyeOff size={16} /> : <Eye size={16} />}
              </Button>
              <Button variant="quiet" disabled={!collection} onClick={() => void handleCopy("apiKey", collection?.apiKey || "")}>{copyLabel("apiKey")}</Button>
            </>} />
          <Row title={t("codex.apiService.overview.who")} className="api-row--stack" trailing={
            <Segmented compact label={t("codex.apiService.overview.who")} value={accessScope}
              options={accessScopeOptions.map((option) => ({
                value: option.value as typeof accessScope, disabled: busy || !collection,
                label: t(option.value === "lan" ? "codex.apiService.overview.lan" : "codex.apiService.overview.thisPc"),
              }))}
              onValueChange={(value) => void handleUpdateAccessScope(value)} />} />
          {state?.lanBaseUrl && <Row title={t("codex.apiService.overview.lanAddress")} subtitle={<code>{state.lanBaseUrl}</code>}
            trailing={<Button variant="quiet" onClick={() => void handleCopy("lanBaseUrl", state.lanBaseUrl ?? "")}>{copyLabel("lanBaseUrl")}</Button>} />}
          <Fold title={t("codex.apiService.overview.more")}>
            <Row title={t("codex.apiService.overview.portTitle")} trailing={<>
              <input className="l-input api-port" type="number" min={1} max={65535} aria-label={t("codex.apiService.overview.portTitle")}
                value={portInput} onChange={(event) => setPortInput(event.target.value)} disabled={busy} />
              <Button variant="quiet" onClick={() => void handleSavePort()} disabled={busy}>{t("common.save", "Lưu")}</Button>
              <Button variant="quiet" onClick={openPortRecovery} disabled={portKilling || busy}>{t("codex.apiService.overview.fixPort")}</Button>
            </>} />
            <Row title={t("codex.apiService.overview.host")} subtitle={t("codex.apiService.overview.hostHint")} trailing={
              <Select label={t("codex.apiService.overview.host")} value={clientBaseUrlHost} disabled={busy || !collection}
                options={clientBaseUrlHostOptions} onValueChange={(value) => void handleUpdateClientBaseUrlHost(value)} />} />
            <Row title={t("codex.apiService.overview.proxy")} subtitle={t("codex.apiService.overview.proxyHint")} trailing={<>
              <input className="l-input api-proxy" type="text" value={proxyInput} aria-label={t("codex.apiService.overview.proxy")}
                placeholder="http:// hoặc socks5://" onChange={(event) => setProxyInput(event.target.value)} disabled={busy} />
              <Button variant="quiet" onClick={() => void handleSaveProxy()} disabled={busy}>{t("common.save", "Lưu")}</Button>
            </>} />
            {compatibilityExamples.map((item) => (
              <Row key={item.id} title={item.title} subtitle={<><code>{item.endpoint}</code> {item.note}</>}
                trailing={<Button variant="quiet" iconOnly disabled={!displayBaseUrl} title={item.value}
                  aria-label={`${t("codex.apiService.overview.copy")} ${item.title}`}
                  onClick={() => void handleCopy(`compat:${item.id}`, item.value)}>
                  {copiedField === `compat:${item.id}` ? <Check size={16} /> : <Copy size={16} />}
                </Button>}>
              </Row>
            ))}
            <Row title={t("codex.apiService.compat.modelCatalogLabel")} subtitle={<code>/v1/models, /v1beta/models, /api/tags</code>} />
          </Fold>
        </Card>

        <Card title={t("codex.apiService.overview.serving")}
          subtitle={[t("codex.apiService.overview.usable", { available: health.available, total: health.total }),
            cooldownCount > 0 && t("codex.apiService.overview.cooling", { count: cooldownCount })].filter(Boolean).join(", ")}
          action={<>
            <Button variant="quiet" onClick={() => setHealthModalOpen(true)}>{t("codex.apiService.overview.errors")}</Button>
            <Button variant="quiet" onClick={onAccounts}>{t("codex.apiService.overview.detail")}</Button>
            <Button variant="quiet" disabled={busy || !collection} onClick={() => setMemberModalOpen(true)}>{t("codex.apiService.overview.pick")}</Button>
          </>}>
          {collection && memberIds.length === 0
            ? <CodexServiceEmptyMembers onManage={() => setMemberModalOpen(true)} disabled={busy} />
            : accounts.map((account) => {
              const shown = buildCodexAccountPresentation(account, t);
              const meter = metersFromMetrics(shown.quotaItems).find((item) => item.percent !== null);
              return <Row key={account.id} title={maskAccountText(shown.displayName)}
                subtitle={[planName(shown.planLabel), t("codex.apiService.overview.requestCount", { count: accountUsage(account.id)?.requestCount ?? 0 })].filter(Boolean).join(", ")}
                trailing={meter && <><Meter className="api-meter" value={quotaUsed(meter) ?? 0} label={`${meter.label}, ${t("accounts.card.used")}`} /><span className="api-percent">{quotaUsed(meter)}%</span></>} />;
            })}
          <div className="api-provider-quota"><CodexServiceProviderQuotaRows accounts={memberAccounts} t={t} /></div>
        </Card>
      </div>

      <InstanceGateways onError={setError} />

      <div className="api-tools">
        <CodexStatsRangePicker value={statsRange} range={statsTimeRange} onPresetChange={handleStatsPresetChange}
          onCustomApply={handleCustomStatsRangeApply} disabled={busy} error={statsRangeError} compact />
        <span className="tku-gap" />
        <Button variant="quiet" onClick={() => void reloadState()} disabled={busy}><RefreshCw size={16} aria-hidden="true" />{t("common.refresh", "Làm mới")}</Button>
      </div>

      <div className="tku-tiles">
        {tiles.map(([title, value, hint]) => <Card key={title} padded>
          <div className="tku-note">{title}</div>
          <div className="tku-big"><RollingText>{value}</RollingText></div>
          <div className="tku-note">{hint}</div>
        </Card>)}
      </div>

      <Card title={t(hourly ? "tokenUsage.byHour" : "tokenUsage.byDay")} subtitle={t("codex.apiService.overview.chartHint")}>
        {trend.length === 0 ? <p className="api-note">{t("codex.localAccess.statsEmpty", "Chưa có thống kê")}</p>
          : <div className="tku-chart" role="img" aria-label={trend.map((point) => `${dayOf(point.bucketStart)}: ${point.usage.requestCount}`).join(", ")}>
            {trend.map((point, index) => (
              <div key={point.bucketStart} title={`${dayOf(point.bucketStart)}: ${point.usage.requestCount}`}>
                <span className="tku-value">{point.usage.requestCount && trend.length <= 14 ? amount(point.usage.requestCount) : ""}</span>
                <span className="tku-track"><i style={{ height: point.usage.requestCount ? `${Math.max(2, point.usage.requestCount / tallest * 100)}%` : 0 }} /></span>
                <span>{index % nameEvery === 0 ? dayOf(point.bucketStart) : ""}</span>
              </div>
            ))}
          </div>}
      </Card>

      <Card>
        <div className="api-by">
          <Segmented compact label={t("codex.apiService.overview.by")} value={by} onValueChange={setBy} options={[
            { value: "account", label: t("codex.localAccess.accountStatsTitle", "Theo tài khoản") },
            { value: "model", label: t("codex.localAccess.modelStatsTitle", "Theo mô hình") },
            { value: "key", label: t("codex.localAccess.apiKeyStatsTitle", "Theo khóa") },
          ]} />
        </div>
        {rows.length === 0 ? <p className="api-note">{t("codex.localAccess.statsEmpty", "Chưa có thống kê")}</p>
          : <table className="api-table">
            <thead><tr>
              <th>{t("codex.apiService.overview.name")}</th><th>{t("codex.apiService.overview.requests")}</th><th>Token</th>
              <th>{t("codex.apiService.overview.successShort")}</th><th>{t("codex.apiService.overview.cost")}</th>
            </tr></thead>
            <tbody>{rows.map(({ key, name, note, usage }) => (
              <tr key={key}>
                <td>{name}{note && <small>{note}</small>}</td><td>{amount(usage?.requestCount ?? 0)}</td><td>{amount(usage?.totalTokens ?? 0)}</td>
                <td>{rate(usage?.successCount ?? 0, usage?.requestCount ?? 0)}</td><td>{money(usage?.estimatedCostUsd ?? 0)}</td>
              </tr>
            ))}</tbody>
          </table>}
      </Card>
    </div>
  );
}

/** One key per app, so that each can be counted and turned off by itself. */
export function CreateKeyBar({ pools, disabled, onCreate }: {
  pools: CodexLocalAccessAccountPool[];
  disabled: boolean;
  onCreate: (poolId?: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [poolId, setPoolId] = useState("");
  const chosen = pools.find((pool) => pool.id === poolId);
  return (
    <div className="api-tools">
      <span className="tku-note">{t("codex.apiService.keys.intro")}</span>
      <span className="tku-gap" />
      {pools.length > 0 && <Select label={t("codex.apiService.accountPools.title")} value={chosen?.id ?? ""} onValueChange={setPoolId} disabled={disabled}
        options={[{ value: "", label: t("codex.apiService.keys.accountScopeModeInherit") }, ...pools.map((pool) => ({ value: pool.id, label: pool.label }))]} />}
      <Button variant="primary" disabled={disabled} onClick={() => void onCreate(chosen?.id)}>
        <Plus size={17} aria-hidden="true" />{t("codex.apiService.keys.create")}
      </Button>
    </div>
  );
}

const price = (value: number | null | undefined) => value == null ? "–"
  : new Intl.NumberFormat(uiLocale(), { minimumFractionDigits: 2, maximumFractionDigits: 3 }).format(value);

/** What can be asked for, what it would cost, and the rules around it. */
export function ServiceModels({ props }: { props: CodexApiServiceViewProps }) {
  const {
    accountModelRuleCount, accounts, collection, busy, excludedModelsText,
    handleOpenAccountModelMappings, handleOpenAccountModelRules, handleOpenPricingModal, handleRepriceRequestLogs, handleSaveModelRules,
    manualRepriceRunning, mappingMemberAccounts, maskAccountText, memberAccounts, modelAliasesText, modelIds, modelPricingRows,
    setError, setExcludedModelsText, setModelAliasesText, setNotice, setState, t,
  } = props;
  const [search, setSearch] = useState("");
  const [asking, setAsking] = useState<"images" | "claude" | null>(null);
  const priced = new Map(modelPricingRows.map((row) => [row.modelId.toLowerCase(), row]));
  const known = new Set(modelIds.map((id) => id.toLowerCase()));
  const wanted = search.trim().toLowerCase();
  const names = [...modelIds, ...modelPricingRows.map((row) => row.modelId).filter((id) => !known.has(id.toLowerCase()))]
    .filter((id) => id.toLowerCase().includes(wanted));
  const withPreset = collection?.accountIds.length ? appendClaudeCodeModelAliases(modelAliasesText, modelIds) : modelAliasesText;
  const mapped = mappingMemberAccounts.filter((account) => (account.api_model_mappings?.length ?? 0) > 0).length;
  return (
    <div className="api-overview">
      <div className="api-tools">
        <label className="api-find">
          <Search size={16} aria-hidden="true" />
          <input type="search" className="l-input" value={search} onChange={(event) => setSearch(event.target.value)}
            aria-label={t("codex.apiService.models.find")} placeholder={t("codex.apiService.models.find")} />
        </label>
        <span className="tku-gap" />
        <CodexApiModelRefreshButton onNotice={setNotice} onError={setError} />
        <Button variant="quiet" disabled={!collection || busy || manualRepriceRunning} onClick={() => void handleRepriceRequestLogs()}>
          {t("codex.apiService.models.repriceShort")}
        </Button>
      </div>

      <Card title={t("codex.apiService.models.priceTitle")} subtitle={t("codex.apiService.models.priceHint")}>
        {names.length === 0 ? <p className="api-note">{t("codex.apiService.models.noMatch")}</p>
          : <div className="api-table__scroll"><table className="api-table">
            <thead><tr>
              <th>{t("codex.apiService.models.name")}</th><th>{t("codex.apiService.models.in")}</th><th>{t("codex.apiService.models.cached")}</th>
              <th>{t("codex.apiService.models.out")}</th><th />
            </tr></thead>
            <tbody>{names.map((id) => {
              const row = priced.get(id.toLowerCase());
              return <tr key={id}>
                <td><button type="button" className="api-name" title={t("codex.apiService.models.copyName")}
                  onClick={() => void navigator.clipboard.writeText(id).then(() => setNotice(t("codex.apiService.models.nameCopied", { name: id })))}>{id}</button></td>
                <td>{price(row?.inputUsdPerMillion)}</td><td>{price(row?.cachedInputUsdPerMillion)}</td><td>{price(row?.outputUsdPerMillion)}</td>
                <td><Button variant="quiet" disabled={!collection} onClick={handleOpenPricingModal}>{t("codex.apiService.models.priceEdit")}</Button></td>
              </tr>;
            })}</tbody>
          </table></div>}
      </Card>

      <div className="api-two">
        <Card>
          <Row title={t("codex.apiService.models.images")} subtitle={t("codex.apiService.models.imagesHint")}
            trailing={<Button variant="quiet" disabled={!collection} onClick={() => setAsking("images")}>{t("codex.apiService.models.pick")}</Button>} />
          <Row title={t("codex.apiService.models.claudeCode")} subtitle={t("codex.apiService.models.claudeCodeHint")}
            trailing={<Button variant="quiet" disabled={!collection} onClick={() => setAsking("claude")}>{t("codex.apiService.models.setUp")}</Button>} />
        </Card>
        <Card>
          <Row title={t("codex.apiService.models.mapTitle")} subtitle={t("codex.apiService.models.accounts", { count: mapped })}
            trailing={<Button variant="quiet" disabled={busy || !collection || mappingMemberAccounts.length === 0}
              onClick={handleOpenAccountModelMappings}>{t("codex.apiService.keys.rowEdit")}</Button>} />
          <Row title={t("codex.apiService.models.blockTitle")} subtitle={t("codex.apiService.models.blocked", { count: accountModelRuleCount })}
            trailing={<Button variant="quiet" disabled={busy || !collection || memberAccounts.length === 0}
              onClick={handleOpenAccountModelRules}>{t("codex.apiService.keys.rowEdit")}</Button>} />
        </Card>
      </div>

      <Card title={t("codex.apiService.models.rulesCard")} padded>
        <div className="api-rules">
          <label><span>{t("codex.apiService.models.aliasTitle", "Tên gọi tắt")}</span>
            <textarea className="l-input" rows={3} value={modelAliasesText} disabled={busy || !collection}
              placeholder="gpt-5 => g5" onChange={(event) => setModelAliasesText(event.target.value)} />
            <small>{t("codex.apiService.models.aliasHint")}</small></label>
          <label><span>{t("codex.apiService.models.excludedTitle", "Không cho dùng")}</span>
            <textarea className="l-input" rows={3} value={excludedModelsText} disabled={busy || !collection}
              placeholder="gpt-5-*" onChange={(event) => setExcludedModelsText(event.target.value)} />
            <small>{t("codex.apiService.models.excludedHint")}</small></label>
        </div>
        <div className="api-tools">
          <Button variant="primary" disabled={busy || !collection} onClick={() => void handleSaveModelRules()}>{t("common.save", "Lưu")}</Button>
          <Button variant="quiet" disabled={busy || withPreset === modelAliasesText}
            onClick={() => setModelAliasesText((draft) => appendClaudeCodeModelAliases(draft, modelIds))}>
            {t("codex.apiService.models.claudeCodePreset")}
          </Button>
        </div>
      </Card>

      <Dialog open={asking === "images" && Boolean(collection)} onClose={() => setAsking(null)} title={t("codex.apiService.models.images")}>
        {collection && <div className="api-pad">
            <CodexImageModelSelect
              model={collection.imageGenerationModel}
              models={collection.imageGenerationModels}
              deletedModels={collection.imageGenerationDeletedModels}
              catalogUpdatedAt={collection.updatedAt}
              mainModel={collection.imageGenerationMainModel}
              disabled={busy}
              onSave={(model) => codexLocalAccessService.updateCodexLocalAccessImageGenerationModel(model).then(setState)}
              onSaveMainModel={(model) => codexLocalAccessService.updateCodexLocalAccessImageGenerationMainModel(model).then(setState)}
            />
            <CodexImageForwardConfig
              accounts={accounts}
              accountIds={collection.imageGenerationAccountIds}
              imageGenerationModel={collection.imageGenerationModel}
              accountModels={collection.imageGenerationAccountModels}
              disabled={busy}
              maskAccountText={maskAccountText}
              onSave={(ids, models) => codexLocalAccessService.updateCodexLocalAccessImageGenerationAccounts(ids, models).then(setState)}
            />
        </div>}
      </Dialog>
      <Dialog open={asking === "claude"} onClose={() => setAsking(null)} title={t("codex.apiService.models.claudeCode")}>
        <div className="api-pad"><p className="api-note">{t("codex.apiService.models.claudeCodeHint")}</p><CodexClaudeCodeSettings collection={collection} /></div>
      </Dialog>
    </div>
  );
}

/** Closes the settings when the page is left, so that they do not come back over another tab. */
export function useServiceSettings(activeTab: string) {
  const [open, setOpen] = useState(false);
  useEffect(() => setOpen(false), [activeTab]);
  return [open, setOpen] as const;
}
