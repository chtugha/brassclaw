BEGIN; SET LOCAL lock_timeout='25ms'; SET LOCAL statement_timeout='1000ms'; LOCK TABLE reborn_component_review_queue_bindings,brassclaw_monty_private_preparations IN ACCESS EXCLUSIVE MODE; DO $$BEGIN IF EXISTS(SELECT 1 FROM reborn_component_review_queue_bindings) OR EXISTS(SELECT 1 FROM brassclaw_monty_private_preparations) THEN RAISE EXCEPTION 'diagnostic function window missed'; END IF; END$$;
DO $guard$ BEGIN IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='verify_original_queue_binding()'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='e00f8896253e660ad9fc2c1aaba77c1cb00849bcc1444165f3c6aa3f9377aa92' AND provolatile='v' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'diagnostic function differs'; END IF; END $guard$;
CREATE OR REPLACE FUNCTION verify_original_queue_binding() RETURNS trigger LANGUAGE plpgsql AS $pr3func$
DECLARE measured_at timestamptz:=clock_timestamp(); b jsonb := NEW.binding_bytes::jsonb; s reborn_component_review_submissions%ROWTYPE;
 q reborn_validation_queue%ROWTYPE; r reborn_component_revisions%ROWTYPE;
 ref jsonb; partner jsonb; base jsonb; document jsonb; current_bytes text; expected jsonb; table_name text;
BEGIN
    RAISE LOG 'pr3-profile queue/parse: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     IF (b->>'format'='component-review-queue-binding/1' AND (b->>'queue_id')::uuid=NEW.queue_id
   AND (b->>'submission_id')::uuid=NEW.submission_id AND (b->'candidate'->>'uuid')::uuid=NEW.component_id) IS NOT TRUE THEN
   RAISE EXCEPTION 'invalid original review binding' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 IF b->>'subject_checksum' IS DISTINCT FROM s.checksum THEN RAISE EXCEPTION 'binding subject mismatch' USING ERRCODE='23514'; END IF;
 ref := s.subject_bytes::jsonb->'candidate'; base := s.subject_bytes::jsonb->'base';
 IF (ref->>'uuid')::uuid<>NEW.component_id THEN
   partner := s.subject_bytes::jsonb->'function_partner';
   IF partner->>'role' IS DISTINCT FROM 'changed' THEN RAISE EXCEPTION 'binding is not a changed root' USING ERRCODE='23514'; END IF;
   ref := partner->'candidate'; base := partner->'base';
 END IF;
 IF b->'candidate' IS DISTINCT FROM ref OR b->'base' IS DISTINCT FROM base THEN
   RAISE EXCEPTION 'binding root or base mismatch' USING ERRCODE='23514';
 END IF;
    RAISE LOG 'pr3-profile queue/subject: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     SELECT * INTO STRICT r FROM reborn_component_revisions WHERE component_id=NEW.component_id
   AND version=(ref->>'version')::bigint AND class_code=(ref->>'class_code')::smallint AND checksum=ref->>'checksum';
 document := r.revision_bytes::jsonb->'document';
 IF review_queue_agrees(r.class_code,document,(b->>'reviewed_bytes')::jsonb) IS NOT TRUE THEN
   RAISE EXCEPTION 'candidate differs from complete queued projection' USING ERRCODE='23514';
 END IF;
    RAISE LOG 'pr3-profile queue/retained_agreement: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     SELECT * INTO STRICT q FROM reborn_validation_queue WHERE id=NEW.queue_id FOR UPDATE;
 IF q.component_id<>NEW.component_id OR q.component_class<>r.class_code OR q.state<>1
   OR NOT q.original_binding_required OR q.q1_component_bytes IS NOT NULL
   OR b->>'queue_bytes' IS DISTINCT FROM review_queue_bytes(q) THEN
   RAISE EXCEPTION 'queue cannot accept an original binding' USING ERRCODE='23514';
 END IF;
    RAISE LOG 'pr3-profile queue/queue_row: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     table_name := review_queue_table(q.component_class);
 IF table_name IS NULL THEN RAISE EXCEPTION 'unsupported queue class' USING ERRCODE='23514'; END IF;
 EXECUTE format('SELECT review_component_bytes(to_jsonb(c)) FROM %I c WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5 AND class_code=$6 FOR UPDATE',table_name)
 INTO STRICT current_bytes USING q.component_id,q.tenant_id,q.user_id,q.agent_id,q.project_id,q.component_class;
    RAISE LOG 'pr3-profile queue/current_row: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     expected := review_queue_proposed(q.component_class,current_bytes::jsonb,q.proposed_payload);
 IF base='null'::jsonb THEN
   IF q.proposed_payload IS NOT NULL THEN RAISE EXCEPTION 'new review cannot borrow an upgrade base' USING ERRCODE='23514'; END IF;
 ELSE
   SELECT revision_bytes::jsonb->'document' INTO STRICT document FROM reborn_component_revisions
     WHERE component_id=NEW.component_id AND version=(base->>'version')::bigint
       AND class_code=(base->>'class_code')::smallint AND checksum=base->>'checksum';
   IF review_queue_agrees(q.component_class,document,current_bytes::jsonb) IS NOT TRUE THEN
     RAISE EXCEPTION 'original base differs from live comparison' USING ERRCODE='23514';
   END IF;
 END IF;
    RAISE LOG 'pr3-profile queue/expected_base: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
     IF b->>'component_bytes' IS DISTINCT FROM current_bytes OR (b->>'reviewed_bytes')::jsonb IS DISTINCT FROM expected THEN
   RAISE EXCEPTION 'queued candidate changed' USING ERRCODE='23514';
 END IF;
 RAISE LOG 'pr3-profile queue/end: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
    RETURN NEW;
