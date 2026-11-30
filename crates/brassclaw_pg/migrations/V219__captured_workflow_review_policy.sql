-- New structural inspection metadata retains its actual original policy.
-- Old records and their immutable bytes/IDs keep their historical bounds.
ALTER TABLE reborn_workflow_review_evidence
    ADD COLUMN preparation_bytes TEXT,
    ADD COLUMN preparation_checksum TEXT;

DO $$ DECLARE c record; removed integer := 0;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
        WHERE conrelid='reborn_workflow_review_evidence'::regclass AND contype='c'
          AND (pg_get_constraintdef(oid) LIKE '%octet_length(selection_bytes)%'
            OR pg_get_constraintdef(oid) LIKE '%octet_length(evidence_bytes)%')
    LOOP
        EXECUTE format('ALTER TABLE reborn_workflow_review_evidence DROP CONSTRAINT %I',c.conname);
        removed := removed + 1;
    END LOOP;
    IF removed <> 2 THEN
        RAISE EXCEPTION 'unexpected workflow review length constraints' USING ERRCODE='23514';
    END IF;
END $$;

ALTER TABLE reborn_workflow_review_evidence
    ADD CONSTRAINT workflow_review_original_capacity CHECK ((
        CASE WHEN preparation_bytes IS NULL AND preparation_checksum IS NULL THEN
            octet_length(selection_bytes) BETWEEN 1 AND 8388608
            AND octet_length(evidence_bytes) BETWEEN 1 AND 8388608
        WHEN preparation_bytes IS NOT NULL AND preparation_checksum IS NOT NULL THEN
            brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum) IS NOT NULL
            AND evidence_kind='q1'
            AND jsonb_typeof(evidence_bytes::jsonb->'report'->'record_profile')='string'
            AND jsonb_typeof(evidence_bytes::jsonb->'report'->'preparation_checksum')='string'
            AND evidence_bytes::jsonb->'report'->>'record_profile'='captured-structure/1'
            AND evidence_bytes::jsonb->'report'->>'preparation_checksum'=preparation_checksum
            AND (brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum)->>'max_value_depth')::numeric BETWEEN 1 AND 64
            AND octet_length(selection_bytes)::numeric BETWEEN 1 AND
                (brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum)->>'max_value_bytes')::numeric
            AND octet_length(evidence_bytes)::numeric BETWEEN 1 AND
                (brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum)->>'max_value_bytes')::numeric
        ELSE false END
    ) IS TRUE);
