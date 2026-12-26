import { useTranslation } from 'react-i18next';
import {
  formatModelProviderUsageInteger,
  formatModelProviderUsageMoney,
  formatModelProviderUsageTokenCount,
  resolveModelProviderUsageMode,
  type ModelProviderUsageSummary,
} from '../../services/modelProviderUsageService';

interface ModelProviderUsagePanelProps {
  summary?: ModelProviderUsageSummary | null;
  loading?: boolean;
  error?: string;
  unavailable?: boolean;
  className?: string;
  variant?: 'card' | 'table';
  /** What to say while there is nothing to report. */
  idleText?: string;
}

export function ModelProviderUsagePanel({
  summary,
  loading = false,
  error,
  unavailable = false,
  className,
  variant,
  idleText,
}: ModelProviderUsagePanelProps) {
  const { t } = useTranslation();
  const usageMode = resolveModelProviderUsageMode(summary ?? undefined);
  const isSupportedUsage =
    usageMode === 'cockpit' ||
    usageMode === 'sub2api' ||
    usageMode === 'new_api' ||
    usageMode === 'token_plan' ||
    usageMode === 'custom';
  const classNames = [
    'codex-api-key-usage-panel',
    usageMode ?? 'sub2api',
    variant,
    className,
  ].filter(Boolean).join(' ');

  if (!summary && idleText && !loading && !error && !unavailable) {
    return <div className="l-acct__note"><strong>{t('common.apiKeyAccount')}</strong><span>{idleText}</span></div>;
  }

  if (!summary) {
    const emptyText = loading
      ? t('codex.modelProviders.usage.loading', 'Đang truy vấn hạn mức...')
      : error
        ? error
        : unavailable
          ? t('codex.modelProviders.usage.noKey', 'Chưa có hạn mức để truy vấn')
          : t('codex.modelProviders.usage.pending', 'Đang chờ truy vấn hạn mức');
    return (
      <div className={`${classNames} empty`}>
        <div className="codex-api-key-usage-empty" title={emptyText}>
          {emptyText}
        </div>
      </div>
    );
  }

  if (!isSupportedUsage) {
    return null;
  }

  if (usageMode === 'token_plan') {
    const resetDetail = summary?.details?.find((item) =>
      ['intervalExpiresAt', 'weeklyExpiresAt', 'expiresAt'].includes(item.key),
    );
    return (
      <div className={classNames}>
        <div className="codex-api-key-usage-grid">
          <div>
            <span>
              {t('codex.modelProviders.usage.fields.remaining', 'Remaining')}
            </span>
            <strong>
              {formatModelProviderUsageMoney(
                summary?.quotaRemaining ?? summary?.remaining,
                summary?.unit,
              )}
            </strong>
          </div>
          <div>
            <span>{t('codex.modelProviders.usage.fields.planName', 'Plan')}</span>
            <strong>{summary?.planName || '-'}</strong>
          </div>
          <div>
            <span>
              {t('codex.modelProviders.usage.fields.expiresAt', 'Next Reset')}
            </span>
            <strong>{resetDetail?.value || '-'}</strong>
          </div>
        </div>
      </div>
    );
  }

  if (usageMode === 'custom') {
    const balance = summary.remaining ?? summary.balance ?? summary.quotaRemaining;
    const money = (value: number) => formatModelProviderUsageMoney(value, summary.unit ?? '');
    const metrics = [
      [t('codex.modelProviders.usage.accountBalance', 'Số dư tài khoản'), balance == null
        ? summary.quotaUnlimited ? t('codex.modelProviders.usage.unlimitedQuota', 'Không giới hạn') : null
        : money(balance)],
      [t('codex.modelProviders.usage.limit', 'Giới hạn'), summary.quotaLimit == null ? null : money(summary.quotaLimit)],
      [t('codex.modelProviders.usage.used', 'Đã dùng'), summary.quotaUsed == null ? null : money(summary.quotaUsed)],
      [t('codex.modelProviders.usage.fields.todayRequests', 'Yêu cầu hôm nay'), summary.todayRequests == null ? null : formatModelProviderUsageInteger(summary.todayRequests)],
      [t('codex.modelProviders.usage.fields.todayTokens', 'Token hôm nay'), summary.todayTotalTokens == null ? null : formatModelProviderUsageTokenCount(summary.todayTotalTokens)],
      [t('codex.modelProviders.usage.fields.todayCost', 'Chi phí hôm nay'), summary.todayCost == null ? null : money(summary.todayCost)],
      [t('codex.modelProviders.usage.fields.totalRequests', 'Tổng yêu cầu'), summary.totalRequests == null ? null : formatModelProviderUsageInteger(summary.totalRequests)],
      [t('codex.modelProviders.usage.fields.totalTokens', 'Tổng Token'), summary.totalTotalTokens == null ? null : formatModelProviderUsageTokenCount(summary.totalTotalTokens)],
      [t('codex.modelProviders.usage.fields.totalCost', 'Tổng chi phí'), summary.totalCost == null ? null : money(summary.totalCost)],
      [t('codex.modelProviders.usage.fields.isAvailable', 'Số dư khả dụng'), summary.isValid == null ? null : t(summary.isValid ? 'common.yes' : 'common.no')],
    ].filter(([, value]) => value != null);
    return (
      <div className={classNames}>
        <div className="codex-api-key-usage-grid">
          {metrics.length === 0 && <span>{t('dashboard.noData', 'Không có dữ liệu')}</span>}
          {metrics.map(([label, value]) => (
            <div key={label}><span>{label}</span><strong>{value}</strong></div>
          ))}
        </div>
      </div>
    );
  }

  const balanceText = formatModelProviderUsageMoney(
    summary.remaining ?? summary.balance ?? summary.quotaRemaining,
    summary.unit,
  );
  const todayRequests = formatModelProviderUsageInteger(summary.todayRequests);
  const todayTokens = formatModelProviderUsageTokenCount(summary.todayTotalTokens);

  return (
    <div className={classNames}>
      <div className="codex-api-key-usage-grid">
        <div>
          <span>{t('codex.modelProviders.usage.accountBalance', 'Số dư tài khoản')}</span>
          <strong>{balanceText}</strong>
        </div>
        <div>
          <span>{t('codex.modelProviders.usage.fields.todayRequests', 'Yêu cầu hôm nay')}</span>
          <strong>{todayRequests}</strong>
        </div>
        <div>
          <span>{t('codex.modelProviders.usage.fields.todayTokens', 'Token hôm nay')}</span>
          <strong>{todayTokens}</strong>
        </div>
      </div>
    </div>
  );
}
