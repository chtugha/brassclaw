-- Installation ids are reusable package names, not incarnation identities.
-- Bind every existing row once without rewriting its historical config bytes.
-- This is identity retention only; it grants no cleanup or dispatch authority.
ALTER TABLE brassclaw_extensions
    ADD COLUMN generation UUID NOT NULL DEFAULT gen_random_uuid();

CREATE TABLE brassclaw_extension_installation_generations (
    tenant_id TEXT NOT NULL,
    installation_id TEXT NOT NULL,
    generation UUID NOT NULL CHECK (generation <> '00000000-0000-0000-0000-000000000000'::uuid),
    extension_id TEXT NOT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('migration','installation')),
    retained_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id,installation_id,generation),
    UNIQUE (generation)
);

INSERT INTO brassclaw_extension_installation_generations
    (tenant_id,installation_id,generation,extension_id,origin)
SELECT tenant_id,id,generation,name,'migration' FROM brassclaw_extensions;

CREATE FUNCTION protect_extension_installation_generation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'retained installation generations are immutable' USING ERRCODE='23514';
END $$;
CREATE TRIGGER extension_generations_immutable
    BEFORE UPDATE OR DELETE ON brassclaw_extension_installation_generations
    FOR EACH ROW EXECUTE FUNCTION protect_extension_installation_generation();
CREATE TRIGGER extension_generations_no_truncate
    BEFORE TRUNCATE ON brassclaw_extension_installation_generations
    FOR EACH STATEMENT EXECUTE FUNCTION protect_extension_installation_generation();

CREATE FUNCTION check_extension_installation_generation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.generation IS NULL OR NEW.generation='00000000-0000-0000-0000-000000000000'::uuid THEN
        RAISE EXCEPTION 'invalid installation generation' USING ERRCODE='23514';
    END IF;
    IF TG_OP='UPDATE' THEN
        IF (NEW.id,NEW.tenant_id,NEW.name) IS DISTINCT FROM (OLD.id,OLD.tenant_id,OLD.name) THEN
            RAISE EXCEPTION 'installation identity cannot change' USING ERRCODE='23514';
        END IF;
        IF NEW.generation IS DISTINCT FROM OLD.generation THEN
            IF OLD.removed_at IS NULL OR NEW.removed_at IS NOT NULL
                OR EXISTS (SELECT 1 FROM brassclaw_extension_installation_generations
                    WHERE generation=NEW.generation) THEN
                RAISE EXCEPTION 'installation generation cannot replace a live or retained incarnation' USING ERRCODE='23514';
            END IF;
        END IF;
    ELSIF EXISTS (SELECT 1 FROM brassclaw_extension_installation_generations
            WHERE generation=NEW.generation)
        AND NOT EXISTS (SELECT 1 FROM brassclaw_extensions
            WHERE id=NEW.id AND tenant_id=NEW.tenant_id AND name=NEW.name AND generation=NEW.generation) THEN
        RAISE EXCEPTION 'installation generation cannot be reused' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;

CREATE FUNCTION retain_extension_installation_generation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    -- AFTER observes the row actually inserted/updated by ON CONFLICT, not a
    -- discarded EXCLUDED proposal. Failed writes retain no fictional instance.
    INSERT INTO brassclaw_extension_installation_generations
        (tenant_id,installation_id,generation,extension_id,origin)
    VALUES (NEW.tenant_id,NEW.id,NEW.generation,NEW.name,'installation')
    ON CONFLICT (tenant_id,installation_id,generation) DO NOTHING;
    IF NOT EXISTS (SELECT 1 FROM brassclaw_extension_installation_generations
        WHERE tenant_id=NEW.tenant_id AND installation_id=NEW.id
            AND generation=NEW.generation AND extension_id=NEW.name) THEN
        RAISE EXCEPTION 'installation generation lost its retained identity' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER extension_installation_generation_check
    BEFORE INSERT OR UPDATE ON brassclaw_extensions
    FOR EACH ROW EXECUTE FUNCTION check_extension_installation_generation();
-- Run before immediate native RI triggers too: callers may explicitly make
-- deferred constraints immediate without losing a valid first installation.
CREATE TRIGGER "00_extension_installation_generation_retain"
    AFTER INSERT OR UPDATE ON brassclaw_extensions
    FOR EACH ROW EXECUTE FUNCTION retain_extension_installation_generation();
ALTER TABLE brassclaw_extensions ADD CONSTRAINT extension_installation_generation_original
    FOREIGN KEY (tenant_id,id,generation)
    REFERENCES brassclaw_extension_installation_generations(tenant_id,installation_id,generation)
    ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED;
