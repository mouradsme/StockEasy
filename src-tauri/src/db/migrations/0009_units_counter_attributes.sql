-- Products are sold by the piece (U), the linear metre (ML), the square metre (M2) or the cubic metre (M3).
-- An attribute can be typed at the counter instead of generating variants, and can give a product's length, width or thickness.
ALTER TABLE attributes ADD COLUMN at_sale INTEGER NOT NULL DEFAULT 0;
ALTER TABLE attributes ADD COLUMN dimension TEXT NOT NULL DEFAULT '';
UPDATE attributes SET dimension='length' WHERE id=(SELECT MIN(id) FROM attributes WHERE name='Longueur');
UPDATE attributes SET dimension='width' WHERE id=(SELECT MIN(id) FROM attributes WHERE name='Largeur');
UPDATE attributes SET dimension='thickness' WHERE id=(SELECT MIN(id) FROM attributes WHERE name IN ('Epaisseur','Épaisseur','épaisseur'));
-- A category's quantity formula says what its products are measured in; otherwise the old unit text does.
UPDATE products SET unit=CASE
  WHEN EXISTS(SELECT 1 FROM categories c WHERE c.id=products.category_id AND c.qty_formula LIKE '%largeur%' AND c.qty_formula LIKE '%paisseur%') THEN 'M3'
  WHEN EXISTS(SELECT 1 FROM categories c WHERE c.id=products.category_id AND c.qty_formula LIKE '%largeur%') THEN 'M2'
  WHEN EXISTS(SELECT 1 FROM categories c WHERE c.id=products.category_id AND c.qty_formula LIKE '%longueur%') THEN 'ML'
  WHEN lower(trim(unit)) IN ('m3','m³') THEN 'M3'
  WHEN lower(trim(unit)) IN ('m2','m²') THEN 'M2'
  WHEN lower(trim(unit)) IN ('ml','m','mètre','metre','meter') OR lower(unit) LIKE 'm%lin%' THEN 'ML'
  ELSE 'U' END;
UPDATE categories SET unit=CASE
  WHEN unit='' THEN ''
  WHEN qty_formula LIKE '%largeur%' AND qty_formula LIKE '%paisseur%' THEN 'M3'
  WHEN qty_formula LIKE '%largeur%' THEN 'M2'
  WHEN qty_formula LIKE '%longueur%' THEN 'ML'
  WHEN lower(trim(unit)) IN ('m3','m³') THEN 'M3'
  WHEN lower(trim(unit)) IN ('m2','m²') THEN 'M2'
  WHEN lower(trim(unit)) IN ('ml','m','mètre','metre','meter') OR lower(unit) LIKE 'm%lin%' THEN 'ML'
  ELSE 'U' END;
