-- Preserve every V104/V148/V193/V212 field/allocation/preparation predicate.
-- Large immutable subjects must not be reparsed for each separate CHECK.
-- No original row, reference, checksum, approval, trigger or history is rewritten.
CREATE FUNCTION brassclaw_review_subject_fields(
    bytes text, expected_id uuid, expected_actor text, expected_component uuid,
    expected_version bigint, expected_base bigint
) RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE
    subject jsonb := bytes::jsonb;
    policy jsonb;
    allocation boolean;
    preparation boolean;
BEGIN
    IF subject->>'format'='component-review-submission/4' THEN
        policy := brassclaw_checked_preparation_policy_v1(
            subject->>'preparation_bytes',subject->>'preparation_checksum');
        preparation := jsonb_typeof(subject->'preparation_bytes')='string'
            AND jsonb_typeof(subject->'preparation_checksum')='string'
            AND policy IS NOT NULL
            AND octet_length(bytes)::numeric BETWEEN 1 AND (policy->>'max_value_bytes')::numeric
            AND jsonb_array_length(subject->'dependencies')::numeric + 1
                + CASE WHEN subject ? 'function_partner' THEN 1 ELSE 0 END
                <= (policy->>'max_catalogue_components_per_recipe')::numeric;
    ELSE
        preparation := octet_length(bytes) BETWEEN 1 AND 16777216
            AND NOT (subject ?| ARRAY['preparation_bytes','preparation_checksum']);
    END IF;
    allocation := CASE subject->>'format'
        WHEN 'component-review-submission/1' THEN
            NOT (subject ? 'expected_previous_version')
            AND NOT (subject ? 'function_partner')
            AND expected_version::numeric=COALESCE(expected_base::numeric,0)+1
        WHEN 'component-review-submission/2' THEN NOT (subject ? 'function_partner')
        WHEN 'component-review-submission/3' THEN jsonb_typeof(subject->'function_partner')='object'
        WHEN 'component-review-submission/4' THEN
            NOT (subject ? 'function_partner') OR jsonb_typeof(subject->'function_partner')='object'
        ELSE false END;
    IF subject->>'format' IN ('component-review-submission/2','component-review-submission/3','component-review-submission/4') THEN
        allocation := allocation AND CASE
            WHEN jsonb_typeof(subject->'expected_previous_version')='number'
                AND subject->>'expected_previous_version' ~ '^(0|[1-9][0-9]*)$'
            THEN (subject->>'expected_previous_version')::numeric<9223372036854775807
                AND expected_version::numeric=(subject->>'expected_previous_version')::numeric+1
                AND COALESCE(expected_base::numeric,0)<=(subject->>'expected_previous_version')::numeric
            ELSE false END;
    END IF;
    RETURN (
        (subject->>'submission_id')::uuid=expected_id
        AND subject->>'actor'=expected_actor
        AND (subject->'candidate'->>'uuid')::uuid=expected_component
        AND (subject->'candidate'->>'version')::bigint=expected_version
        AND jsonb_typeof(subject->'candidate_bytes')='string'
        AND jsonb_typeof(subject->'dependencies')='array'
        AND CASE WHEN expected_base IS NULL THEN subject->'base'='null'::jsonb
            ELSE (subject->'base'->>'uuid')::uuid=expected_component
                AND (subject->'base'->>'version')::bigint=expected_base END
        AND allocation AND preparation
    ) IS TRUE;
END $$;

DO $$ DECLARE c record; removed integer := 0;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
        WHERE conrelid='reborn_component_review_submissions'::regclass AND contype='c'
          AND pg_get_constraintdef(oid) LIKE '%subject_bytes%jsonb%'
    LOOP
        EXECUTE format('ALTER TABLE reborn_component_review_submissions DROP CONSTRAINT %I',c.conname);
        removed := removed + 1;
    END LOOP;
    IF removed <> 9 THEN RAISE EXCEPTION 'unexpected review subject field constraint inventory' USING ERRCODE='23514'; END IF;
END $$;
ALTER TABLE reborn_component_review_submissions ADD CONSTRAINT review_subject_fields
    CHECK (brassclaw_review_subject_fields(subject_bytes,submission_id,actor,component_id,candidate_version,base_version) IS TRUE);
