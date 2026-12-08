import { fixed } from './money';
import { setting } from './settings.svelte';

/** Formats minor units with the configured decimals and currency symbol. */
export function money(value: number, symbol = true): string {
  const text = fixed(value, Number(setting('currency.decimals', '2')));
  return symbol ? `${text} ${setting('currency.symbol', 'DA')}` : text;
}

/** Formats thousandths as a quantity without trailing zeros. */
export function quantity(value: number): string {
  return fixed(value, 3).replace(/\.?0+$/, '') || '0';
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
