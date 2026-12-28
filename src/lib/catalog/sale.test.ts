import { describe, expect, it } from 'vitest';
import { convertSize, formulaDetail, measureText, salePlan, saleQuantity, type Attribute, type FormulaInput, type SalePlan } from './catalog';

const attribute = (id: number, name: string, unit: string, dimension: Attribute['dimension'] = '', atSale = false): Attribute =>
  ({ id, name, unit, dimension, atSale, position: id, values: [] });
const attributes = [
  attribute(1, 'Longueur', 'cm', 'length'), attribute(2, 'Largeur', 'cm', 'width'),
  attribute(3, 'Epaisseur', 'mm', 'thickness'), attribute(4, 'Choix', '', '', true),
];
const fill = (plan: SalePlan, values: Record<string, string>): FormulaInput[] =>
  plan.inputs.map(input => input.key in values ? { ...input, value: values[input.key] } : input);

describe('salePlan', () => {
  it('sells a unit product directly', () => {
    expect(salePlan({ unit: 'U', attributes: [] }, [], attributes)).toBeNull();
  });
  it('multiplies pieces by length in metres for ML', () => {
    const plan = salePlan({ unit: 'ML', attributes: [{ attributeId: 1, value: '450' }] }, [], attributes)!;
    expect(plan.inputs.map(input => [input.key, input.fixed])).toEqual([['pieces', false], ['length', true]]);
    expect(saleQuantity(plan, fill(plan, { pieces: '462' }), 6)).toEqual({ qty: 462000, measure: 4_500_000_000 });
  });
  it('asks length and width for M2', () => {
    const plan = salePlan({ unit: 'M2' }, [], attributes)!;
    expect(plan.inputs.map(input => input.key)).toEqual(['pieces', 'length', 'width']);
    expect(saleQuantity(plan, fill(plan, { pieces: '2', length: '244', width: '122' }), 6)).toEqual({ qty: 2000, measure: 2_976_800_000 });
  });
  it('converts millimetres of thickness for M3', () => {
    const plan = salePlan({ unit: 'M3', attributes: [{ attributeId: 3, value: '50' }] }, [], attributes)!;
    expect(saleQuantity(plan, fill(plan, { pieces: '10', length: '300', width: '20' }), 6)).toEqual({ qty: 10000, measure: 30_000_000 });
  });
  it('asks for a size in metres when no attribute holds that dimension', () => {
    const plan = salePlan({ unit: 'ML' }, [], [])!;
    expect(plan.inputs[1]).toMatchObject({ key: 'length', unit: 'm', fixed: false });
    expect(saleQuantity(plan, fill(plan, { pieces: '3', length: '2,5' }), 6)).toEqual({ qty: 3000, measure: 2_500_000_000 });
  });
  it('asks the counter sale attributes of a product and prints them', () => {
    const plan = salePlan({ unit: 'U', attributes: [{ attributeId: 4, value: '' }] }, [], attributes)!;
    expect(plan.inputs.map(input => [input.key, input.text])).toEqual([['pieces', false], ['choix', true]]);
    const inputs = fill(plan, { pieces: '3', choix: '1er' });
    expect(saleQuantity(plan, inputs, 6)).toEqual({ qty: 3000, measure: 0 });
    expect(formulaDetail(inputs)).toBe('1er');
  });
  it('asks a counter sale size even when the product stores one', () => {
    const sized = attributes.map(item => item.id === 1 ? { ...item, atSale: true } : item);
    const plan = salePlan({ unit: 'ML', attributes: [{ attributeId: 1, value: '450' }] }, [], sized)!;
    expect(plan.inputs[1]).toMatchObject({ value: '450', fixed: false });
    expect(formulaDetail(fill(plan, { pieces: '2' }), measureText(4_500_000_000, 'ML'))).toBe('450cm | 4.5 m');
  });
  it('lets a category formula win and still asks the counter sale attributes', () => {
    const categories = [{ id: 7, name: 'Rouge', qtyFormula: 'Pieces * Longueur / 100' }];
    const plan = salePlan({ unit: 'ML', categoryId: 7, attributes: [{ attributeId: 1, value: '450' }, { attributeId: 4, value: '' }] }, categories, attributes)!;
    expect(plan.formula).toBe('Pieces * Longueur / 100');
    expect(plan.inputs.map(input => input.key)).toEqual(['pieces', 'longueur', 'choix']);
    expect(saleQuantity(plan, fill(plan, { pieces: '462', choix: '1er' }), 6)).toEqual({ qty: 462000, measure: 4_500_000_000 });
  });
  it('keeps every decimal of one piece, rounding up past the chosen one', () => {
    const plan = salePlan({ unit: 'M3', attributes: [{ attributeId: 3, value: '27' }] }, [], attributes)!;
    const inputs = fill(plan, { pieces: '2', length: '420', width: '39' });
    expect(saleQuantity(plan, inputs, 6).measure).toBe(44_226_000);
    expect(saleQuantity(plan, inputs, 3).measure).toBe(45_000_000);
    expect(measureText(44_226_000, 'M3')).toBe('0.044226 m3');
  });
  it('converts the unit picked at the counter, with and without a category formula', () => {
    const inMetres = (inputs: FormulaInput[]) => inputs.map(input => input.key === 'length' || input.key === 'longueur' ? { ...input, unit: 'm' } : input);
    const automatic = salePlan({ unit: 'ML' }, [], attributes)!;
    expect(saleQuantity(automatic, inMetres(fill(automatic, { pieces: '1', length: '4.5' })), 6).measure).toBe(4_500_000_000);
    const categories = [{ id: 7, name: 'Rouge', qtyFormula: 'Pieces * Longueur / 100' }];
    const written = salePlan({ unit: 'ML', categoryId: 7 }, categories, attributes)!;
    expect(saleQuantity(written, inMetres(fill(written, { pieces: '1', longueur: '4.5' })), 6).measure).toBe(4_500_000_000);
    expect(convertSize('4,5', 'm', 'cm')).toBe('450');
  });
  it('uses the thickness the product holds, even when the formula names another one', () => {
    const all = [...attributes, attribute(5, 'Epaisseur bois', 'cm', 'thickness')];
    const categories = [{ id: 7, name: 'Hetre', qtyFormula: 'Pieces * Longueur * Largeur * Epaisseur / 10000000' }];
    for (const categoryId of [7, null]) {
      const plan = salePlan({ unit: 'M3', categoryId, attributes: [{ attributeId: 5, value: '2.7' }] }, categories, all)!;
      const inputs = plan.inputs.map(input => ({ ...input, value: input.value || (input.key === 'pieces' ? '1' : input.key === 'largeur' || input.key === 'width' ? '39' : '420') }));
      expect(saleQuantity(plan, inputs, 6).measure).toBe(44_226_000);
    }
  });
  it('rejects a size that is not a number', () => {
    const plan = salePlan({ unit: 'ML' }, [], attributes)!;
    expect(() => saleQuantity(plan, fill(plan, { pieces: '1', length: 'long' }), 6)).toThrow('errors.formulaValue');
  });
});