END $pr3func$;
DO $guard$ BEGIN IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='verify_private_preparation_original()'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='b8cdf5899d17f5ad50ca341a94850c33f7bb744ad98e7a7863f6de0d6617693e' AND provolatile='v' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'diagnostic function differs'; END IF; END $guard$;
CREATE OR REPLACE FUNCTION verify_private_preparation_original() RETURNS trigger LANGUAGE plpgsql AS $pr3func$
DECLARE measured_at timestamptz:=clock_timestamp(); envelope jsonb:=NEW.definition_bytes::jsonb; work brassclaw_turns%ROWTYPE; capture jsonb;
BEGIN
    RAISE LOG 'pr3-profile private/parse: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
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
    RAISE LOG 'pr3-profile private/work_context: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
        IF work.private_request_bytes::jsonb->'original_preparation_checksum'<>'null'::jsonb
        AND work.private_request_bytes::jsonb->'original_preparation_checksum' IS DISTINCT FROM
            (SELECT jsonb_agg(get_byte(decode(envelope->>'preparation_checksum','hex'),n) ORDER BY n) FROM generate_series(0,31)n) THEN
        RAISE EXCEPTION 'private preparation cannot replace captured limits/revision' USING ERRCODE='23514';
    END IF;
    IF work.private_request_bytes::jsonb->'original_workflow_checksum'<>'null'::jsonb
        AND work.private_request_bytes::jsonb->'original_workflow_checksum' IS DISTINCT FROM envelope->'workflow_checksum' THEN
        RAISE EXCEPTION 'private preparation cannot replace a captured workflow' USING ERRCODE='23514';
    END IF;
    RAISE LOG 'pr3-profile private/captured_limits: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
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
    RAISE LOG 'pr3-profile private/root: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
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
            AND ((capture->>'format'='validator-input-capture/2'
                AND capture-ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                    'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                    'preparation_bytes','preparation_checksum','worker_checksum','phase']='{}'::jsonb)
                OR (capture->>'format'='validator-input-capture/3' AND capture ? 'original_pure_inputs'
                AND capture-ARRAY['format','submission_id','subject_checksum','validator_selection_bytes',
                    'validator_selection_checksum','validator_bytes','validator_checksum','input_bytes','input_checksum',
                    'preparation_bytes','preparation_checksum','worker_checksum','phase','original_pure_inputs']='{}'::jsonb))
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
                    AND ((capture->>'format'='validator-input-capture/2'
                        AND s.subject_bytes::jsonb->'candidate'->>'class_code'='23'
                        AND p.binding_bytes::jsonb->>'format'='catalogue-q1-preparation-binding/1')
                    OR (capture->>'format'='validator-input-capture/3'
                        AND s.subject_bytes::jsonb->'candidate'->>'class_code'='22'
                        AND p.binding_bytes::jsonb->>'format'='pure-q1-preparation-binding/1'
                        AND capture->'original_pure_inputs'=p.binding_bytes::jsonb->'original_pure_inputs'))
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
    RAISE LOG 'pr3-profile private/end: % ms',1000*extract(epoch FROM clock_timestamp()-measured_at); measured_at:=clock_timestamp();
    RETURN NEW;
END $pr3func$;
COMMIT;