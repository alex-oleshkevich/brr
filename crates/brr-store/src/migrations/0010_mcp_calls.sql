CREATE TABLE mcp_call (id TEXT PRIMARY KEY, ts INTEGER NOT NULL, client_id TEXT NOT NULL,
  client_label TEXT NOT NULL, tool TEXT NOT NULL, args TEXT NOT NULL, ok INTEGER NOT NULL,
  error_code TEXT, error_message TEXT, result TEXT, duration_ms INTEGER NOT NULL);
CREATE INDEX mcp_call_ts ON mcp_call (ts);
CREATE INDEX mcp_call_tool_ts ON mcp_call (tool, ts);
