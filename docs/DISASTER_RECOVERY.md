# Disaster Recovery & Verified Backup/Restore Drill

- **Automated Verification:** `tests/recovery/test_backup_and_restore.py` executes an automated SQLite backup -> primary DB deletion -> SHA-256 integrity verification -> full restore -> row read-back drill (plus tampered-checksum rejection).
- **Production PostgreSQL/PostGIS Plan:** Automated encrypted WAL archiving + daily encrypted pg_dump snapshots + quarterly staging restoration drills (pending live staging cluster).
