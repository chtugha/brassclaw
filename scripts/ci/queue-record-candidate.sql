-- Private physical-storage experiment; no original bytes or native queue guard changed.
-- Preserve the seven original V101 JSON field predicates. Decode the exact
-- immutable revision once, instead of once for each separate field CHECK.
-- Length/preparation, checksum, FK, immutability and allocation checks stay
-- separate and unchanged. No historical bytes or history records are rewritten.
CREATE FUNCTION brassclaw_component_revision_fields(
    bytes text, expected_component uuid, expected_class smallint
) RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE document jsonb := bytes::jsonb;
BEGIN
    RETURN (
        jsonb_typeof(document) = 'object'
        AND (document->>'format' = 'component-revision/1') IS TRUE
        AND ((document->>'uuid')::uuid = expected_component) IS TRUE
        AND ((document->>'class_code')::smallint = expected_class) IS TRUE
        AND (jsonb_typeof(document->'document') = 'object') IS TRUE
        AND (jsonb_typeof(document->'dependencies') = 'array') IS TRUE
        AND (CASE WHEN expected_class BETWEEN 1 AND 3 THEN
            jsonb_typeof(document->'association') = 'string'
            ELSE document->'association' = 'null'::jsonb END) IS TRUE
    ) IS TRUE;
END $$;

DO $$ DECLARE c record; removed integer := 0;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
        WHERE conrelid='reborn_component_revisions'::regclass AND contype='c'
          AND pg_get_constraintdef(oid) LIKE '%revision_bytes%jsonb%'
    LOOP
        EXECUTE format('ALTER TABLE reborn_component_revisions DROP CONSTRAINT %I',c.conname);
        removed := removed + 1;
    END LOOP;
    IF removed <> 7 THEN RAISE EXCEPTION 'unexpected component revision field constraint inventory' USING ERRCODE='23514'; END IF;
END $$;
ALTER TABLE reborn_component_revisions ADD CONSTRAINT component_revision_fields
    CHECK (brassclaw_component_revision_fields(revision_bytes,component_id,class_code) IS TRUE);

DO $$ BEGIN
 ALTER TABLE reborn_component_revisions ALTER COLUMN revision_bytes SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_component_review_submissions ALTER COLUMN subject_bytes SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_python_code ALTER COLUMN content SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_python_code ALTER COLUMN formatted_content SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
