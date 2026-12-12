import { fixed } from './money';
import { setting } from './settings.svelte';

const THIN_SPACE = ' ';

/** Groups the integer part of a fixed-point string by thousands: 43075.00 → 43 075.00. */
export function group(text: string): string {
  const [whole, fraction] = text.split('.');
  const sign = whole.startsWith('-') ? '-' : '';
  const grouped = whole.replace('-', '').replace(/\B(?=(\d{3})+(?!\d))/g, THIN_SPACE);
  return `${sign}${grouped}${fraction === undefined ? '' : `.${fraction}`}`;
}

/** Formats minor units with the configured decimals, thousands groups and currency symbol. */
export function money(value: number, symbol = true): string {
  const text = group(fixed(value, Number(setting('currency.decimals', '2'))));
  return symbol ? `${text} ${setting('currency.symbol', 'DA')}` : text;
}

/** Formats thousandths as a quantity without trailing zeros: 143000 → 143, 1500 → 1.5. */
export function quantity(value: number): string {
  return group(fixed(value, 3).replace(/\.?0+$/, '') || '0');
}

/** Formats an ISO date (or date-time) as day/month/year, the way it is written on paper. */
export function date(value: string | null | undefined): string {
  if (!value) return '';
  const match = value.match(/^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/);
  if (!match) return value;
  const [, year, month, day, hour, minute] = match;
  return `${day}/${month}/${year}${hour ? ` ${hour}:${minute}` : ''}`;
}

/** Compact money for chart axes (e.g. 12.5k). */
export function compactMoney(value: number): string {
  const major = value / 10 ** Number(setting('currency.decimals', '2'));
  return new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 }).format(major);
}

/** Minor units per currency unit, for picking round chart ticks. */
export function moneyUnit(): number {
  return 10 ** Number(setting('currency.decimals', '2'));
}
