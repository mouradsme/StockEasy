let printing = false;
export interface PrintOptions { timeoutMs?: number }

export async function printHtml(html: string, options: PrintOptions = {}): Promise<void> {
  if (typeof document === 'undefined' || !document.body) throw new Error('errors.printFailed');
  if (printing) throw new Error('errors.busy');
  const timeoutMs = options.timeoutMs ?? 120000;
  if (!Number.isFinite(timeoutMs) || timeoutMs < 1000 || timeoutMs > 300000) throw new Error('errors.invalid');
  printing = true;
  return new Promise<void>((resolve, reject) => {
    const frame = document.createElement('iframe');
    const previousFocus = document.activeElement;
    frame.setAttribute('aria-hidden', 'true');
    frame.setAttribute('tabindex', '-1');
    frame.setAttribute('sandbox', 'allow-same-origin allow-modals');
    frame.style.cssText = 'position:fixed;left:-10000px;top:0;width:210mm;height:297mm;border:0;opacity:0;pointer-events:none';
    let finished = false;
    let started = false;
    let printWindow: Window | null = null;
    const timer = setTimeout(() => finish(new Error('errors.printTimeout')), timeoutMs);

    function finish(error?: Error): void {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      printWindow?.removeEventListener('afterprint', afterPrint);
      frame.removeEventListener('load', loaded);
      frame.removeEventListener('error', failed);
      frame.remove();
      printing = false;
      if (previousFocus instanceof HTMLElement && previousFocus.isConnected) previousFocus.focus();
      if (error) reject(error); else resolve();
    }
    function afterPrint(): void { finish(); }
    function failed(): void { finish(new Error('errors.printFailed')); }
    async function loaded(): Promise<void> {
      if (started || finished) return;
      started = true;
      try {
        const content = frame.contentDocument;
        printWindow = frame.contentWindow;
        if (!content || !printWindow) throw new Error('errors.printFailed');
        if (content.fonts) await content.fonts.ready;
        if (finished) return;
        printWindow.addEventListener('afterprint', afterPrint, { once: true });
        printWindow.focus();
        printWindow.print();
      } catch { finish(new Error('errors.printFailed')); }
    }
    frame.addEventListener('load', loaded);
    frame.addEventListener('error', failed);
    frame.srcdoc = html;
    try { document.body.append(frame); } catch { failed(); }
  });
}