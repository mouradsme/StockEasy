/** A larger, coloured mouse pointer for the whole application, chosen in the settings. */

export const CURSOR_SIZES = { system: 0, normal: 32, large: 48, xlarge: 64 } as const;
export const CURSOR_COLORS = ['orange', 'black', 'white', 'red', 'blue', 'lime'] as const;
export const DEFAULT_CURSOR = { size: 'large', color: 'orange' } as const;

// Drawn on a 32 × 32 grid; `x`, `y` is the point that clicks.
const SHAPES = {
  arrow: { x: 3, y: 2, path: 'M3 2v24l6.5-6 4 10 5.5-2.3-4-9.7H24z' },
  hand: { x: 12, y: 2, path: 'M9.5 17V4.5a2.5 2.5 0 0 1 5 0V13a2.3 2.3 0 0 1 4.6.4 2.3 2.3 0 0 1 4.5.6 2.2 2.2 0 0 1 4.4.6V21c0 5.5-3.500 9-8.500 9h-2c-3 0-5-1.200-6.800-3.800L4.500 18.500a2.400 2.400 0 0 1 3.800-2.900z' },
  text: { x: 16, y: 16, path: 'M10 3h4.5L16 4.5 17.500 3H22v4h-3.500v18H22v4h-4.500L16 27.500 14.500 29H10v-4h3.500V7H10z' },
};
type Shape = keyof typeof SHAPES;

function image(shape: Shape, size: number, color: string): string {
  const outline = color === 'black' || color === 'blue' || color === 'red' ? 'white' : 'black';
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 32 32"><path d="${SHAPES[shape].path}" fill="${color}" stroke="${outline}" stroke-width="2" stroke-linejoin="round"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const known = (size: string, color: string) => ({
  pixels: CURSOR_SIZES[Object.hasOwn(CURSOR_SIZES, size) ? size as keyof typeof CURSOR_SIZES : DEFAULT_CURSOR.size],
  color: (CURSOR_COLORS as readonly string[]).includes(color) ? color : DEFAULT_CURSOR.color,
});

/** The CSS `cursor` value of one shape, or '' for the system's own pointer. */
export function cursorValue(shape: Shape, size: string, color: string): string {
  const { pixels, color: fill } = known(size, color);
  if (!pixels) return '';
  const scale = pixels / 32;
  const fallback = shape === 'arrow' ? 'default' : shape === 'hand' ? 'pointer' : 'text';
  return `url("${image(shape, pixels, fill)}") ${Math.round(SHAPES[shape].x * scale)} ${Math.round(SHAPES[shape].y * scale)}, ${fallback}`;
}

export const cursorImage = (size: string, color: string) => image('arrow', known(size, color).pixels || 32, known(size, color).color);

export function cursorCss(size: string, color: string): string {
  if (!known(size, color).pixels) return '';
  const rule = (selector: string, shape: Shape) => `${selector} { cursor: ${cursorValue(shape, size, color)} !important; }`;
  const clickable = ['button:not(:disabled)', 'a[href]', 'summary', 'select:not(:disabled)', 'label:has(input[type=checkbox], input[type=radio])', 'input:is([type=checkbox], [type=radio], [type=button], [type=submit]):not(:disabled)'];
  return [
    rule('html, html *, ::backdrop', 'arrow'),
    rule(clickable.flatMap(selector => [`html ${selector}`, `html ${selector} *`]).join(', '), 'hand'),
    rule('html input:not([type=checkbox], [type=radio], [type=button], [type=submit], [type=range], [type=color]), html textarea', 'text'),
  ].join('\n');
}

const STORED = 'stockeasy.cursor';

/** Applies the choice to the whole window and remembers it for the screens shown before the settings are read. */
export function applyCursor(choice?: { size: string; color: string }): void {
  let { size, color }: { size: string; color: string } = choice ?? DEFAULT_CURSOR;
  try {
    if (choice) localStorage.setItem(STORED, JSON.stringify(choice));
    else ({ size = size, color = color } = JSON.parse(localStorage.getItem(STORED) ?? '{}'));
  } catch {}
  let style = document.getElementById('app-cursor');
  if (!style) { style = document.createElement('style'); style.id = 'app-cursor'; document.head.append(style); }
  style.textContent = cursorCss(size, color);
}
