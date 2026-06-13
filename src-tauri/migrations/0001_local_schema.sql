CREATE TABLE IF NOT EXISTS jobs (
  id INTEGER PRIMARY KEY,
  region TEXT NOT NULL,
  keyword TEXT NOT NULL,
  status TEXT NOT NULL,
  target_count INTEGER,
  scraped_count INTEGER DEFAULT 0,
  last_cursor TEXT,
  error_summary TEXT,
  quota_reservation_id TEXT,
  quota_reserved_count INTEGER DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS businesses (
  id INTEGER PRIMARY KEY,
  job_id INTEGER NOT NULL REFERENCES jobs(id),
  name TEXT NOT NULL,
  phone TEXT,
  phone_raw TEXT,
  address TEXT,
  lat REAL,
  lng REAL,
  website TEXT,
  social TEXT,
  source_url TEXT,
  scraped_at TEXT,
  UNIQUE(name, address)
);

CREATE INDEX IF NOT EXISTS idx_biz_job ON businesses(job_id);

CREATE TABLE IF NOT EXISTS quota_decisions (
  id INTEGER PRIMARY KEY,
  job_id INTEGER NOT NULL REFERENCES jobs(id),
  place_index INTEGER NOT NULL,
  reservation_id TEXT NOT NULL,
  decision TEXT NOT NULL,
  status TEXT NOT NULL,
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(job_id, place_index, decision)
);

CREATE INDEX IF NOT EXISTS idx_quota_decisions_job ON quota_decisions(job_id);
