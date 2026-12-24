CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);

-- Clients, items, expenses, recurring plans and received invoices: one JSON body each.
CREATE TABLE records (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  data TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX records_kind ON records(kind, deleted_at);

CREATE TABLE documents (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  -- draft, issued; quotes: draft, sent, accepted, declined
  state TEXT NOT NULL,
  number TEXT NOT NULL DEFAULT '',
  client_id TEXT NOT NULL DEFAULT '',
  client TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL DEFAULT '',
  issue_date TEXT NOT NULL DEFAULT '',
  due_date TEXT NOT NULL DEFAULT '',
  currency TEXT NOT NULL,
  net TEXT NOT NULL,
  gross TEXT NOT NULL,
  home_gross TEXT NOT NULL,
  format TEXT NOT NULL,
  body TEXT NOT NULL,
  source_id TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted_at TEXT,
  issued_at TEXT NOT NULL DEFAULT '',
  sample INTEGER NOT NULL DEFAULT 0,
  body_sha TEXT NOT NULL DEFAULT '',
  pdf_sha TEXT NOT NULL DEFAULT '',
  xml_sha TEXT NOT NULL DEFAULT ''
);
CREATE UNIQUE INDEX documents_number ON documents(number) WHERE number <> '';
CREATE INDEX documents_source ON documents(source_id);

CREATE TRIGGER issued_no_update BEFORE UPDATE ON documents WHEN OLD.state = 'issued'
BEGIN SELECT RAISE(ABORT, 'locked: This document has been issued and can no longer be changed. Use a credit note to correct it.'); END;
CREATE TRIGGER issued_no_delete BEFORE DELETE ON documents WHEN OLD.state = 'issued'
BEGIN SELECT RAISE(ABORT, 'locked: This document has been issued and cannot be deleted. Use a credit note to cancel it.'); END;

CREATE TABLE series (name TEXT PRIMARY KEY, first INTEGER NOT NULL, last INTEGER NOT NULL);

CREATE TABLE payments (
  id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES documents(id),
  date TEXT NOT NULL,
  amount TEXT NOT NULL,
  method TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT ''
);
CREATE INDEX payments_document ON payments(document_id);

-- Messages handed to the mail program.
CREATE TABLE letters (
  id INTEGER PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES documents(id),
  level INTEGER NOT NULL,
  at TEXT NOT NULL
);

CREATE TABLE log (
  seq INTEGER PRIMARY KEY,
  at TEXT NOT NULL,
  event TEXT NOT NULL,
  subject TEXT NOT NULL,
  facts TEXT NOT NULL,
  prev TEXT NOT NULL,
  hash TEXT NOT NULL
);
CREATE TRIGGER log_no_update BEFORE UPDATE ON log
BEGIN SELECT RAISE(ABORT, 'locked: The logbook can only be added to.'); END;
CREATE TRIGGER log_no_delete BEFORE DELETE ON log
BEGIN SELECT RAISE(ABORT, 'locked: The logbook can only be added to.'); END;

CREATE TABLE files (sha TEXT PRIMARY KEY, name TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL);
