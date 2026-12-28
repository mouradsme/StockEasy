/**
 * Quantity formulas: a category can bill its products by a computed quantity, for example wood sold by the
 * linear metre ("Pieces * Longueur / 100") or by volume ("Pieces * Longueur * Largeur * Epaisseur / 1000000").
 * A formula only knows numbers, + - * / and parentheses, and variable names. "Pieces" is the number of pieces
 * sold; any other name is a product attribute (accents, spaces and case are ignored). No code is ever run.
 */

export const PIECES = 'pieces';

type Node = { kind: 'number'; value: number } | { kind: 'variable'; name: string; label: string } | { kind: 'unary'; operand: Node } | { kind: 'binary'; operator: '+' | '-' | '*' | '/'; left: Node; right: Node };

/** The key a name is matched by: "Épaisseur " and "epaisseur" are the same variable. */
export function variableKey(name: string): string {
  return name.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^\p{L}\p{N}]/gu, '').toLowerCase();
}

/** Reads a number typed with a dot or a comma ("4,50"); NaN when it is not one. */
export function readNumber(text: string): number {
  const cleaned = text.trim().replace(/\s/g, '').replace(',', '.');
  return /^-?\d+(\.\d+)?$/.test(cleaned) ? Number(cleaned) : NaN;
}

function fail(): never { throw new Error('errors.invalidFormula'); }

export function parseFormula(text: string): Node {
  if (text.length > 500) fail();
  const tokens = text.match(/\d+(?:[.,]\d+)?|[\p{L}_][\p{L}\p{N}_]*|[-+*/()]|\S/gu) ?? [];
  let position = 0;
  const peek = () => tokens[position];
  function primary(): Node {
    const token = tokens[position++];
    if (token === undefined) fail();
    if (token === '(') { const node = sum(); if (tokens[position++] !== ')') fail(); return node; }
    if (token === '-') return { kind: 'unary', operand: primary() };
    if (/^\d/.test(token)) return { kind: 'number', value: Number(token.replace(',', '.')) };
    if (/^[\p{L}_]/u.test(token)) return { kind: 'variable', name: variableKey(token), label: token };
    return fail();
  }
  function product(): Node {
    let node = primary();
    while (peek() === '*' || peek() === '/') { const operator = tokens[position++] as '*' | '/'; node = { kind: 'binary', operator, left: node, right: primary() }; }
    return node;
  }
  function sum(): Node {
    let node = product();
    while (peek() === '+' || peek() === '-') { const operator = tokens[position++] as '+' | '-'; node = { kind: 'binary', operator, left: node, right: product() }; }
    return node;
  }
  const node = sum();
  if (position !== tokens.length) fail();
  return node;
}

/** The variables a formula uses, in order of first use, with the spelling of the formula. */
export function formulaVariables(text: string): { key: string; label: string }[] {
  const found = new Map<string, string>();
  const walk = (node: Node): void => {
    if (node.kind === 'variable') { if (!found.has(node.name)) found.set(node.name, node.label); }
    else if (node.kind === 'unary') walk(node.operand);
    else if (node.kind === 'binary') { walk(node.left); walk(node.right); }
  };
  walk(parseFormula(text));
  return [...found].map(([key, label]) => ({ key, label }));
}

export function evaluateFormula(text: string, values: Record<string, number>): number {
  const walk = (node: Node): number => {
    switch (node.kind) {
      case 'number': return node.value;
      case 'variable': { const value = values[node.name]; if (value === undefined || !Number.isFinite(value)) throw new Error('errors.formulaValue'); return value; }
      case 'unary': return -walk(node.operand);
      case 'binary': {
        const left = walk(node.left), right = walk(node.right);
        if (node.operator === '/' && right === 0) throw new Error('errors.formulaValue');
        return node.operator === '+' ? left + right : node.operator === '-' ? left - right : node.operator === '*' ? left * right : left / right;
      }
    }
  };
  return walk(parseFormula(text));
}

/** The billed quantity in thousandths (1000 = 1 unit), rounded half away from zero; at least one thousandth. */
export function formulaQuantity(text: string, values: Record<string, number>): number {
  const result = evaluateFormula(text, values);
  const thousandths = Math.sign(result) * Math.round(Math.abs(result) * 1000);
  if (!Number.isSafeInteger(thousandths) || thousandths < 1) throw new Error('errors.formulaValue');
  return thousandths;
}

/**
 * The measure of one piece in billionths of the unit, rounded up to the given number of decimals (0 to 9).
 */
export function formulaMeasure(text: string, values: Record<string, number>, decimals: number): number {
  const places = Math.min(9, Math.max(0, Math.trunc(decimals)));
  const scaled = evaluateFormula(text, { ...values, [PIECES]: 1 }) * 10 ** places;
  // The margin absorbs binary noise, so that an exact value is not pushed one step up.
  const measure = Math.ceil(scaled - Math.max(1e-6, scaled * 1e-12)) * 10 ** (9 - places);
  if (!Number.isSafeInteger(measure) || measure < 1) throw new Error('errors.formulaValue');
  return measure;
}

/** Whether a formula can be saved: empty (no formula) or parsable. */
export function formulaValid(text: string): boolean {
  if (!text.trim()) return true;
  try { parseFormula(text); return true; } catch { return false; }
}
