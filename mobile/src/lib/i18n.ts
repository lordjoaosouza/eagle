const locale = Intl.DateTimeFormat().resolvedOptions().locale ?? 'en';
const isPortuguese = locale.toLowerCase().startsWith('pt');

const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

export function t(portuguese: string, english: string): string {
  return isPortuguese ? portuguese : english;
}

export function size(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1000;
    unit++;
  }
  const text = unit === 0 ? String(value) : value.toFixed(value < 10 ? 1 : 0);
  return `${isPortuguese ? text.replace('.', ',') : text} ${UNITS[unit]}`;
}

export function date(seconds: number): string {
  return new Date(seconds * 1000).toLocaleDateString(locale, { day: 'numeric', month: 'short', year: 'numeric' });
}
