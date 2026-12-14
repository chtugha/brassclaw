LOCK TABLE brassclaw_monty_private_preparations IN ACCESS EXCLUSIVE MODE;
DO $guard$ BEGIN
 IF EXISTS(SELECT 1 FROM brassclaw_monty_private_preparations) THEN RAISE EXCEPTION 'original preparation window missed';END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='verify_private_preparation_original()'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='5f535ac9853e7fb54f921d7b2ce9a22c2ffe2c3925b13e9318153d2f824a3142' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'R1078 original guard differs';END IF;
 IF (SELECT count(*) FROM pg_constraint WHERE conrelid='brassclaw_monty_private_preparations'::regclass AND conname='private_definition_envelope' AND convalidated AND contype='c' AND pg_get_constraintdef(oid) LIKE '%private_work_definition_envelope_valid(definition_bytes, work_id)%')<>1 THEN RAISE EXCEPTION 'private field constraint differs'; END IF;
END $guard$;
CREATE OR REPLACE FUNCTION pr3_old_private_preparation_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE envelope jsonb:=NEW.definition_bytes::jsonb; work brassclaw_turns%ROWTYPE; capture jsonb; capture_original json;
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
        AND (CASE envelope->'domain'->>'purpose'
            WHEN 'validator_structural/2' THEN 'validator_structural'
            ELSE envelope->'domain'->>'purpose' END)
            =(work.private_request_bytes::jsonb->'original'->>'purpose')) IS NOT TRUE THEN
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
        IF envelope->'domain'->>'purpose'='validator_structural/2' THEN
            -- json preserves the exact original lexical bytes. jsonb's text
            -- rendering changes key order/whitespace and must never be hashed
            -- as though it were the captured document.
            capture_original := NEW.definition_bytes::json->'domain'->'capture';
            IF ((envelope->'domain') ?& ARRAY['purpose','capture','capture_checksum']
                AND (envelope->'domain')-ARRAY['purpose','capture','capture_checksum']='{}'::jsonb
                AND jsonb_typeof(envelope->'domain'->'capture')='object'
                AND envelope->'domain'->'capture_checksum'=
                    private_work_sha256_array(convert_to(capture_original::text,'UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
            capture := envelope->'domain'->'capture';
        ELSE
            IF (envelope->'domain' ?& ARRAY['purpose','capture_bytes','capture_checksum']
                AND (envelope->'domain')-'purpose'-'capture_bytes'-'capture_checksum'='{}'::jsonb
                AND envelope->'domain'->'capture_checksum'=
                    private_work_sha256_array(convert_to(envelope->'domain'->>'capture_bytes','UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
            capture:=(envelope->'domain'->>'capture_bytes')::jsonb;
        END IF;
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

-- Retain the complete original structural input document without a second
-- string-escaping layer. /1 captures and phase /1-/3 documents keep their exact
-- bytes and guards. This changes neither admission/qualification nor policy.
-- The whole definition byte SHA, original-size CHECK, immutable rows and all
-- Work/subject/selection/root/worker/input bindings remain mandatory.
CREATE OR REPLACE FUNCTION verify_private_preparation_original() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE measure_start timestamptz:=clock_timestamp(); envelope jsonb:=NEW.definition_bytes::jsonb; work brassclaw_turns%ROWTYPE; capture jsonb; capture_original json; domain jsonb; input_text text; validator_text text;
BEGIN
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=parse bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
    -- Each extraction of the large jsonb domain copies its complete value.
    -- Retain the same immutable value once; every native predicate stays.
    domain := envelope->'domain';
    SELECT * INTO STRICT work FROM brassclaw_turns WHERE work_id=NEW.work_id FOR UPDATE;
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=work_read bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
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
        AND (CASE domain->>'purpose'
            WHEN 'validator_structural/2' THEN 'validator_structural'
            ELSE domain->>'purpose' END)
            =(work.private_request_bytes::jsonb->'original'->>'purpose')) IS NOT TRUE THEN
        RAISE EXCEPTION 'private preparation must retain its original Work' USING ERRCODE='23514';
    END IF;
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=common bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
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
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=root bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
    IF work.original_pure_case_id IS NOT NULL THEN
        IF (domain ?& ARRAY['purpose','case_id','case_checksum']
            AND (domain)-ARRAY['purpose','case_id','case_checksum']='{}'::jsonb
            AND (domain->>'case_id')::uuid=work.original_pure_case_id
            AND EXISTS(SELECT 1 FROM reborn_original_pure_cases c WHERE c.case_id=work.original_pure_case_id
                AND domain->'case_checksum'=
                    (SELECT jsonb_agg(get_byte(c.checksum,n) ORDER BY n) FROM generate_series(0,31)n)
                AND envelope->'worker_checksum'=c.case_bytes::jsonb->'worker_checksum'
                AND envelope->'input_checksum'=
                    private_work_sha256_array(convert_to('{}','UTF8')))) IS NOT TRUE THEN
            RAISE EXCEPTION 'private original Pure case preparation mismatch' USING ERRCODE='23514';
        END IF;
    ELSIF work.prefix_job_id IS NOT NULL THEN
        IF ((domain)-'purpose'-'job_id'='{}'::jsonb
            AND (domain->>'job_id')::uuid=work.prefix_job_id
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
        IF ((domain) ?& ARRAY['purpose','capture_bytes','capture_checksum']
            AND (domain)-ARRAY['purpose','capture_bytes','capture_checksum']='{}'::jsonb
            AND domain->'capture_checksum'=
                private_work_sha256_array(convert_to(domain->>'capture_bytes','UTF8'))
            AND (domain->>'capture_bytes') IS JSON OBJECT WITH UNIQUE KEYS) IS NOT TRUE THEN
            RAISE EXCEPTION 'qualified phase input capture differs' USING ERRCODE='23514';
        END IF;
        capture:=(domain->>'capture_bytes')::jsonb;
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
        IF domain->>'purpose'='validator_structural/2' THEN
            -- json preserves the exact original lexical bytes. jsonb's text
            -- rendering changes key order/whitespace and must never be hashed
            -- as though it were the captured document.
            capture_original := NEW.definition_bytes::json->'domain'->'capture';
            IF ((domain) ?& ARRAY['purpose','capture','capture_checksum']
                AND (domain)-ARRAY['purpose','capture','capture_checksum']='{}'::jsonb
                AND jsonb_typeof(domain->'capture')='object'
                AND domain->'capture_checksum'=
                    private_work_sha256_array(convert_to(capture_original::text,'UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
            capture := domain->'capture';
        ELSE
            IF (domain ?& ARRAY['purpose','capture_bytes','capture_checksum']
                AND (domain)-'purpose'-'capture_bytes'-'capture_checksum'='{}'::jsonb
                AND domain->'capture_checksum'=
                    private_work_sha256_array(convert_to(domain->>'capture_bytes','UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
            capture:=(domain->>'capture_bytes')::jsonb;
        END IF;
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=capture bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
        input_text := capture->>'input_bytes';
        validator_text := capture->>'validator_bytes';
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
            AND capture->>'validator_checksum'=encode(sha256(convert_to(validator_text,'UTF8')),'hex')
            AND capture->>'input_checksum'=encode(sha256(convert_to(input_text,'UTF8')),'hex')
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
                    AND validator_text=v.selection_bytes::jsonb->>'validator_selection_bytes')) IS NOT TRUE THEN
            RAISE EXCEPTION 'private validator capture differs from its domain originals' USING ERRCODE='23514';
        END IF;
    END IF;
    IF octet_length(NEW.definition_bytes)>1000000 THEN RAISE LOG 'pr3-guard-time: stage=validated bytes=% elapsed_ms=%',octet_length(NEW.definition_bytes),extract(epoch FROM clock_timestamp()-measure_start)*1000; END IF;
    RETURN NEW;
END $$;

-- Differential probes have no claim/effect authority and never replace the real
-- Work row. The real INSERT retains all FK/checksum/immutability constraints.
CREATE TABLE pr3_old_private_probe AS TABLE brassclaw_monty_private_preparations WITH NO DATA;
CREATE TABLE pr3_new_private_probe AS TABLE brassclaw_monty_private_preparations WITH NO DATA;
ALTER TABLE pr3_old_private_probe ALTER COLUMN work_id SET NOT NULL,ALTER COLUMN definition_bytes SET NOT NULL,ALTER COLUMN checksum SET NOT NULL;
ALTER TABLE pr3_new_private_probe ALTER COLUMN work_id SET NOT NULL,ALTER COLUMN definition_bytes SET NOT NULL,ALTER COLUMN checksum SET NOT NULL;
ALTER TABLE pr3_old_private_probe ADD CHECK(checksum=sha256(convert_to(definition_bytes,'UTF8'))),ADD CHECK(private_work_definition_envelope_valid(definition_bytes,work_id) IS TRUE);
ALTER TABLE pr3_new_private_probe ADD CHECK(checksum=sha256(convert_to(definition_bytes,'UTF8'))),ADD CHECK(private_work_definition_envelope_valid(definition_bytes,work_id) IS TRUE);
CREATE TRIGGER pr3_old_private BEFORE INSERT ON pr3_old_private_probe FOR EACH ROW EXECUTE FUNCTION pr3_old_private_preparation_guard();
CREATE TRIGGER pr3_new_private BEFORE INSERT ON pr3_new_private_probe FOR EACH ROW EXECUTE FUNCTION verify_private_preparation_original();
CREATE TABLE pr3_private_guard_comparisons(checked integer NOT NULL);
CREATE FUNCTION pr3_compare_private_guards() RETURNS trigger LANGUAGE plpgsql AS $audit$
DECLARE b jsonb; item record; old_ok boolean;new_ok boolean;old_state text;new_state text;checked integer:=0;digest bytea;
BEGIN
 IF octet_length(NEW.definition_bytes)>1000000 THEN RETURN NEW;END IF;
 b:=NEW.definition_bytes::jsonb;
 FOR item IN
 SELECT 'original' AS label,NEW.definition_bytes AS bytes
 UNION ALL SELECT 'invalid','{' UNION ALL SELECT 'sql-null',NULL::text
 UNION ALL SELECT 'null','null' UNION ALL SELECT 'array','[]'
 UNION ALL SELECT 'number','1' UNION ALL SELECT 'string','"text"'
 UNION ALL SELECT 'missing-'||k,(b-k)::text FROM unnest(ARRAY['format','work_id','run_id','request_checksum','preparation_bytes','preparation_checksum','worker_checksum','root_revision_bytes','root_revision_version','workflow_checksum','input_checksum','domain','root_preparation_bytes','root_preparation_checksum']) k
 UNION ALL SELECT 'null-'||k,jsonb_set(b,ARRAY[k],'null'::jsonb)::text FROM unnest(ARRAY['format','work_id','run_id','request_checksum','preparation_bytes','preparation_checksum','worker_checksum','root_revision_bytes','root_revision_version','workflow_checksum','input_checksum','domain','root_preparation_bytes','root_preparation_checksum']) k
 UNION ALL SELECT 'work-malformed',jsonb_set(b,'{work_id}','"bad"'::jsonb)::text
 UNION ALL SELECT 'work-changed',jsonb_set(b,'{work_id}','"00112233-4455-6677-8899-aabbccddeeff"'::jsonb)::text
 UNION ALL SELECT 'domain-string',jsonb_set(b,'{domain}','"text"'::jsonb)::text
 UNION ALL SELECT 'domain-purpose',jsonb_set(b,'{domain,purpose}','"other"'::jsonb)::text
 UNION ALL SELECT 'capture-invalid',jsonb_set(b,'{domain,capture_bytes}','"{"'::jsonb)::text
 UNION ALL SELECT 'preparation-invalid',jsonb_set(b,'{preparation_bytes}','"{"'::jsonb)::text
 UNION ALL SELECT 'root-invalid',jsonb_set(b,'{root_revision_bytes}','"{"'::jsonb)::text
 UNION ALL SELECT 'unknown-field',(b||'{"unknown_field":true}'::jsonb)::text
 UNION ALL SELECT 'checksum-changed',NEW.definition_bytes
 LOOP
  old_ok:=false;new_ok:=false;old_state:=NULL;new_state:=NULL;
  digest:=CASE WHEN item.label='checksum-changed' THEN decode(repeat('00',32),'hex') ELSE sha256(convert_to(item.bytes,'UTF8')) END;
  BEGIN INSERT INTO pr3_old_private_probe VALUES(NEW.work_id,item.bytes,digest);old_ok:=true;DELETE FROM pr3_old_private_probe;EXCEPTION WHEN OTHERS THEN old_state:=SQLSTATE;END;
  BEGIN INSERT INTO pr3_new_private_probe VALUES(NEW.work_id,item.bytes,digest);new_ok:=true;DELETE FROM pr3_new_private_probe;EXCEPTION WHEN OTHERS THEN new_state:=SQLSTATE;END;
  IF old_ok IS DISTINCT FROM new_ok OR old_state IS DISTINCT FROM new_state THEN RAISE EXCEPTION 'native private guard differs: % old % new %',item.label,old_state,new_state;END IF;
  IF item.label='original' AND NOT old_ok THEN RAISE EXCEPTION 'actual old private original refused';END IF;
  checked:=checked+1;
 END LOOP;
 IF checked<>44 THEN RAISE EXCEPTION 'private native guard inventory differs: %',checked;END IF;
 INSERT INTO pr3_private_guard_comparisons VALUES(checked);
 RAISE LOG 'pr3-private-parity: % full native result/error pairs agree',checked;
 RETURN NEW;
END $audit$;
CREATE TRIGGER pr3_private_guard_differential AFTER INSERT ON brassclaw_monty_private_preparations FOR EACH ROW EXECUTE FUNCTION pr3_compare_private_guards();
