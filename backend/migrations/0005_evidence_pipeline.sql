-- Civic1 Migration 0005: Evidence Pipeline (Malware Scan, Quarantine, EXIF & Storage Metadata)
-- Extends evidence table with malware scan status constraints, quarantine reason,
-- scan timestamp, and storage backend metadata.

ALTER TABLE evidence
    ADD COLUMN IF NOT EXISTS quarantined_reason TEXT,
    ADD COLUMN IF NOT EXISTS scanned_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS storage_backend VARCHAR(32) NOT NULL DEFAULT 's3';

ALTER TABLE evidence DROP CONSTRAINT IF EXISTS evidence_malware_scan_status_check;
ALTER TABLE evidence ADD CONSTRAINT evidence_malware_scan_status_check
    CHECK (malware_scan_status IN ('pending', 'clean', 'quarantined', 'scan_failed'));

CREATE INDEX IF NOT EXISTS idx_evidence_grievance_id ON evidence(grievance_id);
CREATE INDEX IF NOT EXISTS idx_evidence_malware_status ON evidence(malware_scan_status);
