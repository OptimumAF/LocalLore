-- Copyright 2026 LocalLore contributors. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
-- Derived jobs only. Keep accepted history, projections and packet bytes unchanged.
ALTER TABLE schema_migrations RENAME TO schema_migrations_v5;
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY CHECK (version IN (1,2,3,4,5,6)),
    contract TEXT NOT NULL CHECK (
        (version=1 AND contract='locallore-storage-v1') OR
        (version=2 AND contract='locallore-storage-v2-derived-memory') OR
        (version=3 AND contract='locallore-storage-v3-branch-retention') OR
        (version=4 AND contract='locallore-storage-v4-memory-jobs') OR
        (version=5 AND contract='locallore-storage-v5-mixed-history') OR
        (version=6 AND contract='locallore-storage-v6-actor-packet-jobs'))
) STRICT;
INSERT INTO schema_migrations SELECT version,contract FROM schema_migrations_v5;
DROP TABLE schema_migrations_v5;
INSERT INTO schema_migrations VALUES(6,'locallore-storage-v6-actor-packet-jobs');

ALTER TABLE memory_job_packets RENAME TO memory_job_packets_v5;
ALTER TABLE memory_jobs RENAME TO memory_jobs_v5;

CREATE TABLE memory_jobs (
    job_id INTEGER PRIMARY KEY AUTOINCREMENT,
    story_id TEXT NOT NULL,
    branch_id TEXT NOT NULL,
    observer_kind TEXT NOT NULL DEFAULT 'actor' CHECK(observer_kind='actor'),
    observer_id TEXT NOT NULL,
    method TEXT NOT NULL,
    summary_version INTEGER NOT NULL,
    basis_revision INTEGER NOT NULL CHECK(basis_revision>=0),
    seed_sha256 TEXT NOT NULL CHECK(length(seed_sha256)=64),
    lineage_sha256 TEXT NOT NULL CHECK(length(lineage_sha256)=64),
    source_sha256 TEXT NOT NULL CHECK(length(source_sha256)=64),
    next_from INTEGER NOT NULL CHECK(next_from BETWEEN 0 AND basis_revision),
    generation INTEGER NOT NULL CHECK(generation>=1),
    status TEXT NOT NULL CHECK(status IN ('ready','cancelled','stale','complete','blocked')),
    last_error TEXT CHECK(last_error IN ('budget','packet_limit','integrity')),
    CHECK((method='deterministic-event-extractive-v2' AND summary_version=2) OR
          (method='deterministic-actor-observation-extractive-v3' AND summary_version=3)),
    CHECK(status<>'complete' OR next_from=basis_revision),
    CHECK(status<>'ready' OR next_from<basis_revision),
    CHECK((status='blocked')=(last_error IS NOT NULL)),
    UNIQUE(job_id,story_id,branch_id,observer_id),
    UNIQUE(story_id,branch_id,observer_id,method),
    FOREIGN KEY(story_id,branch_id) REFERENCES branches(story_id,branch_id),
    FOREIGN KEY(story_id,branch_id,observer_kind,observer_id)
        REFERENCES branch_entities(story_id,branch_id,kind,entity_id)
) STRICT;
CREATE TABLE memory_job_packets (
    job_id INTEGER NOT NULL,
    story_id TEXT NOT NULL,
    branch_id TEXT NOT NULL,
    observer_id TEXT NOT NULL,
    from_revision INTEGER NOT NULL CHECK(from_revision>=0),
    through_revision INTEGER NOT NULL CHECK(through_revision>from_revision),
    packet_json TEXT NOT NULL CHECK(json_valid(packet_json) AND length(CAST(packet_json AS BLOB))<=65536),
    PRIMARY KEY(job_id,from_revision),
    FOREIGN KEY(job_id,story_id,branch_id,observer_id)
        REFERENCES memory_jobs(job_id,story_id,branch_id,observer_id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

INSERT INTO memory_jobs (
    job_id, story_id, branch_id, observer_kind, observer_id, method, summary_version,
    basis_revision, seed_sha256, lineage_sha256, source_sha256, next_from,
    generation, status, last_error
)
SELECT job_id, story_id, branch_id, observer_kind, observer_id, method, summary_version,
       basis_revision, seed_sha256, lineage_sha256, source_sha256, next_from,
       generation, status, last_error
FROM memory_jobs_v5;
INSERT INTO memory_job_packets (
    job_id, story_id, branch_id, observer_id, from_revision, through_revision, packet_json
)
SELECT job_id, story_id, branch_id, observer_id, from_revision, through_revision, packet_json
FROM memory_job_packets_v5;

-- Explicit inserts only recover the surviving maximum ID. Restore the exact
-- high-water mark of the previous AUTOINCREMENT table, including pruned IDs.
DELETE FROM sqlite_sequence WHERE name='memory_jobs';
UPDATE sqlite_sequence SET name='memory_jobs' WHERE name='memory_jobs_v5';

DROP TABLE memory_job_packets_v5;
DROP TABLE memory_jobs_v5;
