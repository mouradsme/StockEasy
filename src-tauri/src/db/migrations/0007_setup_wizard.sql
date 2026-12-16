-- Setup wizard: shown once after the first account is created, reopened from Settings.
-- Shops already in use skip it.
INSERT OR IGNORE INTO settings(key,value) VALUES ('setup.wizardDone', CASE WHEN EXISTS(SELECT 1 FROM users) THEN '1' ELSE '0' END);
