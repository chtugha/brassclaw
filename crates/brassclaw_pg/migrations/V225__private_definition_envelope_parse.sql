-- The original V207/V213 envelope conjunction, with one large JSON parse.
-- Keep the independent whole-byte SHA constraint and all domain/immutability
-- triggers. This checks carriage only; it creates no execution/approval grant.
CREATE FUNCTION private_work_definition_envelope_valid(bytes TEXT, original_id UUID)
RETURNS BOOLEAN LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE envelope JSONB := bytes::jsonb; policy JSONB;
BEGIN
    IF envelope->>'format'='private-work-definition/2' THEN
        policy := brassclaw_checked_preparation_policy_v1(
            envelope->>'preparation_bytes', envelope->>'preparation_checksum');
    END IF;
    RETURN (jsonb_typeof(envelope)='object'
        AND envelope->>'format' IN ('private-work-definition/1','private-work-definition/2')
        AND (envelope->>'work_id')::uuid=original_id
        AND CASE WHEN envelope->>'format'='private-work-definition/2' THEN
            policy IS NOT NULL
            AND octet_length(bytes)::numeric <= (policy->>'max_value_bytes')::numeric
        ELSE true END) IS TRUE;
END $$;

DO $$ DECLARE c RECORD; removed INTEGER := 0;
    object_checks INTEGER := 0; identity_checks INTEGER := 0;
    format_checks INTEGER := 0; size_checks INTEGER := 0;
BEGIN
    FOR c IN SELECT conname, pg_get_constraintdef(oid) AS expression FROM pg_constraint
        WHERE conrelid='brassclaw_monty_private_preparations'::regclass AND contype='c'
          AND pg_get_constraintdef(oid) LIKE '%definition_bytes%'
          AND pg_get_constraintdef(oid) NOT LIKE '%sha256%'
    LOOP
        IF c.conname='private_definition_format' THEN format_checks := format_checks+1;
        ELSIF c.conname='private_v2_original_size' THEN size_checks := size_checks+1;
        ELSIF c.expression LIKE '%jsonb_typeof%' THEN object_checks := object_checks+1;
        ELSIF c.expression LIKE '%::uuid%' AND c.expression LIKE '%work_id%' THEN
            identity_checks := identity_checks+1;
        ELSE RAISE EXCEPTION 'unexpected private definition envelope constraint' USING ERRCODE='23514';
        END IF;
        EXECUTE format('ALTER TABLE brassclaw_monty_private_preparations DROP CONSTRAINT %I',c.conname);
        removed := removed+1;
    END LOOP;
    IF removed<>4 OR object_checks<>1 OR identity_checks<>1 OR format_checks<>1 OR size_checks<>1 THEN
        RAISE EXCEPTION 'unexpected private definition envelope constraint set' USING ERRCODE='23514';
    END IF;
END $$;
ALTER TABLE brassclaw_monty_private_preparations ADD CONSTRAINT private_definition_envelope
    CHECK (private_work_definition_envelope_valid(definition_bytes,work_id) IS TRUE);
