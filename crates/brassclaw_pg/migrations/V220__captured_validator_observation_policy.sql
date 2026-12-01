-- Resource provenance for actual authored observation records, not Q1 or
-- approval authority. Historical rows and their original bytes stay unchanged.
ALTER TABLE reborn_component_review_evidence
    ADD COLUMN preparation_bytes TEXT,
    ADD COLUMN preparation_checksum TEXT;

DO $$ DECLARE c record; removed integer := 0;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
        WHERE conrelid='reborn_component_review_evidence'::regclass AND contype='c'
          AND pg_get_constraintdef(oid) LIKE '%octet_length(evidence_bytes)%'
    LOOP
        EXECUTE format('ALTER TABLE reborn_component_review_evidence DROP CONSTRAINT %I',c.conname);
        removed := removed+1;
    END LOOP;
    IF removed<>1 THEN RAISE EXCEPTION 'unexpected component evidence length constraints' USING ERRCODE='23514'; END IF;
END $$;

ALTER TABLE reborn_component_review_evidence
    ADD CONSTRAINT component_observation_original_capacity CHECK ((CASE
        WHEN preparation_bytes IS NULL AND preparation_checksum IS NULL THEN
            octet_length(evidence_bytes) BETWEEN 1 AND 8388608
        WHEN preparation_bytes IS NOT NULL AND preparation_checksum IS NOT NULL THEN
            brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum) IS NOT NULL
            AND evidence_bytes::jsonb->>'kind'='q1'
            AND evidence_bytes::jsonb->>'validation_mode'='authored'
            AND evidence_bytes::jsonb->'report'->'q1_qualification'='false'::jsonb
            AND evidence_bytes::jsonb->'report'->'semantic_approval'='false'::jsonb
            AND (brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum)->>'max_value_depth')::numeric BETWEEN 1 AND 64
            AND octet_length(evidence_bytes)::numeric BETWEEN 1 AND
                (brassclaw_checked_preparation_policy_v1(preparation_bytes,preparation_checksum)->>'max_value_bytes')::numeric
        ELSE false END) IS TRUE);
