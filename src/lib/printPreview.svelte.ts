import { invoke } from '@tauri-apps/api/core';
import { isDesktop } from './api';
import { printHtml } from './print';
import { setting } from './settings.svelte';

export interface Printer { name: string; isDefault: boolean }
export type Paper = 'ticket' | 'page';
interface Request { html: string; paper: Paper; resolve: () => void; reject: (error: unknown) => void }

/** The page waiting in the app's own print preview (replaces the browser/Windows preview). */
export const preview = $state<{ request: Request | null }>({ request: null });

/** Receipts go to the ticket printer, A4/A5 pages to the document printer. */
export function paperOf(html: string): Paper { return /@page\s*\{[^}]*size:\s*A[45]/i.test(html) ? 'page' : 'ticket'; }
export function printerFor(paper: Paper): string { return setting(paper === 'ticket' ? 'printing.ticketPrinter' : 'printing.documentPrinter', ''); }

export async function listPrinters(): Promise<Printer[]> { return isDesktop ? invoke<Printer[]>('list_printers') : []; }

/** Sends the page straight to a printer, without any dialog. */
export async function printSilently(html: string, printer: string, copies = 1): Promise<void> {
  await invoke('print_silent', { html, printer: printer || null, copies });
}

/** Prints a page: straight to the printer when direct printing is on, otherwise through the app's preview. */
export async function printPage(html: string): Promise<void> {
  if (!isDesktop) return printHtml(html);
  const paper = paperOf(html);
  if (setting('printing.direct') === '1') return printSilently(html, printerFor(paper));
  if (preview.request) throw new Error('errors.busy');
  return new Promise<void>((resolve, reject) => { preview.request = { html, paper, resolve, reject }; });
}
