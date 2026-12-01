-- Resource provenance only. Existing admissions keep NULL and their historical
-- report profile; neither their bytes nor their outcome/approval are rewritten.
ALTER TABLE brassclaw_monty_task_admissions
    ADD COLUMN outcome_preparation_checksum BYTEA,
    ADD CONSTRAINT private_outcome_policy_shape CHECK (
        outcome_preparation_checksum IS NULL OR
        (origin_kind='private_work' AND octet_length(outcome_preparation_checksum)=32));

CREATE FUNCTION bind_private_outcome_original_policy() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE original jsonb;
BEGIN
    IF NEW.origin_kind<>'private_work' THEN RETURN NEW; END IF;
    SELECT p.definition_bytes::jsonb INTO STRICT original
    FROM brassclaw_monty_private_preparations p
    JOIN brassclaw_turns w USING(work_id)
    WHERE p.work_id=NEW.private_work_id AND w.record_kind='private_work'
        AND w.execution_run_id=NEW.run_id
        AND w.private_request_checksum=NEW.private_request_checksum
        AND w.private_definition_checksum=p.checksum;
    IF (NEW.outcome_preparation_checksum=decode(original->>'preparation_checksum','hex')
        AND brassclaw_checked_preparation_policy_v1(original->>'preparation_bytes',
            original->>'preparation_checksum') IS NOT NULL) IS NOT TRUE THEN
        RAISE EXCEPTION 'private outcome requires its original preparation' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER private_outcome_original_policy BEFORE INSERT
    ON brassclaw_monty_task_admissions FOR EACH ROW
    EXECUTE FUNCTION bind_private_outcome_original_policy();

-- protect_monty_task_admissions already compares every identity column, with
-- an explicit list of mutable phase/settlement pins. The new column is not in
-- that list: old NULLs cannot be relabeled and new references cannot change.
