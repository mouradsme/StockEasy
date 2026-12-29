import { describe, expect, it } from 'vitest';
import { cursorCss, cursorValue } from './cursor';

describe('mouse pointer', () => {
  it('scales the picture and its clicking point with the size', () => {
    expect(cursorValue('arrow', 'xlarge', 'orange')).toMatch(/width%3D%2264%22.*\) 6 4, default$/);
  });
  it('leaves the system pointer alone when asked to', () => {
    expect(cursorCss('system', 'orange')).toBe('');
  });
  it('never puts an unknown value into the style sheet', () => {
    const css = cursorCss('huge', '"}body{display:none');
    expect(css).not.toContain('display');
    expect(css).toContain('width%3D%2248%22');
  });
});
