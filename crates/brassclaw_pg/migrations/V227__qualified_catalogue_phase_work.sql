-- Connected later Catalogue Q1 Work, preserving every historical original.
-- Whole current guards below extend V223. V225's independent bounded envelope
-- parser, native terminal/admission/delivery guards remain unchanged.
CREATE FUNCTION private_validator_phase_work_id(submission UUID, phase TEXT, qualification BYTEA)
RETURNS UUID LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE digest BYTEA;
BEGIN
    IF (phase='q1' AND submission<>'00000000-0000-0000-0000-000000000000'::uuid
        AND octet_length(qualification)=32) IS NOT TRUE THEN
        RAISE EXCEPTION 'invalid validator phase correlation' USING ERRCODE='23514';
    END IF;
    digest:=substring(sha256(convert_to('validator-phase-work/1:','UTF8')
        ||decode(replace(submission::text,'-',''),'hex')||convert_to(':'||phase||':','UTF8')
        ||qualification) FROM 1 FOR 16);
    digest:=set_byte(digest,6,(get_byte(digest,6)&15)|128);
    digest:=set_byte(digest,8,(get_byte(digest,8)&63)|128);
    RETURN encode(digest,'hex')::uuid;
END $$;

-- Derived directly from immutable request bytes: no duplicate mutable phase
-- column and no generated-column/BEFORE-trigger identity ambiguity.
CREATE UNIQUE INDEX private_validator_phase_unique ON brassclaw_turns(
    validator_submission_id,
    (CASE WHEN private_request_bytes::jsonb->'original'->>'purpose'='validator_phase/1'
        THEN private_request_bytes::jsonb->'original'->>'phase' ELSE 'original' END))
    WHERE validator_submission_id IS NOT NULL;
DROP INDEX private_validator_original_unique;

ALTER TABLE reborn_validator_q1_runs ADD COLUMN review_phase TEXT NOT NULL DEFAULT 'original'
    CHECK(review_phase IN ('original','q1'));
DO $$ DECLARE c RECORD; count_found INTEGER:=0;
BEGIN
    FOR c IN SELECT x.conname FROM pg_constraint x
        WHERE x.conrelid='reborn_validator_q1_runs'::regclass AND x.contype='u'
            AND (SELECT array_agg(a.attname::text ORDER BY u.ordinal)
                FROM unnest(x.conkey) WITH ORDINALITY u(number,ordinal)
                JOIN pg_attribute a ON a.attrelid=x.conrelid AND a.attnum=u.number)
                =ARRAY['submission_id','validator_selection_checksum']::text[]
    LOOP
        EXECUTE format('ALTER TABLE reborn_validator_q1_runs DROP CONSTRAINT %I',c.conname);
        count_found:=count_found+1;
    END LOOP;
    IF count_found<>1 THEN RAISE EXCEPTION 'unexpected original validator run key' USING ERRCODE='23514'; END IF;
END $$;
ALTER TABLE reborn_validator_q1_runs ADD CONSTRAINT validator_q1_phase_selection_unique
    UNIQUE(submission_id,review_phase,validator_selection_checksum);

