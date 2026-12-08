import { describe, expect, it } from 'vitest';
import { presetTemplate, templatePresets } from './presets';
import { render } from './render';
import { sampleData } from './sample';
import { validateTemplate } from './schema';

describe('predefined templates', () => {
  it('have unique ids and pass the template schema', () => {
    expect(new Set(templatePresets.map(preset => preset.id)).size).toBe(templatePresets.length);
    for (const preset of templatePresets) expect(() => validateTemplate(preset.template)).not.toThrow();
  });
  it('render with sample data in every language', () => {
    for (const preset of templatePresets) for (const language of ['fr', 'en', 'ar']) {
      expect(render(preset.template, sampleData(preset.kind === 'zreport' ? 'ticket' : preset.kind, language), language)).toContain('<body>');
    }
  });
  it('hands out independent copies', () => {
    const copy = presetTemplate('ticketStandard')!;
    copy.blocks.length = 0;
    expect(templatePresets.find(preset => preset.id === 'ticketStandard')!.template.blocks.length).toBeGreaterThan(0);
    expect(presetTemplate('missing')).toBeUndefined();
  });
  it('cover every document kind', () => {
    expect(new Set(templatePresets.map(preset => preset.kind))).toEqual(new Set(['invoice', 'ticket', 'delivery', 'credit', 'receipt', 'zreport']));
  });
});
