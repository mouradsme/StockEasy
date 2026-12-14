import { escapeHtml } from '../../lib/print';
import { printPage } from '../../lib/printPreview.svelte';
import { t, locale, languages } from '../../lib/i18n.svelte';
import { setting } from '../../lib/settings.svelte';
import { date, money, quantity } from '../../lib/format';
import type { Purchase } from './types';

/** Prints a plain A4 purchase order ("bon de commande") that can be handed or faxed to the supplier. */
export async function printPurchase(purchase: Purchase): Promise<void> {
  const dir = languages.find(item => item.code === locale.code)?.dir ?? 'ltr';
  const company = ['company.name', 'company.address', 'company.phone'].map(key => setting(key, '')).filter(Boolean);
  const rows = purchase.lines.map(line => `<tr><td>${escapeHtml(line.name)}</td><td class="n">${escapeHtml(quantity(line.qty))} ${escapeHtml(line.unit)}</td><td class="n">${escapeHtml(money(line.unitCost))}</td><td class="n">${escapeHtml(money(line.total ?? 0))}</td></tr>`).join('');
  const title = purchase.status === 'received' ? t('supply.printReceivedTitle') : t('supply.printTitle');
  const html = `<!doctype html><html lang="${escapeHtml(locale.code)}" dir="${dir}"><head><meta charset="utf-8"><title>${escapeHtml(title)}</title><style>
    @page { size: A4; margin: 16mm; }
    body { font: 12pt/1.45 'Segoe UI', Arial, sans-serif; color: black; }
    header { display: flex; justify-content: space-between; gap: 2rem; margin-bottom: 1.5rem; }
    h1 { font-size: 20pt; margin: 0 0 .3rem; }
    .box { border: 1px solid gray; border-radius: 6px; padding: .6rem .8rem; min-width: 40%; }
    table { width: 100%; border-collapse: collapse; margin-top: 1rem; }
    th, td { border: 1px solid gray; padding: .45rem .6rem; text-align: start; }
    th { background: whitesmoke; }
    .n { text-align: end; white-space: nowrap; }
    .total { font-size: 14pt; font-weight: 700; }
    footer { margin-top: 3rem; display: flex; justify-content: space-between; }
  </style></head><body>
    <header><div><h1>${escapeHtml(title)}</h1><div>${escapeHtml(purchase.number ?? '')}</div><div>${escapeHtml(date(purchase.date))}</div></div>
    <div class="box">${company.map(line => `<div>${escapeHtml(line)}</div>`).join('')}</div></header>
    <div class="box"><strong>${escapeHtml(t('supply.supplier'))} :</strong> ${escapeHtml(purchase.supplierName)}${purchase.supplierPhone ? `<div>${escapeHtml(purchase.supplierPhone)}</div>` : ''}${purchase.supplierAddress ? `<div>${escapeHtml(purchase.supplierAddress)}</div>` : ''}</div>
    <table><thead><tr><th>${escapeHtml(t('supply.product'))}</th><th class="n">${escapeHtml(t('supply.quantity'))}</th><th class="n">${escapeHtml(t('supply.unitCost'))}</th><th class="n">${escapeHtml(t('supply.lineTotal'))}</th></tr></thead>
    <tbody>${rows}</tbody><tfoot><tr><td colspan="3" class="n total">${escapeHtml(t('supply.total'))}</td><td class="n total">${escapeHtml(money(purchase.total))}</td></tr></tfoot></table>
    ${purchase.note ? `<p>${escapeHtml(purchase.note)}</p>` : ''}
    <footer><div>${escapeHtml(t('supply.signature'))}</div><div>${escapeHtml(t('supply.supplierSignature'))}</div></footer>
  </body></html>`;
  await printPage(html);
}
