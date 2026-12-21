/** Dates are stored as ISO (yyyy-mm-dd) and always shown and typed as DD/MM/YYYY. */

const pad = (value: number) => String(value).padStart(2, '0');

/** yyyy-mm-dd → dd/mm/yyyy; anything else → ''. */
export function toDisplay(iso: string | null | undefined): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso ?? '');
  return match ? `${match[3]}/${match[2]}/${match[1]}` : '';
}

function valid(year: number, month: number, day: number): string | undefined {
  if (year < 1900 || year > 2999 || month < 1 || month > 12 || day < 1) return undefined;
  const last = new Date(year, month, 0).getDate();
  return day > last ? undefined : `${year}-${pad(month)}-${pad(day)}`;
}

/**
 * Reads what was typed as day/month/year, with "/", "-", "." or spaces between the parts, or as 8 digits (21122026).
 * Two-digit years mean 20xx. Returns the ISO date, null when empty, undefined when it is not a real date.
 * With `complete`, only a four-digit year counts, so a date being typed is not taken for another one.
 */
export function fromDisplay(text: string, complete = false): string | null | undefined {
  const value = text.trim()
    .replace(/[٠-٩]/g, digit => String(digit.charCodeAt(0) - 0x0660))
    .replace(/[۰-۹]/g, digit => String(digit.charCodeAt(0) - 0x06f0));
  if (!value) return null;
  const compact = /^(\d{2})(\d{2})(\d{4})$/.exec(value);
  const parts = compact ?? /^(\d{1,2})[/.\-\s]+(\d{1,2})[/.\-\s]+(\d{4}|\d{2})$/.exec(value);
  if (!parts) return undefined;
  if (complete && parts[3].length !== 4) return undefined;
  const year = parts[3].length === 2 ? 2000 + Number(parts[3]) : Number(parts[3]);
  return valid(year, Number(parts[2]), Number(parts[1]));
}

/** dd/mm for short chart labels. */
export function dayMonth(date: Date): string { return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}`; }

/** A local Date as dd/mm/yyyy. */
export function displayDate(date: Date): string { return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()}`; }
