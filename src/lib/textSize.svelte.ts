/** Reading comfort: the whole interface scales from the root font size. Large is the default. */
export const textSizes = ['normal', 'large', 'xlarge'] as const;
export type TextSize = typeof textSizes[number];
export const textSize = $state<{ value: TextSize }>({ value: 'large' });

export function setTextSize(value: string): void {
  textSize.value = textSizes.includes(value as TextSize) ? value as TextSize : 'large';
  if (typeof document !== 'undefined') document.documentElement.dataset.textSize = textSize.value;
  try { localStorage.setItem('stockeasy.textSize', textSize.value); } catch {}
}

export function initTextSize(): void {
  let value = 'large';
  try { value = localStorage.getItem('stockeasy.textSize') ?? value; } catch {}
  setTextSize(value);
}
