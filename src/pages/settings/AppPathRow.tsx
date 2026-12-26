import { FolderOpen, ScanSearch } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../ui';

export interface AppPathCandidate {
  label?: string | null;
  target: string;
  target_type: string;
  supports_multi_instance?: boolean;
}

interface AppPathRowProps<T extends AppPathCandidate> {
  title: string;
  hint?: string;
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onPick: () => void;
  /** Looks for the app again, or goes back to the default place. */
  onReset: () => void;
  resetLabel: string;
  detecting: boolean;
  candidates: readonly T[];
  onSelect: (candidate: T) => void;
  fallbackName: string;
  /** Said under a found app that can only run once. */
  singleOnlyNote?: string;
  error?: string;
}

/** Where an app is installed: a path, two ways to fill it, and what the search found. */
export function AppPathRow<T extends AppPathCandidate>({
  title, hint, value, placeholder, onChange, onPick, onReset, resetLabel, detecting,
  candidates, onSelect, fallbackName, singleOnlyNote, error,
}: AppPathRowProps<T>) {
  const { t } = useTranslation();
  return (
    <div className="settings-row settings-row--stacked">
      <div className="row-label">
        <div className="row-title">{title}</div>
        {hint && <div className="row-desc">{hint}</div>}
      </div>
      <div className="settings-path">
        <input
          type="text"
          className="settings-input settings-input--path"
          aria-label={title}
          value={value}
          placeholder={placeholder}
          onChange={(event) => onChange(event.target.value)}
        />
        <Button onClick={onPick} disabled={detecting}>
          <FolderOpen size={15} aria-hidden="true" />{t('settings.general.codexPathSelect')}
        </Button>
        <Button onClick={onReset} disabled={detecting} aria-busy={detecting}>
          <ScanSearch size={15} aria-hidden="true" />{detecting ? t('common.loading') : resetLabel}
        </Button>
      </div>
      {candidates.length > 0 && (
        <div className="settings-claude-candidate-list">
          {candidates.map((candidate) => {
            const chosen = value.trim() === candidate.target;
            return (
              <button
                key={`${candidate.target_type}:${candidate.target}`}
                type="button"
                aria-pressed={chosen}
                className={`settings-claude-candidate-item${chosen ? ' selected' : ''}`}
                onClick={() => onSelect(candidate)}
              >
                <span className="settings-claude-candidate-main">
                  <span>{candidate.label || fallbackName}</span>
                  <span className="settings-claude-candidate-badge">
                    {candidate.target_type === 'windows_app' ? t('appPath.missing.windowsApp') : 'EXE'}
                  </span>
                </span>
                <span className="settings-claude-candidate-target">{candidate.target}</span>
                {singleOnlyNote && candidate.supports_multi_instance === false && (
                  <span className="settings-claude-candidate-note">{singleOnlyNote}</span>
                )}
              </button>
            );
          })}
        </div>
      )}
      {error && <p className="settings-app-path-error" role="alert">{error}</p>}
    </div>
  );
}
