import { describe, expect, it } from 'vitest';
import { formulaDetail, salePlan, saleQuantity, type Attribute, type FormulaInput, type SalePlan } from './catalog';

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
    expect(saleQuantity(plan, fill(plan, { pieces: '462' }))).toBe(2079000);
  });
  it('asks length and width for M2', () => {
    const plan = salePlan({ unit: 'M2' }, [], attributes)!;
    expect(plan.inputs.map(input => input.key)).toEqual(['pieces', 'length', 'width']);
    expect(saleQuantity(plan, fill(plan, { pieces: '2', length: '244', width: '122' }))).toBe(5954);
  });
  it('converts millimetres of thickness for M3', () => {
    const plan = salePlan({ unit: 'M3', attributes: [{ attributeId: 3, value: '50' }] }, [], attributes)!;
    expect(saleQuantity(plan, fill(plan, { pieces: '10', length: '300', width: '20' }))).toBe(300);
  });
  it('asks for a size in metres when no attribute holds that dimension', () => {
    const plan = salePlan({ unit: 'ML' }, [], [])!;
    expect(plan.inputs[1]).toMatchObject({ key: 'length', unit: 'm', fixed: false });
    expect(saleQuantity(plan, fill(plan, { pieces: '3', length: '2,5' }))).toBe(7500);
  });
  it('asks the counter sale attributes of a product and prints them', () => {
    const plan = salePlan({ unit: 'U', attributes: [{ attributeId: 4, value: '' }] }, [], attributes)!;
    expect(plan.inputs.map(input => [input.key, input.text])).toEqual([['pieces', false], ['choix', true]]);
    const inputs = fill(plan, { pieces: '3', choix: '1er' });
    expect(saleQuantity(plan, inputs)).toBe(3000);
    expect(formulaDetail(inputs, plan)).toBe('1er');
  });
  it('asks a counter sale size even when the product stores one', () => {
    const sized = attributes.map(item => item.id === 1 ? { ...item, atSale: true } : item);
    const plan = salePlan({ unit: 'ML', attributes: [{ attributeId: 1, value: '450' }] }, [], sized)!;
    expect(plan.inputs[1]).toMatchObject({ value: '450', fixed: false });
    expect(formulaDetail(fill(plan, { pieces: '2' }), plan)).toBe('450cm · 2 Pcs');
  });
  it('lets a category formula win and still asks the counter sale attributes', () => {
    const categories = [{ id: 7, name: 'Rouge', qtyFormula: 'Pieces * Longueur / 100' }];
    const plan = salePlan({ unit: 'ML', categoryId: 7, attributes: [{ attributeId: 1, value: '450' }, { attributeId: 4, value: '' }] }, categories, attributes)!;
    expect(plan.formula).toBe('Pieces * Longueur / 100');
    expect(plan.inputs.map(input => input.key)).toEqual(['pieces', 'longueur', 'choix']);
    expect(saleQuantity(plan, fill(plan, { pieces: '462', choix: '1er' }))).toBe(2079000);
  });
  it('rejects a size that is not a number', () => {
    const plan = salePlan({ unit: 'ML' }, [], attributes)!;
    expect(() => saleQuantity(plan, fill(plan, { pieces: '1', length: 'long' }))).toThrow('errors.formulaValue');
  });
});
