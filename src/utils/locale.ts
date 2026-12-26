import i18n from 'i18next';

/** Locale for dates and numbers: the language of the app, not the one Windows is set to. */
export function uiLocale(): string {
  return i18n.language?.startsWith('en') ? 'en' : 'vi';
}

/** Quota windows as people say them: "Gemini (5h)" is "Gemini (5 giờ)", "Weekly" is "Tuần". English keeps the short form. */
export function quotaWindowText(label: string): string {
  if (!i18n.language?.startsWith('vi')) return label;
  return label
    .replace(/\((\d+)h\)/g, '($1 giờ)').replace(/^(\d+)h$/, '$1 giờ')
    .replace(/\((\d+)d\)/g, '($1 ngày)').replace(/^(\d+)d$/, '$1 ngày')
    .replace(/^(\d+) Week$/, '$1 tuần').replace(/\(Weekly\)/g, '(tuần)').replace(/^Weekly$/, 'Tuần');
}
