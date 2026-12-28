/**
 * Ready-made catalogue for a wood and panel shop (MDF, plywood, melamine, high gloss and solid wood).
 * Imported from Products → Import, or from the setup wizard. Importing again only adds what is missing;
 * prices are left at zero for the shop to fill in (on the item, then "apply to all variants").
 *
 * Sizes: panel thickness (Epaisseur) in mm; solid wood thickness (Epaisseur bois), length and width in cm.
 * Beech is billed by volume and red wood by the linear metre, both computed from the sizes typed at the counter.
 */
export interface CatalogAxis { attribute: string; values: string[] }
export interface CatalogItem { name: string; unit?: string; attributes?: CatalogAxis[]; brands?: string[] }
export interface CatalogCategory { name: string; unit: string; qtyFormula?: string; items: CatalogItem[] }
export interface Catalog { brands: string[]; attributes: { name: string; unit?: string; dimension?: string; values?: string[] }[]; categories: CatalogCategory[] }

const single = (name: string, unit: string, attributes: CatalogAxis[], brands?: string[], qtyFormula?: string): CatalogCategory =>
  ({ name, unit, ...(qtyFormula ? { qtyFormula } : {}), items: [{ name, attributes, ...(brands ? { brands } : {}) }] });

export const woodCatalog: Catalog = {
  brands: ['SONOMA', 'BLANCO', 'BAROQUE', 'EVOGLOZ', 'DIFFERENT'],
  attributes: [
    { name: 'Epaisseur', unit: 'mm', dimension: 'thickness' },
    { name: 'Epaisseur bois', unit: 'cm', dimension: 'thickness' },
    { name: 'Faces' },
    { name: 'Type' },
    { name: 'Dimension' },
    { name: 'Longueur', unit: 'cm', dimension: 'length' },
    { name: 'Largeur', unit: 'cm', dimension: 'width' },
    { name: 'Choix' },
  ],
  categories: [
    single('MDF Brut', 'U', [{ attribute: 'Epaisseur', values: ['2.5', '5', '12', '14', '17'] }]),
    single('MDF Face', 'U', [
      { attribute: 'Epaisseur', values: ['7.5', '5', '12'] },
      { attribute: 'Faces', values: ['1F', '2F'] },
      { attribute: 'Type', values: ['Chene', 'Hetre'] },
    ]),
    single('MDF Petit Importation', 'U', [{ attribute: 'Dimension', values: ['122x244'] }], ['BLANCO', 'BAROQUE']),
    single('MDF Millaminé GM', 'U', [{ attribute: 'Dimension', values: ['122x244'] }], ['BLANCO', 'SONOMA']),
    single('CTP', 'U', [{ attribute: 'Epaisseur', values: ['3.6', '5', '8', '12', '15'] }]),
    single('Milaminé', 'U', [{ attribute: 'Epaisseur', values: ['16'] }], ['SONOMA', 'BLANCO', 'BAROQUE']),
    single('High Gloss', 'U', [{ attribute: 'Dimension', values: ['122x280'] }], ['EVOGLOZ', 'DIFFERENT']),
    // Length and width differ from plank to plank: they are asked at sale time.
    single('Bois Hetre', 'M3', [{ attribute: 'Epaisseur bois', values: ['27', '32', '40', '50', '60', '80'] }]),
    single('Bois Blanc', 'U', [{ attribute: 'Longueur', values: ['400'] }]),
    // One variant per thickness and grade; the length is typed at the counter.
    single('Bois Rouge', 'ML', [
      { attribute: 'Epaisseur bois', values: ['27', '32', '38', '51', '65', '76'] },
      { attribute: 'Choix', values: ['1er', '5eme', '6eme'] },
    ]),
  ],
};

/** Number of sellable products the catalogue creates (variants, or the item itself when it has none). */
export function catalogSize(catalog: Catalog): number {
  return catalog.categories.flatMap(category => category.items).reduce((total, item) =>
    total + (item.attributes ?? []).reduce((count, axis) => count * Math.max(1, axis.values.length), 1) * Math.max(1, item.brands?.length ?? 0), 0);
}

/** Checks the shape of a catalogue read from a file before sending it to the backend, which checks it again. */
export function parseCatalog(text: string): Catalog {
  const value = JSON.parse(text) as Partial<Catalog>;
  const list = (item: unknown) => Array.isArray(item) ? item : [];
  if (!value || typeof value !== 'object' || !Array.isArray(value.categories)) throw new Error('errors.invalidCatalog');
  return { brands: list(value.brands), attributes: list(value.attributes), categories: value.categories };
}
