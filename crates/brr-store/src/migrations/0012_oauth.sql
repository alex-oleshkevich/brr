CREATE TABLE oauth_client (id TEXT PRIMARY KEY, name TEXT NOT NULL, redirect_uris TEXT NOT NULL,
  created_at INTEGER NOT NULL);
CREATE TABLE oauth_grant (id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL REFERENCES oauth_client(id) ON DELETE CASCADE, resource TEXT NOT NULL,
  redirect_host TEXT NOT NULL, created_at INTEGER NOT NULL, last_used_at INTEGER);
CREATE TABLE oauth_code (hash TEXT PRIMARY KEY, client_id TEXT NOT NULL, redirect_uri TEXT NOT NULL,
  challenge TEXT NOT NULL, resource TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE oauth_token (hash TEXT PRIMARY KEY,
  grant_id TEXT NOT NULL REFERENCES oauth_grant(id) ON DELETE CASCADE, kind TEXT NOT NULL,
  expires_at INTEGER NOT NULL, used_at INTEGER);
CREATE INDEX oauth_grant_client ON oauth_grant (client_id);
CREATE INDEX oauth_token_grant ON oauth_token (grant_id);
CREATE TABLE oauth_key (id INTEGER PRIMARY KEY CHECK (id = 1), fingerprint TEXT NOT NULL);
