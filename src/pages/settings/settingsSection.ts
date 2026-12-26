import type { SettingsSection } from './SettingsNav';

const changed = 'dn-settings-section';
let wanted: SettingsSection | null = null;

/** Opens one part of the settings, whether the page is on screen already or about to be. */
export function requestSettingsSection(section: SettingsSection) {
  wanted = section;
  window.dispatchEvent(new Event(changed));
}

/** The part asked for since the last look, once. */
export function takeSettingsSection(): SettingsSection | null {
  const section = wanted;
  wanted = null;
  return section;
}

export function onSettingsSection(open: (section: SettingsSection) => void) {
  const listen = () => {
    const section = takeSettingsSection();
    if (section) open(section);
  };
  window.addEventListener(changed, listen);
  return () => window.removeEventListener(changed, listen);
}
