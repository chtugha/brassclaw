-- Bounded Auth-owner progress on the existing removal original. These bytes
-- are metadata, not a credential projection or proof of effect settlement.
ALTER TABLE brassclaw_extension_removals ADD COLUMN auth_checkpoint JSONB;

CREATE FUNCTION valid_extension_removal_auth_checkpoint(document JSONB)
RETURNS BOOLEAN LANGUAGE plpgsql IMMUTABLE STRICT AS $$
DECLARE item JSONB; cursor_value JSONB;
BEGIN
    IF jsonb_typeof(document)<>'object' OR octet_length(document::text)>32768 THEN
        RETURN false;
    END IF;
    IF (SELECT count(*) FROM jsonb_object_keys(document))<>3
        OR document->>'format'<>'extension-removal-auth-checkpoint/1'
        OR NOT (document ? 'format' AND document ? 'cursor' AND document ? 'quarantine')
        OR jsonb_typeof(document->'format')<>'string'
        OR jsonb_typeof(document->'cursor') NOT IN ('null','string')
        OR jsonb_typeof(document->'quarantine')<>'array' THEN
        RETURN false;
    END IF;
    IF jsonb_typeof(document->'cursor')='string' THEN
        IF octet_length(document->>'cursor')>4096 THEN RETURN false; END IF;
        BEGIN
            cursor_value := (document->>'cursor')::jsonb;
        EXCEPTION WHEN invalid_text_representation THEN
            RETURN false;
        END;
        IF jsonb_typeof(cursor_value)<>'object' OR cursor_value='{}'::jsonb THEN
            RETURN false;
        END IF;
    END IF;
    IF jsonb_array_length(document->'quarantine')>100 THEN RETURN false; END IF;
    FOR item IN SELECT value FROM jsonb_array_elements(document->'quarantine') LOOP
        IF jsonb_typeof(item)<>'object' THEN RETURN false; END IF;
        IF (SELECT count(*) FROM jsonb_object_keys(item))<>2
            OR NOT (item ? 'opaque_reference' AND item ? 'problem')
            OR jsonb_typeof(item->'opaque_reference')<>'string'
            OR jsonb_typeof(item->'problem')<>'string'
            OR item->>'opaque_reference' !~ '^[0-9a-f]{64}$'
            OR item->>'problem' NOT IN
                ('unclassified_owner','unresolved_effect','identity_conflict','backend_unavailable') THEN
            RETURN false;
        END IF;
    END LOOP;
    RETURN (SELECT count(DISTINCT value->>'opaque_reference')
        FROM jsonb_array_elements(document->'quarantine'))
        = jsonb_array_length(document->'quarantine');
END $$;

ALTER TABLE brassclaw_extension_removals ADD CONSTRAINT extension_removal_auth_checkpoint_shape
    CHECK (auth_checkpoint IS NULL OR valid_extension_removal_auth_checkpoint(auth_checkpoint) IS TRUE);

CREATE FUNCTION check_extension_removal_auth_checkpoint() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.auth_checkpoint IS NOT NULL
        AND valid_extension_removal_auth_checkpoint(NEW.auth_checkpoint) IS NOT TRUE THEN
        RAISE EXCEPTION 'installation removal Auth checkpoint is invalid' USING ERRCODE='23514';
    END IF;
    IF TG_OP='INSERT' THEN
        IF NEW.auth_checkpoint IS NOT NULL THEN
            RAISE EXCEPTION 'installation removal must start without Auth progress' USING ERRCODE='23514';
        END IF;
    ELSE
        IF OLD.auth_checkpoint IS NOT NULL AND NEW.auth_checkpoint IS NULL THEN
            RAISE EXCEPTION 'installation removal must retain Auth checkpoint custody' USING ERRCODE='23514';
        END IF;
        IF NEW.auth_checkpoint IS DISTINCT FROM OLD.auth_checkpoint
            AND (NOT OLD.accounts_complete OR OLD.auth_originals_complete
                OR NEW.auth_originals_complete OR OLD.phase='removed') THEN
            RAISE EXCEPTION 'installation removal Auth checkpoint cannot change in this phase' USING ERRCODE='23514';
        END IF;
    END IF;
    -- Absence of blockers is not completion. The existing owning-service
    -- AuthOriginalsSettled result must still set its separate confirmation.
    IF NEW.auth_originals_complete AND NEW.auth_checkpoint IS NOT NULL
        AND (jsonb_typeof(NEW.auth_checkpoint->'cursor')<>'null'
            OR jsonb_array_length(NEW.auth_checkpoint->'quarantine')<>0) THEN
        RAISE EXCEPTION 'installation removal Auth inventory remains unresolved' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER extension_removal_auth_checkpoint
    BEFORE INSERT OR UPDATE ON brassclaw_extension_removals
    FOR EACH ROW EXECUTE FUNCTION check_extension_removal_auth_checkpoint();
