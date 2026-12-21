import { companyFields, customerFields, isAllowedField, lineColumns, totalFields } from './fields';
import type { Block, Template } from './types';

function invalid(): never { throw new RangeError('errors.invalidTemplate'); }
function record(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return invalid();
  const prototype = Object.getPrototypeOf(value);
  if (prototype !== Object.prototype && prototype !== null) return invalid();
  return value as Record<string, unknown>;
}
function keys(value: Record<string, unknown>, allowed: readonly string[]): void {
  if (Object.keys(value).some(key => !allowed.includes(key))) invalid();
}
function text(value: unknown): void {
  if (typeof value !== 'string' || value.length > 20000) invalid();
  for (const match of value.matchAll(/\{\{([^{}]+)\}\}/g)) if (!isAllowedField(match[1].trim())) invalid();
  if (value.replace(/\{\{[^{}]+\}\}/g, '').includes('{{') || value.replace(/\{\{[^{}]+\}\}/g, '').includes('}}')) invalid();
}
function selection(value: unknown, allowed: readonly string[]): void {
  if (!Array.isArray(value) || !value.length || value.length > allowed.length || new Set(value).size !== value.length || value.some(item => typeof item !== 'string' || !allowed.includes(item))) invalid();
}

export function validateTemplate(input: unknown): Template {
  const value = record(input);
  keys(value, ['version', 'paper', 'margins', 'blocks']);
  if (value.version !== undefined && value.version !== 1) invalid();
  if (value.paper !== 'A4' && value.paper !== 'A5' && value.paper !== '80mm') invalid();
  const margins = record(value.margins);
  keys(margins, ['top', 'right', 'bottom', 'left']);
  for (const side of ['top', 'right', 'bottom', 'left']) {
    if (typeof margins[side] !== 'number' || !Number.isSafeInteger(margins[side]) || margins[side] < 0 || margins[side] > 40) invalid();
  }
  if (Number(margins.left) + Number(margins.right) >= (value.paper === '80mm' ? 60 : 190)) invalid();
  if (!Array.isArray(value.blocks) || !value.blocks.length || value.blocks.length > 64) invalid();
  for (const raw of value.blocks) {
    const block = record(raw);
    if (block.align !== undefined && !['left', 'center', 'right'].includes(String(block.align))) invalid();
    switch (block.type) {
      case 'company': keys(block, ['type', 'fields', 'align']); if (block.fields !== undefined) selection(block.fields, companyFields); break;
      case 'customer': keys(block, ['type', 'fields']); if (block.fields !== undefined) selection(block.fields, customerFields); break;
      case 'heading': keys(block, ['type', 'text', 'align']); if (block.text !== undefined) text(block.text); break;
      case 'lines':
        keys(block, ['type', 'columns', 'framed']);
        if (block.columns !== undefined) selection(block.columns, lineColumns);
        if (block.framed !== undefined && typeof block.framed !== 'boolean') invalid();
        break;
      case 'party': case 'balance': case 'summary': keys(block, ['type']); break;
      case 'totals':
        keys(block, ['type', 'fields', 'words']);
        if (block.fields !== undefined) selection(block.fields, totalFields);
        if (block.words !== undefined && typeof block.words !== 'boolean') invalid();
        break;
      case 'text': keys(block, ['type', 'content', 'align']); text(block.content); break;
      case 'footer': keys(block, ['type', 'content', 'align']); if (block.content !== undefined) text(block.content); break;
      default: invalid();
    }
  }
  return {
    version: 1, paper: value.paper,
    margins: { top: Number(margins.top), right: Number(margins.right), bottom: Number(margins.bottom), left: Number(margins.left) },
    blocks: structuredClone(value.blocks) as Block[],
  };
}

export function parseTemplate(json: string): Template {
  if (json.length > 1000000) invalid();
  try { return validateTemplate(JSON.parse(json)); } catch { return invalid(); }
}

export function serializeTemplate(template: Template): string { return JSON.stringify(validateTemplate(template), null, 2); }