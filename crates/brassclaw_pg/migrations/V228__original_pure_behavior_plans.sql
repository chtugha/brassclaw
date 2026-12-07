-- Independent operator plans precede existing single-case Work. This is data
-- custody only: no Q1/Q2/approval/activation is created or reinterpreted.
CREATE TABLE reborn_pure_behavior_plans (
    plan_id UUID PRIMARY KEY,
    submission_id UUID NOT NULL UNIQUE REFERENCES reborn_component_review_submissions(submission_id) ON DELETE RESTRICT,
    subject_checksum TEXT NOT NULL CHECK(subject_checksum ~ '^[0-9a-f]{64}$'),
    source_delivery_checksum BYTEA NOT NULL CHECK(octet_length(source_delivery_checksum)=32),
    source_confirmation_checksum BYTEA NOT NULL CHECK(octet_length(source_confirmation_checksum)=32),
    source_selection_checksum TEXT NOT NULL CHECK(source_selection_checksum ~ '^[0-9a-f]{64}$'),
    reviewer TEXT NOT NULL CHECK(length(reviewer)>0),
    source_view_bytes TEXT NOT NULL,
    source_view_checksum TEXT NOT NULL CHECK(source_view_checksum=encode(sha256(convert_to(source_view_bytes,'UTF8')),'hex')),
    preparation_bytes TEXT NOT NULL,
    preparation_checksum TEXT NOT NULL CHECK(preparation_checksum=encode(sha256(convert_to(preparation_bytes,'UTF8')),'hex')),
    plan_bytes TEXT NOT NULL,
    checksum BYTEA NOT NULL CHECK(checksum=sha256(convert_to(plan_bytes,'UTF8'))),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CHECK(plan_id<>submission_id),
    FOREIGN KEY(submission_id,source_delivery_checksum) REFERENCES brassclaw_monty_private_deliveries(work_id,checksum) ON DELETE RESTRICT,
    FOREIGN KEY(submission_id,source_confirmation_checksum) REFERENCES reborn_component_review_work_confirmations(submission_id,checksum) ON DELETE RESTRICT,
    FOREIGN KEY(submission_id,source_selection_checksum) REFERENCES reborn_component_validator_selections(submission_id,checksum) ON DELETE RESTRICT
);
-- One identity namespace serializes competing case creation and reservation.
-- An existing independent case can never become a later plan's observation.
CREATE TABLE reborn_pure_behavior_case_identities (
    case_id UUID PRIMARY KEY,
    plan_id UUID REFERENCES reborn_pure_behavior_plans(plan_id) ON DELETE RESTRICT
);
INSERT INTO reborn_pure_behavior_case_identities(case_id) SELECT case_id FROM reborn_original_pure_cases;
CREATE TABLE reborn_pure_behavior_plan_cases (
    case_id UUID PRIMARY KEY REFERENCES reborn_pure_behavior_case_identities(case_id) ON DELETE RESTRICT,
    plan_id UUID NOT NULL REFERENCES reborn_pure_behavior_plans(plan_id) ON DELETE RESTRICT,
    export TEXT NOT NULL CHECK(length(export)>0),
    ordinal BIGINT NOT NULL CHECK(ordinal>=0),
    inputs_bytes TEXT NOT NULL,
    bound_inputs_bytes TEXT,
    UNIQUE(plan_id,export,ordinal)
);
CREATE FUNCTION verify_pure_behavior_plan() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE p JSONB:=NEW.plan_bytes::jsonb; v JSONB:=NEW.source_view_bytes::jsonb;
BEGIN
 IF (p ?& ARRAY['format','request','reviewer','source_view_bytes','preparation_bytes','preparation_checksum','cases']
    AND p-ARRAY['format','request','reviewer','source_view_bytes','preparation_bytes','preparation_checksum','cases']='{}'::jsonb
    AND p->>'format'='original-pure-behavior-plan/1' AND p->>'reviewer'=NEW.reviewer
    AND p->>'source_view_bytes'=NEW.source_view_bytes
    AND p->>'preparation_bytes'=NEW.preparation_bytes AND p->>'preparation_checksum'=NEW.preparation_checksum
    AND p->'request'->>'plan_id'=NEW.plan_id::text AND p->'request'->>'submission_id'=NEW.submission_id::text
    AND p->'request'->>'source_view_checksum'=NEW.source_view_checksum
    AND jsonb_typeof(p->'cases')='array' AND jsonb_array_length(p->'cases')>0
    AND v->>'format'='pure-behavior-source-view/1'
    AND v->'subject'->>'submission_id'=NEW.submission_id::text
    AND v->'subject'->>'subject_checksum'=NEW.subject_checksum
    AND (v->'subject'->'candidate'->'reference'->>'class_code')::integer=22
    AND v->'subject'->>'format'='component-validator-subject/1'
    AND v->'delivery'=jsonb_build_object('id',NEW.submission_id,'checksum',encode(NEW.source_delivery_checksum,'hex'))
    AND v->'confirmation'=jsonb_build_object('id',NEW.submission_id,'checksum',encode(NEW.source_confirmation_checksum,'hex'))
    AND encode(sha256(convert_to(v->>'selection_bytes','UTF8')),'hex')=NEW.source_selection_checksum
    AND EXISTS(SELECT 1 FROM reborn_component_review_submissions s
        JOIN reborn_component_validator_selections original USING(submission_id)
        WHERE s.submission_id=NEW.submission_id AND s.checksum=NEW.subject_checksum
        AND original.selection_bytes=v->>'selection_bytes')
 ) IS NOT TRUE THEN RAISE EXCEPTION 'original Pure behavior plan differs' USING ERRCODE='23514'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER pure_behavior_plan_original BEFORE INSERT ON reborn_pure_behavior_plans
 FOR EACH ROW EXECUTE FUNCTION verify_pure_behavior_plan();

