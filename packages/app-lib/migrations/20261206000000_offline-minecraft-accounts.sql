ALTER TABLE minecraft_users ADD COLUMN offline INTEGER NOT NULL DEFAULT FALSE CHECK (offline IN (FALSE, TRUE));

CREATE UNIQUE INDEX minecraft_offline_username
ON minecraft_users (username COLLATE NOCASE)
WHERE offline = TRUE;
