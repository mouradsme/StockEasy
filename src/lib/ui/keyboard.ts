/** Working without a mouse: Enter walks through the fields of a form, arrows move between tiles and list items. */

const FIELDS = 'input:not([type=checkbox]):not([type=radio]):not([type=hidden]):not([data-skip]), select:not([data-skip]), textarea';
const usable = (element: HTMLElement) => !element.matches(':disabled') && element.getClientRects().length > 0;
const all = (root: ParentNode, selector: string) => [...root.querySelectorAll<HTMLElement>(selector)].filter(usable);

export function focusField(element: HTMLElement | undefined | null) {
  if (!element) return;
  element.focus();
  // Selected, so that typing replaces what is already there.
  if (element instanceof HTMLInputElement) element.select();
}

export const firstField = (root: ParentNode) => all(root, FIELDS)[0];

/**
 * Enter goes to the next field and, after the last one, to the main button, where Enter presses it. In a search box
 * marked `data-search`, Enter or the down arrow goes to the first result.
 */
export function formKeys(node: HTMLElement) {
  function keydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    if (target.matches('[data-search]') && (event.key === 'Enter' || event.key === 'ArrowDown')) {
      const first = all(node, '[data-arrows] button')[0];
      if (first) { event.preventDefault(); first.focus(); }
      return;
    }
    if (event.key !== 'Enter' || !target.matches('input:not([type=checkbox]), select')) return;
    event.preventDefault();
    const fields = all(node, FIELDS);
    const next = fields.slice(fields.indexOf(target) + 1)[0];
    if (next) focusField(next);
    else all(node, 'button[type=submit], button.primary')[0]?.focus();
  }
  node.addEventListener('keydown', keydown);
  return { destroy: () => node.removeEventListener('keydown', keydown) };
}

/**
 * Arrow keys move between the buttons inside the node, following what is on screen. `onleave` is called for Escape,
 * for typing, and when the up arrow leaves the first row.
 */
export function arrowKeys(node: HTMLElement, onleave?: () => void) {
  let leave = onleave;
  function keydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const items = all(node, 'button');
    const current = document.activeElement as HTMLElement;
    const index = items.indexOf(current);
    if (index < 0) return;
    // Typing moves to the search box, which receives the character.
    if (leave && event.key.length === 1 && event.key !== ' ') { leave(); return; }
    if (leave && event.key === 'Escape' && !node.closest('dialog')) { event.preventDefault(); leave(); return; }
    const step = getComputedStyle(node).direction === 'rtl' ? -1 : 1;
    let next: HTMLElement | undefined;
    if (event.key === 'ArrowRight') next = items[index + step];
    else if (event.key === 'ArrowLeft') next = items[index - step];
    else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const down = event.key === 'ArrowDown';
      const from = current.getBoundingClientRect();
      const distance = (item: HTMLElement) => {
        const box = item.getBoundingClientRect();
        return Math.abs(box.top - from.top) * 1000 + Math.abs(box.left + box.width / 2 - from.left - from.width / 2);
      };
      next = items.filter(item => down ? item.getBoundingClientRect().top > from.bottom - 1 : item.getBoundingClientRect().bottom < from.top + 1)
        .sort((a, b) => distance(a) - distance(b))[0];
      if (!next && !down && leave) { event.preventDefault(); leave(); return; }
    } else return;
    event.preventDefault();
    next?.focus();
  }
  node.addEventListener('keydown', keydown);
  return { update: (value?: () => void) => { leave = value; }, destroy: () => node.removeEventListener('keydown', keydown) };
}
