import { afterEach, describe, expect, it, vi } from 'vitest';
import { printHtml } from './print';

function harness(fonts: Promise<unknown> = Promise.resolve()) {
  const printWindow = Object.assign(new EventTarget(), { print: vi.fn(), focus: vi.fn() });
  const frame = Object.assign(new EventTarget(), {
    setAttribute: vi.fn(), remove: vi.fn(), style: { cssText: '' }, srcdoc: '',
    contentDocument: { fonts: { ready: fonts } }, contentWindow: printWindow,
  });
  class Element {
    isConnected = true;
    focus = vi.fn();
  }
  const previousFocus = new Element();
  const append = vi.fn();
  vi.stubGlobal('HTMLElement', Element);
  vi.stubGlobal('document', { body: { append }, activeElement: previousFocus, createElement: () => frame });
  return { frame, printWindow, append, previousFocus };
}

afterEach(() => { vi.unstubAllGlobals(); vi.useRealTimers(); });

describe('print iframe lifecycle', () => {
  it('waits for load and fonts, then retains the frame until afterprint', async () => {
    let ready!: () => void;
    const fonts = new Promise<void>(resolve => { ready = resolve; });
    const { frame, printWindow, append, previousFocus } = harness(fonts);
    const printed = printHtml('<!doctype html><p>Receipt</p>');
    expect(append).toHaveBeenCalledWith(frame);
    expect(printWindow.print).not.toHaveBeenCalled();
    expect(frame.setAttribute).toHaveBeenCalledWith('sandbox', 'allow-same-origin allow-modals');
    frame.dispatchEvent(new Event('load'));
    await Promise.resolve();
    expect(printWindow.print).not.toHaveBeenCalled();
    ready();
    await Promise.resolve();
    expect(printWindow.print).toHaveBeenCalledOnce();
    expect(frame.remove).not.toHaveBeenCalled();
    printWindow.dispatchEvent(new Event('afterprint'));
    await printed;
    expect(frame.remove).toHaveBeenCalledOnce();
    expect(previousFocus.focus).toHaveBeenCalledOnce();
  });
  it('cleans up failed loads without invoking print', async () => {
    const { frame, printWindow } = harness();
    const printed = printHtml('');
    const failure = expect(printed).rejects.toThrow('errors.printFailed');
    frame.dispatchEvent(new Event('error'));
    await failure;
    expect(frame.remove).toHaveBeenCalledOnce();
    expect(printWindow.print).not.toHaveBeenCalled();
  });
  it('rejects concurrent jobs and bounds missing afterprint events', async () => {
    vi.useFakeTimers();
    const { frame } = harness();
    const printed = printHtml('', { timeoutMs: 1000 });
    const failure = expect(printed).rejects.toThrow('errors.printTimeout');
    await expect(printHtml('')).rejects.toThrow('errors.busy');
    frame.dispatchEvent(new Event('load'));
    await vi.advanceTimersByTimeAsync(1000);
    await failure;
    expect(frame.remove).toHaveBeenCalledOnce();
  });
  it('does not print after a font wait has timed out', async () => {
    vi.useFakeTimers();
    let ready!: () => void;
    const { frame, printWindow } = harness(new Promise<void>(resolve => { ready = resolve; }));
    const printed = printHtml('', { timeoutMs: 1000 });
    const failure = expect(printed).rejects.toThrow('errors.printTimeout');
    frame.dispatchEvent(new Event('load'));
    await vi.advanceTimersByTimeAsync(1000);
    await failure;
    ready();
    await Promise.resolve();
    expect(printWindow.print).not.toHaveBeenCalled();
  });
});