import { describe, expect, it } from 'vitest';
import { addProduct, cartTotals, type Product } from './cart';
const product: Product = { id: 1, sku: 'A', name: 'Article', unit: 'u', taxRate: 1900, stockQty: 5000, prices: [{ priceLevelId: 1, price: 11900 }] };
describe('cart', () => {
  it('merges products without mutating previous cart', () => {
    const original = addProduct([], product, 1);
    expect(addProduct(original, product, 1)[0].qty).toBe(2000);
    expect(original[0].qty).toBe(1000);
    expect(() => addProduct([], product, 2)).toThrow('errors.priceMissing');
  });
  it('allocates ticket discounts without losing minor units', () => {
    const lines = [1,2,3].map(productId => ({ ...addProduct([], product, 1)[0], productId, unitPrice: 1, taxRate: 0 }));
    const totals = cartTotals(lines, 5000);
    expect(totals.ttc).toBe(2);
    expect(totals.rows.map(row => row.ttc)).toEqual([1,0,1]);
  });
  it('preserves TTC = HT + tax for mixed rates and quantities', () => {
    const lines = [addProduct([], product, 1)[0], { ...addProduct([], product, 1)[0], productId: 2, taxRate: 900, qty: 250, discount: 1000 }];
    const totals = cartTotals(lines, 333);
    expect(totals.ht + totals.tax).toBe(totals.ttc);
    expect(totals.rows.reduce((sum, row) => sum + row.ttc, 0)).toBe(totals.ttc);
    expect(cartTotals([], 0).ttc).toBe(0);
    expect(() => cartTotals(lines, 10001)).toThrow();
  });
});describe('computed quantities', () => {
  it('get a line of their own with their detail', () => {
    const lines = addProduct(addProduct([], product, 1), product, 1, { qty: 2_079_000, detail: '462 Pcs × 450' });
    expect(lines).toHaveLength(2);
    expect(lines[1]).toMatchObject({ qty: 2_079_000, detail: '462 Pcs × 450' });
    expect(addProduct(lines, product, 1)[0].qty).toBe(2000);
    expect(new Set(lines.map(line => line.key)).size).toBe(2);
  });
});
