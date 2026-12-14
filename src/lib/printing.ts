import { execute } from './api';
import { printPage } from './printPreview.svelte';
import { defaultTemplate, render, renderZReport, type DocumentKind, type PrintData, type RegisterReport, type Template } from './print';

export type TemplateKind = DocumentKind | 'zreport';
export interface StoredTemplate { id: number; kind: TemplateKind; name: string; language: string; isDefault: boolean; body: Template }

/** The template marked as default for a kind, or null when none is stored. */
export async function defaultTemplateFor(kind: TemplateKind): Promise<StoredTemplate | null> {
  const templates = await execute<StoredTemplate[]>('list_templates', { kind });
  return templates.find(template => template.isDefault) ?? null;
}

/** Prints a saved document with the default template of its kind, in that template's language. */
export async function printDocument(id: number, kind: DocumentKind, fallbackLanguage: string): Promise<void> {
  const [data, selected] = await Promise.all([execute<PrintData>('document_print_data', { id }), defaultTemplateFor(kind)]);
  await printPage(render(selected?.body ?? defaultTemplate(kind), data, selected?.language ?? fallbackLanguage));
}

/** Prints a register report with the default Z-report template when one exists. */
export async function printRegisterReport(report: RegisterReport, company: Record<string, string>, fallbackLanguage: string): Promise<void> {
  const selected = await defaultTemplateFor('zreport');
  await printPage(renderZReport(report, company, selected?.language ?? fallbackLanguage, selected?.body.paper ?? '80mm', selected?.body));
}
