import { execute } from '../api';
import { PIECES, formulaQuantity, formulaVariables, readNumber, variableKey } from './formula';

export interface Brand { id: number; name: string; products?: number }
/** What a product is sold in: piece, linear metre, square metre or cubic metre. */
export const UNITS = ['U', 'ML', 'M2', 'M3'] as const;
export const DIMENSIONS = ['length', 'width', 'thickness'] as const;
export type Dimension = (typeof DIMENSIONS)[number];
export interface Attribute {
  id: number; name: string; unit: string; position: number; values: string[];
  /** Typed at the counter, so never used to generate variants. */
  atSale: boolean;
  /** The size of a product this attribute gives, or ''. */
  dimension: Dimension | '';
}
export interface CategoryInfo { id: number; name: string; unit?: string; qtyFormula?: string }
export interface ProductAttributeValue { attributeId: number; value: string }

export const listBrands = () => execute<Brand[]>('list_brands');
export const listAttributes = () => execute<Attribute[]>('list_attributes');

export interface FormulaInput {
  key: string;
  /** Empty for a size no attribute holds: the screen names it from the key. */
  label: string;
  unit: string; value: string;
  /** Stored on the product, so shown but not asked. */
  fixed: boolean;
  /** Free text such as a quality grade: printed, not used in the quantity. */
  text: boolean;
  options: string[];
}
export interface SalePlan {
  formula: string;
  inputs: FormulaInput[];
  /** Converts a typed value to the formula's unit, such as millimetres to metres. */
  factors: Record<string, number>;
}
interface SaleProduct { unit: string; categoryId?: number | null; attributes?: ProductAttributeValue[] }

/** How many dimensions, in order, each unit multiplies the pieces by. */
const SIZES: Record<string, number> = { ML: 1, M2: 2, M3: 3 };
const METRES: Record<string, number> = { mm: 0.001, cm: 0.01, dm: 0.1 };

/** One asked (or stored) attribute value. A counter attribute is always asked, starting from the stored value. */
function attributeInput(key: string, attribute: Attribute, product: SaleProduct, numeric: boolean): FormulaInput {
  const stored = product.attributes?.find(item => item.attributeId === attribute.id)?.value ?? '';
  const known = stored !== '' && (!numeric || !Number.isNaN(readNumber(stored)));
  return { key, label: attribute.name, unit: attribute.unit, value: known ? stored : '', fixed: known && !attribute.atSale, text: !numeric, options: attribute.values };
}

const piecesInput = (label: string): FormulaInput => ({ key: PIECES, label, unit: '', value: '', fixed: false, text: false, options: [] });

/**
 * What the counter asks before adding a product, or null when its quantity is simply typed. The category's formula
 * wins; otherwise ML, M2 and M3 multiply the pieces by the product's sizes. Counter attributes are asked too.
 */
export function salePlan(product: SaleProduct, categories: CategoryInfo[], attributes: Attribute[]): SalePlan | null {
  let formula = categories.find(category => category.id === product.categoryId)?.qtyFormula?.trim() ?? '';
  const inputs: FormulaInput[] = [];
  const factors: Record<string, number> = {};
  const used = new Set<number>();
  if (formula) {
    for (const { key, label } of formulaVariables(formula)) {
      if (key === PIECES) { inputs.push(piecesInput(label)); continue; }
      const attribute = attributes.find(item => variableKey(item.name) === key);
      if (attribute) used.add(attribute.id);
      inputs.push(attribute ? attributeInput(key, attribute, product, true) : { key, label, unit: '', value: '', fixed: false, text: false, options: [] });
    }
  } else {
    const sizes = DIMENSIONS.slice(0, SIZES[product.unit] ?? 0);
    formula = ['Pieces', ...sizes].join(' * ');
    inputs.push(piecesInput('Pieces'));
    for (const size of sizes) {
      // Prefers the attribute the product has, when several could give this size.
      const matching = attributes.filter(item => item.dimension === size);
      const attribute = matching.find(item => product.attributes?.some(value => value.attributeId === item.id)) ?? matching[0];
      if (attribute) used.add(attribute.id);
      inputs.push(attribute ? attributeInput(size, attribute, product, true) : { key: size, label: '', unit: 'm', value: '', fixed: false, text: false, options: [] });
      factors[size] = METRES[attribute?.unit.trim().toLowerCase() ?? ''] ?? 1;
    }
  }
  for (const attribute of attributes) {
    if (!attribute.atSale || used.has(attribute.id) || !product.attributes?.some(item => item.attributeId === attribute.id)) continue;
    inputs.push(attributeInput(variableKey(attribute.name), attribute, product, false));
  }
  return inputs.length > 1 ? { formula, inputs, factors } : null;
}

/** The billed quantity in thousandths; throws when a value is missing or not a number. */
export function saleQuantity(plan: SalePlan, inputs: FormulaInput[]): number {
  const values = Object.fromEntries(inputs.filter(input => !input.text).map(input => [input.key, readNumber(input.value) * (plan.factors[input.key] ?? 1)]));
  if (inputs.some(input => !input.value.trim()) || Object.values(values).some(value => Number.isNaN(value))) throw new Error('errors.formulaValue');
  return formulaQuantity(plan.formula, values);
}

/** Detail printed after the product name: the asked sizes, other asked values, then the pieces ("25×100 · 462 Pcs"). */
export function formulaDetail(inputs: FormulaInput[], plan: SalePlan): string {
  const asked = inputs.filter(input => !input.fixed && input.key !== PIECES);
  const written = (input: FormulaInput) => `${input.value.trim()}${input.unit}`;
  const sizes = asked.filter(input => !input.text).map(written).join('×');
  // Pieces that are the quantity itself (sold by the unit) are not repeated.
  const pieces = variableKey(plan.formula) === PIECES ? '' : inputs.find(input => input.key === PIECES)?.value.trim();
  return [sizes, ...asked.filter(input => input.text).map(written), pieces ? `${pieces} Pcs` : ''].filter(Boolean).join(' · ');
}
