// Only extension preferences, content-free engine counters and optional numeric
// estimates cross this boundary. No credentials, conversation text or API calls.
(() => {
  'use strict';
  const helper = window.__DNMINH_LIGHTSESSION__;
  if (!helper) return;
  const setting = 'dnminhSmoothChatEnabled';
  const usageSetting = 'dnminhUsageEstimateEnabled';
  const usage = window.__DNMINH_USAGE_ESTIMATE__;
  const recordPrefix = 'dnminhUsageRecord:';
  let settingsChanged = false;
  let usageSettingsChanged = false;
  let saveTimer;
  let lastSaved = 0;
  let saving;
  let usageGeneration = 0;

  async function saveSnapshot() {
    if (!usage) return null;
    if (saving) return saving;
    const generation = usageGeneration;
    saving = (async () => {
      const record = await usage.snapshot();
      if (!record || generation !== usageGeneration || !usage.getStatus().enabled) return null;
      const key = recordPrefix + record.sessionId;
      await chrome.storage.local.set({ [key]: record });
      if (generation !== usageGeneration || !usage.getStatus().enabled) {
        await chrome.storage.local.remove(key);
        return null;
      }
      lastSaved = Date.now();
      const stored = await chrome.storage.local.get(null);
      const entries = Object.entries(stored).filter(([key]) => key.startsWith(recordPrefix))
        .sort(([, left], [, right]) => String(right.timestamp).localeCompare(String(left.timestamp)));
      if (entries.length > 200) await chrome.storage.local.remove(entries.slice(200).map(([key]) => key));
      return record;
    })();
    try { return await saving; } finally { saving = undefined; }
  }

  function setUsageEnabled(value) {
    if (value !== usage?.getStatus().enabled) usageGeneration++;
    if (!value && saveTimer !== undefined) { window.clearTimeout(saveTimer); saveTimer = undefined; }
    usage?.setEnabled(value === true);
  }

  usage?.subscribe(() => {
    if (!usage.getStatus().enabled || saveTimer !== undefined) return;
    // At most one metadata write per ten seconds while streaming; no polling.
    saveTimer = window.setTimeout(() => {
      saveTimer = undefined;
      saveSnapshot().catch(() => {});
    }, Math.max(1500, 10000 - (Date.now() - lastSaved)));
  });

  chrome.storage.onChanged.addListener((changes, area) => {
    if (area !== 'local') return;
    if (Object.prototype.hasOwnProperty.call(changes, setting)) {
      settingsChanged = true;
      helper.setEnabled(changes[setting].newValue === true);
    }
    if (Object.prototype.hasOwnProperty.call(changes, usageSetting)) {
      usageSettingsChanged = true;
      setUsageEnabled(changes[usageSetting].newValue === true);
    }
  });

  chrome.runtime.onMessage.addListener((message, sender, respond) => {
    if (sender.id !== chrome.runtime.id) return false;
    if (message?.type === 'dnminh:smooth-chat:usage-snapshot') {
      saveSnapshot().then(respond, () => respond(null));
      return true;
    }
    if (message?.type === 'dnminh:smooth-chat:usage-toggle' && typeof message.enabled === 'boolean') {
      usageSettingsChanged = true;
      setUsageEnabled(message.enabled);
      respond(usage?.getStatus() || { enabled: false });
      return false;
    }
    if (message?.type === 'dnminh:smooth-chat:set-enabled' && typeof message.enabled === 'boolean') {
      settingsChanged = true;
      helper.setEnabled(message.enabled);
    } else if (message?.type !== 'dnminh:smooth-chat:status') return false;
    respond(helper.getStatus());
    return false;
  });

  chrome.storage.local.get({ [setting]: true, [usageSetting]: false }).then((settings) => {
    if (!settingsChanged) helper.setEnabled(settings[setting] === true);
    if (!usageSettingsChanged) setUsageEnabled(settings[usageSetting] === true);
  }).catch(() => {
    if (!settingsChanged) helper.setEnabled(false);
    if (!usageSettingsChanged) setUsageEnabled(false);
  });
})();
