import { execute } from '../api';
import { PIECES, formulaMeasure, formulaVariables, readNumber, variableKey } from './formula';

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
  /** A length, width or thickness: the unit can be chosen where it is typed. */
  size?: Dimension;
}
export interface SalePlan {
  formula: string;
  inputs: FormulaInput[];
  /** How many metres one of the formula's own units is worth, for each size. */
  bases: Record<string, number>;
  /** The size product built from the unit, rather than a formula written on the category. */
  automatic: boolean;
}
interface SaleProduct { unit: string; categoryId?: number | null; attributes?: ProductAttributeValue[] }

/** How many dimensions, in order, each unit multiplies the pieces by. */
const SIZES: Record<string, number> = { ML: 1, M2: 2, M3: 3 };
export const SIZE_UNITS = ['mm', 'cm', 'm'];
const METRES: Record<string, number> = { mm: 0.001, cm: 0.01, dm: 0.1, m: 1 };
const metres = (unit: string) => METRES[unit.trim().toLowerCase()] ?? 1;
/** What a formula written on a category expects, whatever unit the sizes are typed in. */
const FORMULA_UNITS: Record<Dimension, string> = { length: 'cm', width: 'cm', thickness: 'mm' };

/** The same size in another unit; text that is not a number is left as it is. */
export function convertSize(text: string, from: string, to: string): string {
  const value = readNumber(text);
  if (Number.isNaN(value) || metres(from) === metres(to)) return text;
  return String(Number((value * metres(from) / metres(to)).toFixed(9)));
}

/** One asked (or stored) attribute value. A counter attribute is always asked, starting from the stored value. */
function attributeInput(key: string, attribute: Attribute, product: SaleProduct, numeric: boolean): FormulaInput {
  const stored = product.attributes?.find(item => item.attributeId === attribute.id)?.value ?? '';
  const known = stored !== '' && (!numeric || !Number.isNaN(readNumber(stored)));
  return { key, label: attribute.name, ...(numeric && attribute.dimension ? { size: attribute.dimension } : {}), unit: attribute.unit, value: known ? stored : '', fixed: known && !attribute.atSale, text: !numeric, options: attribute.values };
}

const piecesInput = (label: string): FormulaInput => ({ key: PIECES, label, unit: '', value: '', fixed: false, text: false, options: [] });

/**
 * What the counter asks before adding a product, or null when its quantity is simply typed. The category's formula
 * wins; otherwise ML, M2 and M3 multiply the pieces by the product's sizes. Counter attributes are asked too.
 */
export function salePlan(product: SaleProduct, categories: CategoryInfo[], attributes: Attribute[]): SalePlan | null {
  let formula = categories.find(category => category.id === product.categoryId)?.qtyFormula?.trim() ?? '';
  const inputs: FormulaInput[] = [];
  const bases: Record<string, number> = {};
  const automatic = !formula;
  const used = new Set<number>();
  if (formula) {
    for (const { key, label } of formulaVariables(formula)) {
      if (key === PIECES) { inputs.push(piecesInput(label)); continue; }
      let attribute = attributes.find(item => variableKey(item.name) === key);
      // A formula names one size attribute; a product may hold that size under another, such as solid wood's thickness.
      const has = (id: number) => product.attributes?.some(value => value.attributeId === id);
      if (attribute?.dimension && !has(attribute.id)) {
        const dimension = attribute.dimension;
        attribute = attributes.find(item => item.dimension === dimension && has(item.id)) ?? attribute;
      }
      if (attribute) used.add(attribute.id);
      if (attribute?.dimension) bases[key] = metres(FORMULA_UNITS[attribute.dimension]);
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
      inputs.push(attribute ? attributeInput(size, attribute, product, true) : { key: size, label: '', size, unit: 'm', value: '', fixed: false, text: false, options: [] });
      bases[size] = 1;
    }
  }
  for (const attribute of attributes) {
    if (!attribute.atSale || used.has(attribute.id) || !product.attributes?.some(item => item.attributeId === attribute.id)) continue;
    inputs.push(attributeInput(variableKey(attribute.name), attribute, product, false));
  }
  if (inputs.length < 2 && !inputs.some(input => input.key !== PIECES)) return null;
  // Pieces are always asked: they are the quantity, even when the formula does not name them.
  if (!inputs.some(input => input.key === PIECES)) inputs.unshift(piecesInput('Pieces'));
  return { formula, inputs, bases, automatic };
}

/** Whether the formula uses sizes, so that each piece has a measure. */
export const isMeasured = (plan: SalePlan) => formulaVariables(plan.formula).some(variable => variable.key !== PIECES);

/**
 * The quantity (whole pieces, in thousandths) and the measure of one piece (billionths of the unit, 0 when the
 * formula uses no size); throws when a value is missing or not a number.
 */
export function saleQuantity(plan: SalePlan, inputs: FormulaInput[], decimals: number): { qty: number; measure: number } {
  const values = Object.fromEntries(inputs.filter(input => !input.text).map(input => [input.key, readNumber(input.value) * (input.size ? metres(input.unit) / (plan.bases[input.key] ?? 1) : 1)]));
  if (inputs.some(input => !input.value.trim()) || Object.values(values).some(value => Number.isNaN(value))) throw new Error('errors.formulaValue');
  const pieces = values[PIECES];
  if (!Number.isInteger(pieces) || pieces < 1 || !Number.isSafeInteger(pieces * 1000)) throw new Error('errors.invalidQuantity');
  return { qty: pieces * 1000, measure: isMeasured(plan) ? formulaMeasure(plan.formula, values, decimals) : 0 };
}

export const unitSymbol = (unit: string) => unit === 'ML' ? 'm' : unit === 'M2' || unit === 'M3' ? unit.toLowerCase() : unit;

/** A measure as printed: "0.044226 m3". */
export function measureText(measure: number, unit: string): string {
  const [whole, fraction] = (measure / 1e9).toFixed(9).split('.');
  const digits = fraction.replace(/0+$/, '');
  return `${digits ? `${whole}.${digits}` : whole} ${unitSymbol(unit)}`.trim();
}

/** Detail printed after the product name: the asked sizes and other values, then the measure of one piece. */
export function formulaDetail(inputs: FormulaInput[], measure = ''): string {
  const asked = inputs.filter(input => !input.fixed && input.key !== PIECES);
  const written = (input: FormulaInput) => `${input.value.trim()}${input.unit}`;
  const sizes = asked.filter(input => !input.text).map(written).join('×');
  const values = [sizes, ...asked.filter(input => input.text).map(written)].filter(Boolean).join(' · ');
  return [values, measure].filter(Boolean).join(' | ');
}
