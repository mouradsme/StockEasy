-- Automatic till: one shared drawer opened and closed by the app, day by day (on by default).
-- Printing: optional direct printing without preview, and the printer used for tickets and for A4/A5 documents.
INSERT OR IGNORE INTO settings(key,value) VALUES
 ('registers.auto','1'),('printing.direct','0'),('printing.ticketPrinter',''),('printing.documentPrinter',''),
 -- VAT rate given to new products (basis points: 1900 = 19 %); the field only shows when editing a product.
 ('products.defaultTax','0');
