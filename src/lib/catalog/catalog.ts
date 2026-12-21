import { execute } from '../api';
import { PIECES, formulaVariables, readNumber, variableKey } from './formula';

export interface Brand { id: number; name: string; products?: number }
export interface Attribute { id: number; name: string; unit: string; position: number; values: string[] }
export interface CategoryInfo { id: number; name: string; unit?: string; qtyFormula?: string }
export interface ProductAttributeValue { attributeId: number; value: string }

export const listBrands = () => execute<Brand[]>('list_brands');
export const listAttributes = () => execute<Attribute[]>('list_attributes');

/** The quantity formula that applies to a product (its category's), or '' to sell by plain quantity. */
export function formulaOf(product: { categoryId?: number | null }, categories: CategoryInfo[]): string {
  return categories.find(category => category.id === product.categoryId)?.qtyFormula?.trim() ?? '';
}

export interface FormulaInput { key: string; label: string; unit: string; value: string; fixed: boolean }

/**
 * The values a formula needs for a product: Pieces always asked, attributes the product has filled in,
 * and inputs for the others (such as the length and width of a beech plank, measured at sale time).
 */
export function formulaInputs(formula: string, product: { attributes?: ProductAttributeValue[] }, attributes: Attribute[]): FormulaInput[] {
  return formulaVariables(formula).map(({ key, label }) => {
    if (key === PIECES) return { key, label, unit: '', value: '', fixed: false };
    const attribute = attributes.find(item => variableKey(item.name) === key);
    const stored = attribute && product.attributes?.find(item => item.attributeId === attribute.id)?.value;
    const known = stored !== undefined && !Number.isNaN(readNumber(stored));
    return { key, label: attribute?.name ?? label, unit: attribute?.unit ?? '', value: known ? stored : '', fixed: known };
  });
}

/** Detail printed after the product name: the asked sizes, then the pieces ("25×100 · 462 Pcs"). */
export function formulaDetail(inputs: FormulaInput[]): string {
  const sizes = inputs.filter(input => !input.fixed && input.key !== PIECES).map(input => `${input.value.trim()}${input.unit}`);
  const pieces = inputs.find(input => input.key === PIECES)?.value.trim();
  return [sizes.join('×'), pieces ? `${pieces} Pcs` : ''].filter(Boolean).join(' · ');
}
