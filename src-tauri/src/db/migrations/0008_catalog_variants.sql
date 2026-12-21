-- Sign-in is optional: with auth.required='0' the app opens straight into the owner's account (auth.ownerId).
INSERT OR IGNORE INTO settings(key,value) VALUES ('auth.required','1'),('auth.ownerId','');
-- Brands, attributes and variants. A variant is an ordinary product whose parent_id names the item it belongs to,
-- so stock, the till, documents and printing treat it like any other product.
CREATE TABLE brands (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE);
ALTER TABLE products ADD COLUMN brand_id INTEGER REFERENCES brands(id) ON DELETE SET NULL;
ALTER TABLE products ADD COLUMN parent_id INTEGER REFERENCES products(id);
CREATE INDEX products_parent ON products(parent_id);
CREATE INDEX products_brand ON products(brand_id);
CREATE TABLE attributes (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, unit TEXT NOT NULL DEFAULT '', position INTEGER NOT NULL DEFAULT 0);
CREATE TABLE attribute_values (id INTEGER PRIMARY KEY, attribute_id INTEGER NOT NULL REFERENCES attributes(id) ON DELETE CASCADE, value TEXT NOT NULL COLLATE NOCASE, position INTEGER NOT NULL DEFAULT 0, UNIQUE(attribute_id,value));
CREATE TABLE product_attributes (product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE, attribute_id INTEGER NOT NULL REFERENCES attributes(id) ON DELETE CASCADE, value TEXT NOT NULL, PRIMARY KEY(product_id,attribute_id));
CREATE INDEX product_attributes_attribute ON product_attributes(attribute_id);
-- A category can give its products a default unit and a quantity formula (for wood sold by length or volume).
ALTER TABLE categories ADD COLUMN unit TEXT NOT NULL DEFAULT '';
ALTER TABLE categories ADD COLUMN qty_formula TEXT NOT NULL DEFAULT '';
-- Extra text printed after the product name on a line, such as the pieces and sizes behind a computed quantity.
ALTER TABLE document_lines ADD COLUMN detail TEXT NOT NULL DEFAULT '';
-- '1' once the half-sheet customer slip has been added as the default ticket template (done by the app on next start).
INSERT OR IGNORE INTO settings(key,value) VALUES ('templates.ticketClient','0');
