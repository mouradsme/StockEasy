/**
 * Ready-made catalogue for a wood and panel shop (MDF, plywood, melamine, high gloss and solid wood).
 * Imported from Products → Import, or from the setup wizard. Importing again only adds what is missing;
 * prices are left at zero for the shop to fill in (on the item, then "apply to all variants").
 *
 * Sizes: thickness (Epaisseur) in mm, length and width in cm. Solid wood is billed by formula:
 * beech by volume, red wood by the linear metre. Both formulas can be edited on the category.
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
    // Length and width differ from plank to plank: they are asked at sale time. Volume in m³ from cm × cm × mm.
    single('Bois Hetre', 'M3', [{ attribute: 'Epaisseur', values: ['27', '32', '40', '50', '60', '80'] }], undefined,
      'Pieces * Longueur * Largeur * Epaisseur / 10000000'),
    single('Bois Blanc', 'U', [{ attribute: 'Longueur', values: ['400'] }]),
    // Billed by the linear metre: 462 pieces of 450 cm = 2079 m.
    single('Bois Rouge', 'ML', [
      { attribute: 'Epaisseur', values: ['27', '32', '38', '51', '65', '76'] },
      { attribute: 'Longueur', values: ['100', '130', '150', '180', '345', '420', '450', '480', '510', '540', '570', '600'] },
      { attribute: 'Choix', values: ['1er', '5eme', '6eme'] },
    ], undefined, 'Pieces * Longueur / 100'),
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
