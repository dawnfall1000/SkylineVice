CREATE TABLE sources (name TEXT PRIMARY KEY, path TEXT NOT NULL, sha256 TEXT NOT NULL, size INTEGER NOT NULL);
CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE site_procedures (site_rva INTEGER PRIMARY KEY, start_rva INTEGER, end_rva INTEGER);
CREATE INDEX procedure_start ON site_procedures(start_rva);
CREATE TABLE interfaces (name TEXT PRIMARY KEY, parent TEXT, header TEXT NOT NULL, line INTEGER NOT NULL);
CREATE TABLE methods (interface TEXT, slot INTEGER, byte_offset INTEGER, declared_in TEXT, method TEXT COLLATE NOCASE, header TEXT, line INTEGER, PRIMARY KEY(interface,slot));
CREATE INDEX method_name ON methods(method);
CREATE INDEX method_displacement ON methods(byte_offset);
CREATE TABLE imports (module TEXT, symbol TEXT COLLATE NOCASE, iat_rva INTEGER PRIMARY KEY);
CREATE TABLE sdk_exports (module TEXT, symbol TEXT COLLATE NOCASE, sdk_rva INTEGER, PRIMARY KEY(module,symbol));
CREATE TABLE sdk_function_hashes (module TEXT, symbol TEXT, sdk_rva INTEGER, size INTEGER, sha256 TEXT COLLATE NOCASE, PRIMARY KEY(module,symbol));
CREATE INDEX sdk_hash ON sdk_function_hashes(sha256);
CREATE TABLE byte_identical_functions (title_rva INTEGER PRIMARY KEY, size INTEGER, sha256 TEXT COLLATE NOCASE);
CREATE TABLE observations (
  id INTEGER PRIMARY KEY, lane TEXT, map_row INTEGER, subsystem TEXT, operation TEXT,
  producer_rva INTEGER, producer_name TEXT, reported_interface TEXT, reported_method TEXT,
  site_text TEXT, site_rva INTEGER, site_va INTEGER, confidence TEXT, evidence TEXT, gap TEXT,
  encoded_displacement INTEGER, instruction_bytes TEXT, byte_guard TEXT, consumer TEXT,
  inputs TEXT, owner TEXT, direction TEXT, retirement TEXT, UNIQUE(lane,map_row));
CREATE INDEX observation_site ON observations(site_rva);
CREATE TABLE bindings(observation_id INTEGER, interface TEXT, method TEXT COLLATE NOCASE, byte_offset INTEGER, PRIMARY KEY(observation_id,interface,method,byte_offset));
CREATE INDEX binding_method ON bindings(method);
CREATE VIEW identified_calls AS SELECT b.interface, b.method, b.byte_offset, m.declared_in,
    m.header, m.line, o.* FROM bindings b JOIN observations o ON o.id=b.observation_id
    JOIN methods m USING (interface,method,byte_offset);
PRAGMA user_version=1;
