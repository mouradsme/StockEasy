ALTER TABLE registers ADD COLUMN is_default INTEGER NOT NULL DEFAULT 0 CHECK(is_default IN (0,1));
CREATE UNIQUE INDEX one_default_register ON registers(is_default) WHERE is_default=1;
UPDATE registers SET is_default=1 WHERE id=(SELECT MIN(id) FROM registers);
INSERT OR IGNORE INTO settings(key,value) VALUES ('stock.lowThreshold','0'),('customers.reminderDays','30'),('pos.autoPrint','0');
CREATE TABLE customer_debts (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id), direction TEXT NOT NULL CHECK(direction IN ('weOwe','theyOwe')), amount INTEGER NOT NULL CHECK(amount BETWEEN 1 AND 9007199254740991), reason TEXT NOT NULL DEFAULT '', date TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES users(id), created_at TEXT NOT NULL);
CREATE INDEX customer_debts_customer ON customer_debts(customer_id);
CREATE TABLE customer_debt_settlements (id INTEGER PRIMARY KEY, debt_id INTEGER NOT NULL REFERENCES customer_debts(id) ON DELETE CASCADE, amount INTEGER NOT NULL CHECK(amount BETWEEN 1 AND 9007199254740991), method TEXT NOT NULL CHECK(method IN ('cash','card','transfer','cheque','other')), note TEXT NOT NULL DEFAULT '', user_id INTEGER NOT NULL REFERENCES users(id), created_at TEXT NOT NULL);
CREATE INDEX customer_debt_settlements_debt ON customer_debt_settlements(debt_id);
CREATE INDEX IF NOT EXISTS documents_customer_id ON documents(customer_id);