CREATE OR REPLACE FUNCTION protect_private_work_origin() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE req jsonb; origin jsonb; old_identity jsonb; new_identity jsonb;
BEGIN
    IF TG_OP='TRUNCATE' THEN
        RAISE EXCEPTION 'retained work origins cannot be truncated' USING ERRCODE='23514';
    END IF;
    IF TG_OP='DELETE' THEN
        IF OLD.record_kind<>'legacy' THEN
            RAISE EXCEPTION 'retained work origins cannot be removed' USING ERRCODE='23514';
        END IF;
        RETURN OLD;
    END IF;
    IF TG_OP='UPDATE' AND OLD.record_kind IS DISTINCT FROM NEW.record_kind THEN
        RAISE EXCEPTION 'work origins cannot be reinterpreted' USING ERRCODE='23514';
    END IF;
    IF NEW.record_kind='legacy' THEN RETURN NEW; END IF;
    IF NEW.record_kind='chat_run_address' THEN
        IF TG_OP='UPDATE' AND (to_jsonb(OLD)-'updated_at') IS DISTINCT FROM (to_jsonb(NEW)-'updated_at') THEN
            RAISE EXCEPTION 'chat run addresses are immutable' USING ERRCODE='23514';
        END IF;
        RETURN NEW;
    END IF;
    req:=NEW.private_request_bytes::jsonb;
    origin:=req->'original';
    IF (jsonb_typeof(req)='object'
        AND req-'format'-'work_id'-'run_id'-'original'-'context'-'original_preparation_checksum'-'original_workflow_checksum'='{}'::jsonb
        AND req ?& ARRAY['format','work_id','run_id','original','context','original_preparation_checksum','original_workflow_checksum']
        AND (req->'original_preparation_checksum'='null'::jsonb OR private_work_hash_value(req->'original_preparation_checksum'))
        AND (req->'original_workflow_checksum'='null'::jsonb OR private_work_hash_value(req->'original_workflow_checksum'))
        AND req->>'format'='private-work-request/1'
        AND (req->>'work_id')::uuid=NEW.work_id
        AND (req->>'run_id')::uuid=NEW.execution_run_id
        AND req->'context'->>'tenant_id'=NEW.tenant_id
        AND (req->'context')-'tenant_id'-'agent_id'-'project_id'-'actor'='{}'::jsonb
        AND req->'context' ?& ARRAY['tenant_id','agent_id','project_id','actor']
        AND jsonb_typeof(req->'context')='object'
        AND jsonb_typeof(req->'context'->'tenant_id')='string'
        AND jsonb_typeof(req->'context'->'agent_id') IN ('null','string')
        AND jsonb_typeof(req->'context'->'project_id') IN ('null','string')
        AND (req->'context'->'actor'='null'::jsonb OR
            (jsonb_typeof(req->'context'->'actor')='object'
             AND (req->'context'->'actor')-'user_id'='{}'::jsonb
             AND jsonb_typeof(req->'context'->'actor'->'user_id')='string'))) IS NOT TRUE THEN
        RAISE EXCEPTION 'private request identity is invalid' USING ERRCODE='23514';
    END IF;
    IF NEW.original_pure_case_id IS NOT NULL THEN
        IF (origin->>'purpose'='original_pure_case/1'
            AND origin ?& ARRAY['purpose','case_id','case_checksum']
            AND (origin-ARRAY['purpose','case_id','case_checksum'])='{}'::jsonb
            AND (origin->>'case_id')::uuid=NEW.original_pure_case_id
            AND NEW.work_id=NEW.original_pure_case_id AND NEW.execution_run_id=NEW.original_pure_case_id
            AND EXISTS(SELECT 1 FROM reborn_original_pure_cases c WHERE c.case_id=NEW.original_pure_case_id
                AND c.execution_context=req->'context' AND origin->'case_checksum'=
                    (SELECT jsonb_agg(get_byte(c.checksum,n) ORDER BY n) FROM generate_series(0,31)n))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private original Pure case mismatch' USING ERRCODE='23514';
        END IF;
    ELSIF NEW.validator_submission_id IS NOT NULL THEN
      IF origin->>'purpose'='validator_phase/1' THEN
        IF (NEW.private_request_bytes IS JSON OBJECT WITH UNIQUE KEYS
            AND origin ?& ARRAY['purpose','submission_id','subject_checksum','phase',
                'selection_checksum','qualification_checksum']
            AND origin-ARRAY['purpose','submission_id','subject_checksum','phase',
                'selection_checksum','qualification_checksum']='{}'::jsonb
            AND origin->>'phase'='q1'
            AND (origin->>'submission_id')::uuid=NEW.validator_submission_id
            AND EXISTS(SELECT 1 FROM reborn_component_review_submissions s
                JOIN reborn_component_validator_selections v USING(submission_id)
                JOIN reborn_component_review_phase_qualifications p USING(submission_id,phase)
                JOIN reborn_component_review_queue_bindings b ON b.submission_id=s.submission_id
                WHERE s.submission_id=NEW.validator_submission_id AND v.phase='q1'
                    AND s.subject_bytes::jsonb->'candidate'->>'class_code'='23'
                    AND origin->'subject_checksum'=
                        (SELECT jsonb_agg(get_byte(decode(s.checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n)
                    AND origin->'selection_checksum'=private_work_sha256_array(convert_to(v.selection_bytes,'UTF8'))
                    AND origin->'qualification_checksum'=private_work_sha256_array(convert_to(p.binding_bytes,'UTF8'))
                    AND req->'original_preparation_checksum'=private_work_sha256_array(
                        convert_to(v.selection_bytes::jsonb->>'preparation_bytes','UTF8'))
                    AND req->'original_workflow_checksum'=private_work_sha256_array(
                        convert_to(v.selection_bytes::jsonb->>'validator_selection_bytes','UTF8'))
                    AND NEW.work_id=private_validator_phase_work_id(s.submission_id,'q1',decode(p.checksum,'hex'))
                    AND NEW.execution_run_id=NEW.work_id
                    AND req->'context'->'actor'->>'user_id'=s.actor
                    AND (b.binding_bytes::jsonb->>'queue_bytes')::jsonb->>'tenant_id'=NEW.tenant_id
                    AND req->'context'->>'agent_id'=(b.binding_bytes::jsonb->>'queue_bytes')::jsonb->>'agent_id'
                    AND (req->'context'->'project_id'='null'::jsonb OR
                        req->'context'->>'project_id'=(b.binding_bytes::jsonb->>'queue_bytes')::jsonb->>'project_id'))) IS NOT TRUE THEN
            RAISE EXCEPTION 'qualified phase original differs' USING ERRCODE='23514';
        END IF;
      ELSE
        IF (origin->>'purpose'='validator_structural'
            AND (origin->>'submission_id')::uuid=NEW.validator_submission_id
            AND origin-'purpose'-'submission_id'-'subject_checksum'='{}'::jsonb
            AND EXISTS(SELECT 1 FROM reborn_component_review_submissions s
                WHERE s.submission_id=NEW.validator_submission_id AND origin->'subject_checksum'=
                (SELECT jsonb_agg(get_byte(decode(s.checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private validator original mismatch' USING ERRCODE='23514';
        END IF;
      END IF;
    ELSE
        IF (origin->>'purpose'='prefix_source_only'
            AND (origin->>'job_id')::uuid=NEW.prefix_job_id
            AND origin-'purpose'-'job_id'-'definition_checksum'='{}'::jsonb
            AND EXISTS(SELECT 1 FROM brassclaw_prefix_job_definitions d
                WHERE d.job_id=NEW.prefix_job_id AND d.definition_format='prefix-job-definition/2'
                AND d.private_context IS NOT DISTINCT FROM req->'context' AND origin->'definition_checksum'=
                private_work_sha256_array(decode(d.request_checksum||d.program_checksum||d.input_checksum,'hex')))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private prefix original mismatch' USING ERRCODE='23514';
        END IF;
    END IF;
    IF TG_OP='INSERT' THEN
        IF NEW.status<>'awaiting_preparation' OR NEW.version<>1 THEN
            RAISE EXCEPTION 'private work must begin unclaimed and unprepared' USING ERRCODE='23514';
        END IF;
        RETURN NEW;
    END IF;
    old_identity:=to_jsonb(OLD)-ARRAY['status','version','updated_at','private_definition_checksum',
        'preparation_reason','ready_at','private_runner_id','private_claim_checksum',
        'private_claim_generation','private_claim_attempts','private_lease_deadline',
        'private_cancel_revision','private_cancel_requested_at','private_admission_run','private_terminal_checksum'];
    new_identity:=to_jsonb(NEW)-ARRAY['status','version','updated_at','private_definition_checksum',
        'preparation_reason','ready_at','private_runner_id','private_claim_checksum',
        'private_claim_generation','private_claim_attempts','private_lease_deadline',
        'private_cancel_revision','private_cancel_requested_at','private_admission_run','private_terminal_checksum'];
    IF old_identity IS DISTINCT FROM new_identity OR NEW.version<>OLD.version+1 THEN
        RAISE EXCEPTION 'private original is immutable and versioned' USING ERRCODE='23514';
    END IF;
    IF OLD.private_definition_checksum IS NOT NULL AND
        NEW.private_definition_checksum IS DISTINCT FROM OLD.private_definition_checksum THEN
        RAISE EXCEPTION 'private preparation cannot be replaced' USING ERRCODE='23514';
    END IF;
    IF OLD.ready_at IS NOT NULL AND NEW.ready_at IS DISTINCT FROM OLD.ready_at THEN
        RAISE EXCEPTION 'private ready timestamp is immutable' USING ERRCODE='23514';
    END IF;
    IF NOT ((OLD.status='awaiting_preparation' AND NEW.status IN ('ready','cancelled'))
        OR (OLD.status='ready' AND NEW.status IN ('claimed','cancelled'))
        OR (OLD.status='claimed' AND NEW.status IN ('claimed','settled','reconciliation_required'))
        OR (OLD.status='reconciliation_required' AND NEW.status='settled')) THEN
        RAISE EXCEPTION 'private work transition is not allowed' USING ERRCODE='23514';
    END IF;
    IF OLD.private_claim_generation>0 AND
        (NEW.private_runner_id IS DISTINCT FROM OLD.private_runner_id
         OR NEW.private_claim_checksum IS DISTINCT FROM OLD.private_claim_checksum
         OR NEW.private_claim_generation<>OLD.private_claim_generation
         OR NEW.private_claim_attempts<>OLD.private_claim_attempts
         OR NEW.private_admission_run IS DISTINCT FROM OLD.private_admission_run) THEN
        RAISE EXCEPTION 'an admitted private attempt cannot be replaced' USING ERRCODE='23514';
    END IF;
    IF NEW.private_cancel_revision<OLD.private_cancel_revision
        OR NEW.private_cancel_revision>OLD.private_cancel_revision+1
        OR (NEW.private_cancel_revision=OLD.private_cancel_revision
            AND NEW.private_cancel_requested_at IS DISTINCT FROM OLD.private_cancel_requested_at) THEN
        RAISE EXCEPTION 'private cancellation is monotonic' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION verify_private_preparation_original() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE envelope jsonb:=NEW.definition_bytes::jsonb; work brassclaw_turns%ROWTYPE; capture jsonb;
BEGIN
    SELECT * INTO STRICT work FROM brassclaw_turns WHERE work_id=NEW.work_id FOR UPDATE;
    IF (envelope ?& ARRAY['format','work_id','run_id','request_checksum','preparation_bytes','preparation_checksum',
            'worker_checksum','root_revision_bytes','root_revision_version','workflow_checksum','input_checksum','domain']
        AND CASE envelope->>'format'
            WHEN 'private-work-definition/1' THEN NOT (envelope ?| ARRAY['root_preparation_bytes','root_preparation_checksum'])
                AND envelope-ARRAY['format','work_id','run_id','request_checksum','preparation_bytes','preparation_checksum',
                    'worker_checksum','root_revision_bytes','root_revision_version','workflow_checksum','input_checksum','domain']='{}'::jsonb
            WHEN 'private-work-definition/2' THEN envelope ?& ARRAY['root_preparation_bytes','root_preparation_checksum']
                AND envelope-ARRAY['format','work_id','run_id','request_checksum','preparation_bytes','preparation_checksum',
                    'worker_checksum','root_revision_bytes','root_revision_version','workflow_checksum','input_checksum','domain',
                    'root_preparation_bytes','root_preparation_checksum']='{}'::jsonb
                AND jsonb_typeof(envelope->'root_preparation_bytes') IN ('string','null')
                AND jsonb_typeof(envelope->'root_preparation_checksum') IN ('string','null')
            ELSE false END
        AND work.record_kind='private_work' AND work.status='awaiting_preparation'
        AND private_work_hash_value(envelope->'worker_checksum')
        AND private_work_hash_value(envelope->'workflow_checksum')
        AND private_work_hash_value(envelope->'input_checksum')
        AND (envelope->>'run_id')::uuid=work.execution_run_id
        AND envelope->'request_checksum'=
            (SELECT jsonb_agg(get_byte(work.private_request_checksum,n) ORDER BY n) FROM generate_series(0,31)n)
        AND envelope->>'preparation_checksum'=encode(sha256(convert_to(envelope->>'preparation_bytes','UTF8')),'hex')
        AND (envelope->>'preparation_bytes')::jsonb->>'format'='task-preparation-capture/1'
        AND (envelope->'domain'->>'purpose')=(work.private_request_bytes::jsonb->'original'->>'purpose')) IS NOT TRUE THEN
        RAISE EXCEPTION 'private preparation must retain its original Work' USING ERRCODE='23514';
    END IF;
    IF work.private_request_bytes::jsonb->'original_preparation_checksum'<>'null'::jsonb
        AND work.private_request_bytes::jsonb->'original_preparation_checksum' IS DISTINCT FROM
            (SELECT jsonb_agg(get_byte(decode(envelope->>'preparation_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n) THEN
        RAISE EXCEPTION 'private preparation cannot replace captured limits/revision' USING ERRCODE='23514';
    END IF;
    IF work.private_request_bytes::jsonb->'original_workflow_checksum'<>'null'::jsonb
        AND work.private_request_bytes::jsonb->'original_workflow_checksum' IS DISTINCT FROM envelope->'workflow_checksum' THEN
        RAISE EXCEPTION 'private preparation cannot replace a captured workflow' USING ERRCODE='23514';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM reborn_component_revisions r
        WHERE r.component_id=((envelope->>'root_revision_bytes')::jsonb->>'uuid')::uuid
            AND r.version=(envelope->>'root_revision_version')::bigint AND r.class_code=10
            AND r.revision_bytes=envelope->>'root_revision_bytes'
            AND r.checksum=encode(sha256(convert_to(envelope->>'root_revision_bytes','UTF8')),'hex')
            AND CASE envelope->>'format'
                WHEN 'private-work-definition/1' THEN r.revision_preparation_bytes IS NULL AND r.revision_preparation_checksum IS NULL
                WHEN 'private-work-definition/2' THEN
                    (envelope->>'root_preparation_bytes') IS NOT DISTINCT FROM r.revision_preparation_bytes
                    AND (envelope->>'root_preparation_checksum') IS NOT DISTINCT FROM r.revision_preparation_checksum
                ELSE false END) THEN
        RAISE EXCEPTION 'private preparation root is not exact retained bytes' USING ERRCODE='23514';
    END IF;
    IF work.original_pure_case_id IS NOT NULL THEN
        IF (envelope->'domain' ?& ARRAY['purpose','case_id','case_checksum']
            AND (envelope->'domain')-ARRAY['purpose','case_id','case_checksum']='{}'::jsonb
            AND (envelope->'domain'->>'case_id')::uuid=work.original_pure_case_id
            AND EXISTS(SELECT 1 FROM reborn_original_pure_cases c WHERE c.case_id=work.original_pure_case_id
                AND envelope->'domain'->'case_checksum'=
                    (SELECT jsonb_agg(get_byte(c.checksum,n) ORDER BY n) FROM generate_series(0,31)n)
                AND envelope->'worker_checksum'=c.case_bytes::jsonb->'worker_checksum'
                AND envelope->'input_checksum'=
                    private_work_sha256_array(convert_to('{}','UTF8')))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private original Pure case preparation mismatch' USING ERRCODE='23514';
        END IF;
    ELSIF work.prefix_job_id IS NOT NULL THEN
        IF ((envelope->'domain')-'purpose'-'job_id'='{}'::jsonb
            AND (envelope->'domain'->>'job_id')::uuid=work.prefix_job_id
            AND EXISTS(SELECT 1 FROM brassclaw_prefix_job_definitions d WHERE d.job_id=work.prefix_job_id
                AND d.definition_format='prefix-job-definition/2'
                AND envelope->>'preparation_bytes'=d.original_preparation_bytes
                AND envelope->>'preparation_checksum'=d.original_preparation_checksum
                AND envelope->'workflow_checksum'=
                    (SELECT jsonb_agg(get_byte(decode(d.program_checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n)
                AND envelope->'input_checksum'=
                    (SELECT jsonb_agg(get_byte(decode(d.input_checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private prefix preparation mismatch' USING ERRCODE='23514';
        END IF;
    ELSIF work.private_request_bytes::jsonb->'original'->>'purpose'='validator_phase/1' THEN
        IF ((envelope->'domain') ?& ARRAY['purpose','capture_bytes','capture_checksum']
            AND (envelope->'domain')-ARRAY['purpose','capture_bytes','capture_checksum']='{}'::jsonb
            AND envelope->'domain'->'capture_checksum'=
                private_work_sha256_array(convert_to(envelope->'domain'->>'capture_bytes','UTF8'))
            AND (envelope->'domain'->>'capture_bytes') IS JSON OBJECT WITH UNIQUE KEYS) IS NOT TRUE THEN
            RAISE EXCEPTION 'qualified phase input capture differs' USING ERRCODE='23514';
        END IF;
        capture:=(envelope->'domain'->>'capture_bytes')::jsonb;
        IF (capture ?& ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                'preparation_bytes','preparation_checksum','worker_checksum','phase']
            AND capture-ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                'preparation_bytes','preparation_checksum','worker_checksum','phase']='{}'::jsonb
            AND capture->>'format'='validator-input-capture/2'
            AND capture->'phase' ?& ARRAY['phase','qualification_bytes','qualification_checksum']
            AND (capture->'phase')-ARRAY['phase','qualification_bytes','qualification_checksum']='{}'::jsonb
            AND capture->'phase'->>'phase'='q1'
            AND (capture->>'submission_id')::uuid=work.validator_submission_id
            AND capture->>'preparation_bytes'=envelope->>'preparation_bytes'
            AND capture->>'preparation_checksum'=envelope->>'preparation_checksum'
            AND envelope->'worker_checksum'=
                (SELECT jsonb_agg(get_byte(decode(capture->>'worker_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND capture->>'validator_checksum'=encode(sha256(convert_to(capture->>'validator_bytes','UTF8')),'hex')
            AND capture->>'input_checksum'=encode(sha256(convert_to(capture->>'input_bytes','UTF8')),'hex')
            AND envelope->'workflow_checksum'=private_work_sha256_array(convert_to(capture->>'validator_bytes','UTF8'))
            AND envelope->'input_checksum'=private_work_sha256_array(convert_to(capture->>'input_bytes','UTF8'))
            AND EXISTS(SELECT 1 FROM reborn_component_validator_selections v
                JOIN reborn_component_review_submissions s USING(submission_id)
                JOIN reborn_component_review_phase_qualifications p USING(submission_id,phase)
                WHERE v.submission_id=work.validator_submission_id AND v.phase='q1'
                    AND capture->>'subject_checksum'=s.checksum
                    AND capture->>'validator_selection_bytes'=v.selection_bytes
                    AND capture->>'validator_selection_checksum'=v.checksum
                    AND capture->>'validator_bytes'=v.selection_bytes::jsonb->>'validator_selection_bytes'
                    AND capture->>'preparation_bytes'=v.selection_bytes::jsonb->>'preparation_bytes'
                    AND capture->>'preparation_checksum'=v.selection_bytes::jsonb->>'preparation_checksum'
                    AND capture->'phase'->>'qualification_bytes'=p.binding_bytes
                    AND capture->'phase'->>'qualification_checksum'=p.checksum
                    AND capture->>'worker_checksum'=(p.binding_bytes::jsonb->>'profile_bytes')::jsonb->>'worker_checksum'
                    AND work.private_request_bytes::jsonb->'original'->'qualification_checksum'=
                        private_work_sha256_array(convert_to(p.binding_bytes,'UTF8'))
                    AND work.private_request_bytes::jsonb->'original'->'selection_checksum'=
                        private_work_sha256_array(convert_to(v.selection_bytes,'UTF8')))) IS NOT TRUE THEN
            RAISE EXCEPTION 'qualified phase capture lost its original binding' USING ERRCODE='23514';
        END IF;
    ELSE
        IF (envelope->'domain' ?& ARRAY['purpose','capture_bytes','capture_checksum']
            AND (envelope->'domain')-'purpose'-'capture_bytes'-'capture_checksum'='{}'::jsonb
            AND envelope->'domain'->'capture_checksum'=
                private_work_sha256_array(convert_to(envelope->'domain'->>'capture_bytes','UTF8'))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
        END IF;
        capture:=(envelope->'domain'->>'capture_bytes')::jsonb;
        IF (capture ?& ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                'preparation_bytes','preparation_checksum','worker_checksum']
            AND (capture-ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                'preparation_bytes','preparation_checksum','worker_checksum'])='{}'::jsonb
            AND capture->>'format'='validator-input-capture/1'
            AND (capture->>'submission_id')::uuid=work.validator_submission_id
            AND capture->>'preparation_bytes'=envelope->>'preparation_bytes'
            AND capture->>'preparation_checksum'=envelope->>'preparation_checksum'
            AND envelope->'worker_checksum'=
                (SELECT jsonb_agg(get_byte(decode(capture->>'worker_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND capture->>'validator_checksum'=encode(sha256(convert_to(capture->>'validator_bytes','UTF8')),'hex')
            AND capture->>'input_checksum'=encode(sha256(convert_to(capture->>'input_bytes','UTF8')),'hex')
            AND envelope->'workflow_checksum'=
                (SELECT jsonb_agg(get_byte(decode(capture->>'validator_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND envelope->'input_checksum'=
                (SELECT jsonb_agg(get_byte(decode(capture->>'input_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND EXISTS(SELECT 1 FROM reborn_component_validator_selections v
                JOIN reborn_component_review_submissions subject USING(submission_id)
                WHERE v.submission_id=work.validator_submission_id AND v.phase='original'
                    AND capture->>'subject_checksum'=subject.checksum
                    AND capture->>'validator_selection_bytes'=v.selection_bytes
                    AND capture->>'validator_selection_checksum'=v.checksum
                    AND capture->>'validator_bytes'=v.selection_bytes::jsonb->>'validator_selection_bytes')) IS NOT TRUE THEN
            RAISE EXCEPTION 'private validator capture differs from its domain originals' USING ERRCODE='23514';
        END IF;
    END IF;
    RETURN NEW;
END $$;

-- Keep original confirmations original-only; V211 relationships do not widen.
CREATE OR REPLACE FUNCTION verify_review_work_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE c jsonb:=NEW.confirmation_bytes::jsonb;
BEGIN
    IF (c ?& ARRAY['format','scope','submission_id','subject_checksum','work_id','run_id','delivery_checksum',
        'validator_selection_checksum','evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'q1_qualified','human_q2','activation']
        AND c-ARRAY['format','scope','submission_id','subject_checksum','work_id','run_id','delivery_checksum',
        'validator_selection_checksum','evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'q1_qualified','human_q2','activation']='{}'::jsonb
        AND c->>'format'='component-review-work-confirmation/1' AND c->>'scope'='structural-observations-only'
        AND c->'q1_qualified'='false'::jsonb AND c->'human_q2'='false'::jsonb AND c->'activation'='false'::jsonb
        AND (c->>'submission_id')::uuid=NEW.submission_id AND (c->>'work_id')::uuid=NEW.work_id
        AND c->'delivery_checksum'=(SELECT jsonb_agg(get_byte(NEW.delivery_checksum,n) ORDER BY n) FROM generate_series(0,31)n)
        AND EXISTS(SELECT 1 FROM reborn_component_review_requests r
            JOIN brassclaw_turns w ON w.validator_submission_id=r.submission_id
                AND w.private_request_bytes::jsonb->'original'->>'purpose'='validator_structural'
            JOIN brassclaw_monty_private_deliveries d ON d.work_id=w.work_id
            JOIN reborn_validator_q1_runs v ON v.submission_id=r.submission_id AND v.review_phase='original'
            JOIN reborn_component_review_evidence e ON e.evidence_id=v.evidence_id
            WHERE r.submission_id=NEW.submission_id AND r.subject_checksum=c->>'subject_checksum'
                AND w.work_id=NEW.work_id AND w.execution_run_id=(c->>'run_id')::uuid
                AND d.checksum=NEW.delivery_checksum AND w.private_cancel_revision=0
                AND v.validator_selection_checksum=c->>'validator_selection_checksum'
                AND v.evidence_id=(c->>'evidence_id')::uuid AND e.checksum=c->>'evidence_checksum'
                AND to_jsonb(v.succeeded)=c->'checks_succeeded'
                AND c->'errors'=component_review_diagnostic_messages(e.evidence_bytes::jsonb->'report'->'aggregation'->'errors')
                AND c->'queue_bindings'=(SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'queue_id',b.queue_id,'checksum',b.checksum) ORDER BY ids.ordinal),'[]'::jsonb)
                    FROM reborn_component_review_queue_requests q
                    CROSS JOIN LATERAL unnest(q.queue_ids) WITH ORDINALITY ids(id,ordinal)
                    JOIN reborn_component_review_queue_bindings b ON b.queue_id=ids.id AND b.submission_id=q.submission_id
                    WHERE q.submission_id=r.submission_id))) IS NOT TRUE THEN
        RAISE EXCEPTION 'review confirmation differs from delivered original observations' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;

-- A distinct immutable consumption receipt. Original structural confirmations
-- and every historical FK keep their exact previous meaning and UUIDs.
CREATE TABLE reborn_component_review_phase_confirmations (
    submission_id UUID NOT NULL,
    phase TEXT NOT NULL CHECK(phase='q1'),
    work_id UUID NOT NULL UNIQUE,
    delivery_checksum BYTEA NOT NULL CHECK(octet_length(delivery_checksum)=32),
    confirmation_bytes TEXT NOT NULL CHECK(confirmation_bytes IS JSON OBJECT WITH UNIQUE KEYS),
    checksum BYTEA NOT NULL CHECK(checksum=sha256(convert_to(confirmation_bytes,'UTF8'))),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY(submission_id,phase),
    FOREIGN KEY(submission_id,phase) REFERENCES reborn_component_review_phase_qualifications(submission_id,phase),
    FOREIGN KEY(work_id,delivery_checksum) REFERENCES brassclaw_monty_private_deliveries(work_id,checksum)
);
CREATE FUNCTION verify_catalogue_phase_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE c jsonb:=NEW.confirmation_bytes::jsonb;
BEGIN
    IF (c ?& ARRAY['format','scope','submission_id','subject_checksum','phase','work_id','run_id',
        'delivery_checksum','phase_selection_checksum','qualification_checksum','validator_selection_checksum',
        'evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'complete','q1_qualified','human_q2','activation']
        AND c-ARRAY['format','scope','submission_id','subject_checksum','phase','work_id','run_id',
        'delivery_checksum','phase_selection_checksum','qualification_checksum','validator_selection_checksum',
        'evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'complete','q1_qualified','human_q2','activation']='{}'::jsonb
        AND c->>'format'='component-review-phase-confirmation/1' AND c->>'scope'='qualified-catalogue-q1'
        AND c->>'phase'=NEW.phase AND (c->>'submission_id')::uuid=NEW.submission_id
        AND (c->>'work_id')::uuid=NEW.work_id AND c->'complete'='true'::jsonb
        AND c->'human_q2'='false'::jsonb AND c->'activation'='false'::jsonb
        AND c->'q1_qualified'=c->'checks_succeeded'
        AND c->'delivery_checksum'=(SELECT jsonb_agg(get_byte(NEW.delivery_checksum,n) ORDER BY n) FROM generate_series(0,31)n)
        AND EXISTS(SELECT 1 FROM reborn_component_review_submissions s
            JOIN reborn_component_review_phase_qualifications p USING(submission_id)
            JOIN reborn_component_validator_selections v USING(submission_id,phase)
            JOIN brassclaw_turns w ON w.validator_submission_id=s.submission_id
            JOIN brassclaw_monty_private_deliveries d ON d.work_id=w.work_id
            JOIN reborn_validator_q1_runs r ON r.submission_id=s.submission_id AND r.review_phase='q1'
            JOIN reborn_component_review_evidence e ON e.evidence_id=r.evidence_id
            JOIN brassclaw_monty_private_terminals t ON t.work_id=w.work_id AND t.checksum=d.terminal_checksum
            WHERE s.submission_id=NEW.submission_id AND p.phase=NEW.phase
                AND s.checksum=c->>'subject_checksum' AND s.subject_bytes::jsonb->'candidate'->>'class_code'='23'
                AND p.checksum=c->>'qualification_checksum'
                AND v.checksum=c->>'phase_selection_checksum'
                AND w.private_request_bytes::jsonb->'original'->>'purpose'='validator_phase/1'
                AND w.private_request_bytes::jsonb->'original'->>'phase'=NEW.phase
                AND w.private_request_bytes::jsonb->'original'->'selection_checksum'=private_work_sha256_array(convert_to(v.selection_bytes,'UTF8'))
                AND w.private_request_bytes::jsonb->'original'->'qualification_checksum'=private_work_sha256_array(convert_to(p.binding_bytes,'UTF8'))
                AND w.work_id=NEW.work_id AND w.execution_run_id=(c->>'run_id')::uuid
                AND w.work_id=private_validator_phase_work_id(s.submission_id,NEW.phase,decode(p.checksum,'hex'))
                AND w.private_cancel_revision=0 AND d.checksum=NEW.delivery_checksum
                AND r.validator_selection_checksum=c->>'validator_selection_checksum'
                AND r.validator_selection_checksum=encode(sha256(convert_to(v.selection_bytes::jsonb->>'validator_selection_bytes','UTF8')),'hex')
                AND r.evidence_id=(c->>'evidence_id')::uuid AND e.checksum=c->>'evidence_checksum'
                AND e.evidence_bytes::jsonb->>'submission_id'=s.submission_id::text
                AND e.evidence_bytes::jsonb->>'subject_checksum'=s.checksum
                AND e.evidence_bytes::jsonb->>'task_handle'=r.task_handle::text
                AND e.evidence_bytes::jsonb->'report'->>'task_handle'=r.task_handle::text
                AND t.terminal_bytes::jsonb->'completion'->'accounting'->>'task'=r.task_handle::text
                AND to_jsonb(r.succeeded)=c->'checks_succeeded'
                AND to_jsonb(r.succeeded)=e.evidence_bytes::jsonb->'report'->'aggregation'->'pass'
                AND c->'errors'=component_review_diagnostic_messages(e.evidence_bytes::jsonb->'report'->'aggregation'->'errors')
                AND (r.succeeded=(jsonb_array_length(c->'errors')=0))
                AND c->'queue_bindings'=(SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'queue_id',b.queue_id,'checksum',b.checksum) ORDER BY ids.ordinal),'[]'::jsonb)
                    FROM reborn_component_review_queue_requests q
                    CROSS JOIN LATERAL unnest(q.queue_ids) WITH ORDINALITY ids(id,ordinal)
                    JOIN reborn_component_review_queue_bindings b ON b.queue_id=ids.id AND b.submission_id=q.submission_id
                    WHERE q.submission_id=s.submission_id AND cardinality(q.queue_ids)=1))) IS NOT TRUE THEN
        RAISE EXCEPTION 'qualified Catalogue Q1 differs from its native delivered original' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER catalogue_phase_confirmation_original BEFORE INSERT ON reborn_component_review_phase_confirmations
    FOR EACH ROW EXECUTE FUNCTION verify_catalogue_phase_confirmation();
CREATE TRIGGER catalogue_phase_confirmations_immutable BEFORE UPDATE OR DELETE ON reborn_component_review_phase_confirmations
    FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER catalogue_phase_confirmations_no_truncate BEFORE TRUNCATE ON reborn_component_review_phase_confirmations
    FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();

-- This metadata phase does not extend the older authored pure approval
-- contract. Its writer and SQL consumer remain explicitly original-only.
CREATE OR REPLACE FUNCTION verify_pure_approval_q1_run() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.validation_mode='system_seed' THEN RETURN NEW; END IF;
    IF NOT EXISTS(SELECT 1 FROM reborn_validator_q1_runs
        WHERE evidence_id=NEW.q1_ref AND succeeded=TRUE AND review_phase='original') THEN
        RAISE EXCEPTION 'authored pure-component approval q1_ref must reference a succeeded validator run'
            USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
