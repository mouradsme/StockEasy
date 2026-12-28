-- A sale line counts whole pieces; an article sold by length, area or volume also keeps the measure of one piece,
-- in billionths of its unit (0 for any other line). The line is priced on pieces x measure.
ALTER TABLE document_lines ADD COLUMN measure INTEGER NOT NULL DEFAULT 0;
-- How many decimals the measure of one piece is rounded up to.
INSERT OR IGNORE INTO settings(key,value) VALUES ('pos.measureDecimals','6');
