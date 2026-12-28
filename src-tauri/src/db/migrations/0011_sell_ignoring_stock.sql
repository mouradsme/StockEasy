-- Sales go through whatever the stock says, until the shop asks to follow it (the Stock screens then come back).
UPDATE settings SET value='1' WHERE key='stock.allowNegative';
