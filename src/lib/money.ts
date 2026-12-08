export function roundDiv(numerator: bigint, denominator: bigint): bigint {
  if (denominator <= 0n) throw new RangeError('errors.invalid');
  const sign = numerator < 0n ? -1n : 1n;
  const absolute = numerator * sign;
  return sign * ((absolute + denominator / 2n) / denominator);
}

export function integer(value: bigint): number {
  const result = Number(value);
  if (!Number.isSafeInteger(result)) throw new RangeError('errors.overflow');
  return result;
}

export function parseFixed(text: string, decimals = 2): number {
  const normalized = text.trim().replace(',', '.');
  if (!/^-?\d+(\.\d+)?$/.test(normalized)) throw new RangeError('errors.invalid');
  const negative = normalized.startsWith('-');
  const [whole, fraction = ''] = normalized.replace('-', '').split('.');
  const digits = BigInt(whole + fraction);
  return integer(roundDiv((negative ? -digits : digits) * 10n ** BigInt(decimals), 10n ** BigInt(fraction.length)));
}

export function fixed(value: number, decimals = 2): string {
  if (!Number.isSafeInteger(value)) throw new RangeError('errors.invalid');
  const digits = String(Math.abs(value)).padStart(decimals + 1, '0');
  return `${value < 0 ? '-' : ''}${decimals ? `${digits.slice(0, -decimals)}.${digits.slice(-decimals)}` : digits}`;
}

export function lineTotals(price: number, qty: number, tax = 0, discount = 0) {
  if (![price, qty, tax, discount].every(Number.isSafeInteger) || price < 0 || qty <= 0 || tax < 0 || tax > 10000 || discount < 0 || discount > 10000) throw new RangeError('errors.invalid');
  const gross = roundDiv(BigInt(price) * BigInt(qty), 1000n);
  const ttc = roundDiv(gross * BigInt(10000 - discount), 10000n);
  const ht = roundDiv(ttc * 10000n, BigInt(10000 + tax));
  return { ttc: integer(ttc), ht: integer(ht), tax: integer(ttc - ht) };
}