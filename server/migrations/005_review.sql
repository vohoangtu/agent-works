-- One row per document a reviewer run judges; `passed` and `report` stay empty until the run
-- delivers a valid report.
CREATE TABLE reviews (
    ordinal INTEGER PRIMARY KEY,
    document_ordinal INTEGER NOT NULL REFERENCES documents(ordinal),
    run_id BLOB NOT NULL REFERENCES runs(id),
    sha256 TEXT NOT NULL,
    passed INTEGER,
    report TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (run_id, document_ordinal),
    CHECK ((passed IS NULL) = (report IS NULL))
);
CREATE INDEX reviews_by_document ON reviews(document_ordinal, ordinal);

-- The owner's decisions. Each one is about one document version, so it stops counting as soon
-- as a newer version exists.
CREATE TABLE decisions (
    ordinal INTEGER PRIMARY KEY,
    document_ordinal INTEGER NOT NULL REFERENCES documents(ordinal),
    verdict TEXT NOT NULL CHECK (verdict IN ('accepted', 'rejected', 'revise')),
    note TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX decisions_by_document ON decisions(document_ordinal, ordinal);
