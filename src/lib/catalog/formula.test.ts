import { describe, expect, it } from 'vitest';
import { evaluateFormula, formulaQuantity, formulaValid, formulaVariables, readNumber, variableKey } from './formula';

describe('quantity formulas', () => {
  it('bill red wood by the linear metre', () => {
    // 462 pieces of 450 cm = 2079 m, as on the shop's slips.
    expect(formulaQuantity('Pieces * Longueur / 100', { pieces: 462, longueur: 450 })).toBe(2_079_000);
  });
  it('respect precedence, parentheses and unary minus', () => {
    expect(evaluateFormula('2 + 3 * 4', {})).toBe(14);
    expect(evaluateFormula('(2 + 3) * 4', {})).toBe(20);
    expect(evaluateFormula('-(1 - 3)', {})).toBe(2);
    expect(evaluateFormula('4,5 * 2', {})).toBe(9);
  });
  it('match variables without accents, spaces or case', () => {
    expect(variableKey('Épaisseur')).toBe('epaisseur');
    expect(formulaVariables('Pieces * Longueur * Largeure * Epaisseur').map(item => item.key)).toEqual(['pieces', 'longueur', 'largeure', 'epaisseur']);
    expect(evaluateFormula('ÉPAISSEUR * 2', { epaisseur: 3 })).toBe(6);
  });
  it('reject anything that is not arithmetic', () => {
    for (const text of ['alert(1)', '2 +', '2 ** 3', '(1', 'a.b', '1; 2']) expect(formulaValid(text)).toBe(false);
    expect(formulaValid('')).toBe(true);
    expect(() => evaluateFormula('1 / Pieces', { pieces: 0 })).toThrow('errors.formulaValue');
    expect(() => evaluateFormula('Longueur', {})).toThrow('errors.formulaValue');
    expect(() => formulaQuantity('0 * Pieces', { pieces: 2 })).toThrow('errors.formulaValue');
  });
  it('read numbers typed with a comma', () => {
    expect(readNumber('4,50')).toBe(4.5);
    expect(readNumber('122x244')).toBeNaN();
  });
});
