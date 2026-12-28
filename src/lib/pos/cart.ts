import { integer, lineTotals, roundDiv } from '../money';

export interface Product {
  id: number; sku: string; name: string; unit: string; taxRate: number; stockQty: number;
  prices: { priceLevelId: number; price: number }[];
  variantCount?: number;
  categoryId?: number | null; attributes?: { attributeId: number; value: string }[];
}
export interface CartLine {
  /** Identifies the line on screen: one product can have several lines when each carries its own detail. */
  key: number;
  productId: number; name: string; sku: string; unit: string; qty: number; unitPrice: number; taxRate: number; discount: number;
  /** Printed after the name, such as the pieces behind a quantity computed by a formula. */
  detail?: string;
  /** Measure of one piece in billionths of the unit, for articles sold by length, area or volume. */
  measure?: number;
  /** The price was typed at the counter because the article had none: kept when the tariff has no price. */
  typedPrice?: boolean;
}
let nextKey = 1;
/**
 * Adds one unit of a product, or adds to the line already holding it. A computed quantity (with its detail text)
 * always gets a line of its own.
 */
export function addProduct(lines: CartLine[], product: Product, priceLevelId: number, computed?: { qty: number; detail: string; measure?: number }): CartLine[] {
  const price = product.prices.find(item => item.priceLevelId === priceLevelId);
  if (!price) throw new Error('errors.priceMissing');
  const previous = computed ? undefined : lines.find(line => line.productId === product.id && !line.detail);
  if (previous) return lines.map(line => line === previous ? { ...line, qty: integer(BigInt(line.qty) + 1000n) } : line);
  return [...lines, { key: nextKey++, productId: product.id, name: product.name, sku: product.sku, unit: product.unit, qty: computed?.qty ?? 1000, unitPrice: price.price, taxRate: product.taxRate, discount: 0, ...(computed?.detail ? { detail: computed.detail } : {}), ...(computed?.measure ? { measure: computed.measure } : {}) }];
}
export function cartTotals(lines: CartLine[], discount: number) {
  if (!Number.isSafeInteger(discount) || discount < 0 || discount > 10000) throw new Error('errors.invalid');
  const base = lines.map(line => lineTotals(line.unitPrice, line.qty, line.taxRate, line.discount, line.measure));
  const gross = base.reduce((sum, line) => sum + BigInt(line.ttc), 0n);
  const target = roundDiv(gross * BigInt(10000 - discount), 10000n);
  let cumulative = 0n;
  let allocated = 0n;
  const rows = base.map((line, index) => {
    cumulative += BigInt(line.ttc);
    const next = gross ? roundDiv(target * cumulative, gross) : 0n;
    const ttc = next - allocated;
    allocated = next;
    const ht = roundDiv(ttc * 10000n, BigInt(10000 + lines[index].taxRate));
    return { ttc: integer(ttc), ht: integer(ht), tax: integer(ttc - ht) };
  });
  return { rows, subtotal: integer(gross), ttc: integer(target), ht: integer(rows.reduce((sum, row) => sum + BigInt(row.ht), 0n)), tax: integer(rows.reduce((sum, row) => sum + BigInt(row.tax), 0n)) };
}