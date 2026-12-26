import type { ReactNode } from 'react';
import { Database, Globe, Image, Info, NotebookText, SlidersHorizontal, UserRound } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { usePlatformLayoutStore } from '../../stores/usePlatformLayoutStore';
import type { PlatformId } from '../../types/platform';
import { Row } from '../../ui';

export type SettingsSection =
  'general' | 'appearance' | 'claude' | 'codex' | 'antigravity' | 'network' | 'data' | 'logs' | 'about';

const PLATFORMS = [
  { section: 'claude', id: 'claude_manager', label: 'Claude' },
  { section: 'codex', id: 'codex', label: 'Codex' },
  { section: 'antigravity', id: 'antigravity', label: 'Antigravity' },
] as const satisfies readonly { section: SettingsSection; id: PlatformId; label: string }[];

/** The parts of the settings. A platform hidden in the platform layout has no settings here either. */
export function SettingsNav({ active, onSelect, order }: {
  active: SettingsSection;
  onSelect: (section: SettingsSection) => void;
  order: Readonly<Record<PlatformId, number>>;
}) {
  const { t } = useTranslation();
  const hidden = usePlatformLayoutStore((state) => state.disabledPlatformIds);
  const items: [SettingsSection, string, ReactNode][] = [
    ['general', t('settings.tabs.general'), <SlidersHorizontal size={17} />],
    ['appearance', t('settings.tabs.appearance'), <Image size={17} />],
    ...PLATFORMS
      .filter(({ id }) => !hidden.includes(id))
      .sort((left, right) => order[left.id] - order[right.id])
      .map(({ section, label }): [SettingsSection, string, ReactNode] => [section, label, <UserRound size={17} />]),
    ['network', t('settings.tabs.network'), <Globe size={17} />],
    ['data', t('settings.tabs.data'), <Database size={17} />],
    ['logs', t('settings.tabs.logs'), <NotebookText size={17} />],
    ['about', t('settings.tabs.about'), <Info size={17} />],
  ];
  return (
    <div className="settings-nav">
      <nav aria-label={t('settings.title')}>
        {items.map(([section, label, icon]) => (
          <Row
            key={section}
            title={label}
            leading={icon}
            current={section === active}
            onPick={() => onSelect(section)}
          />
        ))}
      </nav>
    </div>
  );
}
