-- Existing installation owner's removal custody. Progress records confirmed
-- owning-service results; it neither grants Auth authority nor executes cleanup.
CREATE TABLE brassclaw_extension_removals (
    removal_id UUID PRIMARY KEY CHECK (removal_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    revision BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    tenant_id TEXT NOT NULL,
    installation_id TEXT NOT NULL,
    generation UUID NOT NULL,
    extension_id TEXT NOT NULL,
    initiated_by JSONB NOT NULL CHECK ((jsonb_typeof(initiated_by)='object'
        AND initiated_by->>'tenant_id'=tenant_id
        AND length(initiated_by->>'user_id')>0
        AND jsonb_typeof(initiated_by->'invocation_id')='string') IS TRUE),
    original_activation_state TEXT NOT NULL CHECK (original_activation_state IN ('installed','disabled','enabled')),
    original_config JSONB NOT NULL CHECK (jsonb_typeof(original_config)='object'),
    account_cursor UUID CHECK (account_cursor IS NULL
        OR account_cursor <> '00000000-0000-0000-0000-000000000000'::uuid),
    accounts_complete BOOLEAN NOT NULL DEFAULT false,
    auth_originals_complete BOOLEAN NOT NULL DEFAULT false,
    files_removed BOOLEAN NOT NULL DEFAULT false,
    phase TEXT NOT NULL DEFAULT 'removing' CHECK (phase IN ('removing','removed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id,installation_id,generation),
    FOREIGN KEY (tenant_id,installation_id,generation)
        REFERENCES brassclaw_extension_installation_generations(tenant_id,installation_id,generation),
    CHECK (phase <> 'removed' OR (accounts_complete AND auth_originals_complete AND files_removed))
);

CREATE FUNCTION check_extension_removal_original() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE actual brassclaw_extensions%ROWTYPE;
BEGIN
    IF TG_OP='DELETE' THEN
        RAISE EXCEPTION 'installation removal originals cannot be deleted' USING ERRCODE='23514';
    END IF;
    IF TG_OP='INSERT' THEN
        SELECT * INTO actual FROM brassclaw_extensions
            WHERE tenant_id=NEW.tenant_id AND id=NEW.installation_id FOR UPDATE;
        IF NOT FOUND OR actual.generation<>NEW.generation OR actual.name<>NEW.extension_id
            OR actual.removed_at IS NOT NULL OR actual.config IS DISTINCT FROM NEW.original_config
            OR actual.activation_state<>NEW.original_activation_state
            OR NEW.revision<>1 OR NEW.account_cursor IS NOT NULL OR NEW.accounts_complete
            OR NEW.auth_originals_complete OR NEW.files_removed OR NEW.phase<>'removing' THEN
            RAISE EXCEPTION 'installation removal must capture the actual current incarnation' USING ERRCODE='23514';
        END IF;
    ELSE
        IF (NEW.removal_id,NEW.tenant_id,NEW.installation_id,NEW.generation,NEW.extension_id,
            NEW.initiated_by,NEW.original_activation_state,NEW.original_config,NEW.created_at)
            IS DISTINCT FROM
            (OLD.removal_id,OLD.tenant_id,OLD.installation_id,OLD.generation,OLD.extension_id,
            OLD.initiated_by,OLD.original_activation_state,OLD.original_config,OLD.created_at)
            OR OLD.phase='removed'
            OR NEW.revision<>OLD.revision+1
            OR (OLD.accounts_complete AND NEW.account_cursor IS DISTINCT FROM OLD.account_cursor)
            OR (OLD.account_cursor IS NOT NULL AND
                (NEW.account_cursor IS NULL OR NEW.account_cursor<OLD.account_cursor))
            OR (OLD.accounts_complete AND NOT NEW.accounts_complete)
            OR (OLD.auth_originals_complete AND NOT NEW.auth_originals_complete)
            OR (OLD.files_removed AND NOT NEW.files_removed) THEN
            RAISE EXCEPTION 'installation removal original or confirmed progress cannot change' USING ERRCODE='23514';
        END IF;
        IF NEW.phase='removed' AND NOT EXISTS (
            SELECT 1 FROM brassclaw_extensions WHERE tenant_id=NEW.tenant_id
                AND id=NEW.installation_id AND generation=NEW.generation
                AND removed_at IS NOT NULL AND activation_state='disabled') THEN
            RAISE EXCEPTION 'installation removal cannot finish before its own tombstone' USING ERRCODE='23514';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER extension_removal_original
    BEFORE INSERT OR UPDATE OR DELETE ON brassclaw_extension_removals
    FOR EACH ROW EXECUTE FUNCTION check_extension_removal_original();
CREATE TRIGGER extension_removal_no_truncate
    BEFORE TRUNCATE ON brassclaw_extension_removals
    FOR EACH STATEMENT EXECUTE FUNCTION protect_extension_installation_generation();

CREATE FUNCTION check_extension_removal_fence() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE retained_phase TEXT;
BEGIN
    SELECT phase INTO retained_phase FROM brassclaw_extension_removals
        WHERE tenant_id=OLD.tenant_id AND installation_id=OLD.id AND generation=OLD.generation;
    IF FOUND THEN
        IF TG_OP='DELETE' THEN
            -- The existing retention sweep may collect a settled tombstone.
            -- The immutable original refers to retained generation history,
            -- not to this mutable current row. An unfinished removal keeps it.
            IF retained_phase<>'removed' OR OLD.removed_at IS NULL THEN
                RAISE EXCEPTION 'unfinished installation removal retains its current row' USING ERRCODE='23514';
            END IF;
            RETURN OLD;
        END IF;
        IF NEW.generation IS DISTINCT FROM OLD.generation THEN
            IF retained_phase<>'removed' OR OLD.removed_at IS NULL OR NEW.removed_at IS NOT NULL THEN
                RAISE EXCEPTION 'installation removal still owns this incarnation' USING ERRCODE='23514';
            END IF;
        ELSIF NEW.activation_state<>'disabled' OR retained_phase='removed'
            OR (OLD.removed_at IS NOT NULL AND NEW.removed_at IS NULL) THEN
            RAISE EXCEPTION 'installation removal cannot reactivate its original incarnation' USING ERRCODE='23514';
        END IF;
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER extension_removal_fence BEFORE UPDATE OR DELETE ON brassclaw_extensions
    FOR EACH ROW EXECUTE FUNCTION check_extension_removal_fence();

CREATE FUNCTION check_extension_removal_truncate() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM brassclaw_extension_removals WHERE phase='removing') THEN
        RAISE EXCEPTION 'unfinished installation removals retain their current rows' USING ERRCODE='23514';
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER extension_removal_current_no_truncate
    BEFORE TRUNCATE ON brassclaw_extensions
    FOR EACH STATEMENT EXECUTE FUNCTION check_extension_removal_truncate();

-- Capturing Removing and disabling its exact current installation are one
-- transaction. The first claim cannot commit an enabled or missing incarnation.
CREATE FUNCTION verify_extension_removal_disabled() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM brassclaw_extension_removals r
        WHERE r.removal_id=NEW.removal_id AND r.phase='removing'
        AND NOT EXISTS (SELECT 1 FROM brassclaw_extensions e
            WHERE e.tenant_id=r.tenant_id AND e.id=r.installation_id
                AND e.generation=r.generation AND e.activation_state='disabled')) THEN
        RAISE EXCEPTION 'installation removal must disable its exact incarnation' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
CREATE CONSTRAINT TRIGGER extension_removal_disabled
    AFTER INSERT OR UPDATE ON brassclaw_extension_removals
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION verify_extension_removal_disabled();
