-- Bound storage CPU for complete immutable private Work definitions after
-- their native verification. LZ4 changes only future physical compression;
-- existing original bytes/checksums and previously compressed rows keep their
-- exact meaning. No predicate, deadline, input limit or authority is changed.
-- Preserve startup compatibility with embedded builds compiled without LZ4.
DO $$ BEGIN
 ALTER TABLE brassclaw_monty_private_preparations ALTER COLUMN definition_bytes SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'private preparation storage retains the PostgreSQL compression default: LZ4 unavailable';
END $$;
