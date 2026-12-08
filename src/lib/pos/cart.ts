import { integer, lineTotals, roundDiv } from '../money';

export interface Product {
  id: number; sku: string; name: string; unit: string; taxRate: number; stockQty: number;
  prices: { priceLevelId: number; price: number }[];
}
export interface CartLine {
  productId: number; name: string; sku: string; unit: string; qty: number; unitPrice: number; taxRate: number; discount: number;
}
export function addProduct(lines: CartLine[], product: Product, priceLevelId: number): CartLine[] {
  const price = product.prices.find(item => item.priceLevelId === priceLevelId);
  if (!price) throw new Error('errors.priceMissing');
  const previous = lines.find(line => line.productId === product.id);
  if (previous) return lines.map(line => line === previous ? { ...line, qty: integer(BigInt(line.qty) + 1000n) } : line);
  return [...lines, { productId: product.id, name: product.name, sku: product.sku, unit: product.unit, qty: 1000, unitPrice: price.price, taxRate: product.taxRate, discount: 0 }];
}
export function cartTotals(lines: CartLine[], discount: number) {
  if (!Number.isSafeInteger(discount) || discount < 0 || discount > 10000) throw new Error('errors.invalid');
  const base = lines.map(line => lineTotals(line.unitPrice, line.qty, line.taxRate, line.discount));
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