CREATE FUNCTION reserve_pure_behavior_case() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE p JSONB; owner UUID;
BEGIN
 INSERT INTO reborn_pure_behavior_case_identities(case_id,plan_id) VALUES(NEW.case_id,NEW.plan_id) ON CONFLICT(case_id) DO NOTHING;
 SELECT plan_id INTO owner FROM reborn_pure_behavior_case_identities WHERE case_id=NEW.case_id;
 SELECT plan_bytes::jsonb INTO p FROM reborn_pure_behavior_plans WHERE plan_id=NEW.plan_id;
 IF (owner=NEW.plan_id AND (NOT EXISTS(SELECT 1 FROM reborn_original_pure_cases WHERE case_id=NEW.case_id)
        OR EXISTS(SELECT 1 FROM reborn_pure_behavior_plan_cases prior_reservation WHERE prior_reservation.case_id=NEW.case_id AND prior_reservation.plan_id=NEW.plan_id))
    AND EXISTS(SELECT 1 FROM jsonb_array_elements(p->'cases') c WHERE c->>'id'=NEW.case_id::text
        AND c->>'export'=NEW.export AND (c->>'ordinal')::bigint=NEW.ordinal
        AND c->'inputs'=NEW.inputs_bytes::jsonb
        AND c->'bound_inputs'=COALESCE(NEW.bound_inputs_bytes::jsonb,'null'::jsonb))) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure behavior case already exists or differs from its original plan' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER pure_behavior_case_reservation BEFORE INSERT ON reborn_pure_behavior_plan_cases
 FOR EACH ROW EXECUTE FUNCTION reserve_pure_behavior_case();
CREATE FUNCTION require_pure_behavior_case_reservation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner UUID; c JSONB:=NEW.case_bytes::jsonb;
BEGIN
 INSERT INTO reborn_pure_behavior_case_identities(case_id) VALUES(NEW.case_id) ON CONFLICT(case_id) DO NOTHING;
 SELECT plan_id INTO owner FROM reborn_pure_behavior_case_identities WHERE case_id=NEW.case_id;
 IF owner IS NOT NULL AND NOT EXISTS(SELECT 1 FROM reborn_pure_behavior_plan_cases pc
    JOIN reborn_pure_behavior_plans p USING(plan_id)
    WHERE pc.case_id=NEW.case_id AND pc.plan_id=owner AND p.submission_id=NEW.submission_id
    AND p.subject_checksum=NEW.subject_checksum AND pc.bound_inputs_bytes IS NOT NULL
    AND pc.export=c->>'export' AND pc.inputs_bytes::jsonb=c->'inputs') THEN
    RAISE EXCEPTION 'Pure case differs from its preceding behavior plan' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER pure_case_preceding_behavior_plan BEFORE INSERT ON reborn_original_pure_cases
 FOR EACH ROW EXECUTE FUNCTION require_pure_behavior_case_reservation();

CREATE TRIGGER pure_behavior_plans_immutable BEFORE UPDATE OR DELETE ON reborn_pure_behavior_plans FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER pure_behavior_plans_no_truncate BEFORE TRUNCATE ON reborn_pure_behavior_plans FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER pure_behavior_cases_immutable BEFORE UPDATE OR DELETE ON reborn_pure_behavior_plan_cases FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER pure_behavior_cases_no_truncate BEFORE TRUNCATE ON reborn_pure_behavior_plan_cases FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER pure_behavior_identities_immutable BEFORE UPDATE OR DELETE ON reborn_pure_behavior_case_identities FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER pure_behavior_identities_no_truncate BEFORE TRUNCATE ON reborn_pure_behavior_case_identities FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();
