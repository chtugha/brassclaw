-- Reuse the complete structural capture once inside the existing native guard.
-- No stored bytes, formats, hashes, predicates, trigger identities or budgets
-- change. Historical /1 and other phase/Pure/Prefix domains keep their guards.
CREATE OR REPLACE FUNCTION verify_private_preparation_original() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE envelope jsonb:=NEW.definition_bytes::jsonb; work brassclaw_turns%ROWTYPE; capture jsonb; capture_original json; domain jsonb; input_text text; validator_text text; worker_hex text; input_hex text; validator_hex text;
BEGIN
    -- Each extraction of the large jsonb domain copies its complete value.
    -- Retain the same immutable value once; every native predicate stays.
    domain := envelope->'domain';
    -- The complete original domain remains above. Other envelope predicates
    -- inspect only its key, never its value; avoid copying that large value
    -- through every subsequent metadata expression. Missing/scalar envelopes
    -- retain their original native rejection path.
    IF jsonb_typeof(envelope)='object' AND envelope ? 'domain' THEN
        envelope := jsonb_set(envelope,'{domain}','null'::jsonb,false);
    END IF;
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
        AND (CASE domain->>'purpose'
            WHEN 'validator_structural/2' THEN 'validator_structural'
            ELSE domain->>'purpose' END)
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
            capture_original := NEW.definition_bytes::json#>'{domain,capture}';
            capture := domain->'capture';
            -- The full original was retained above. Following domain checks
            -- use only its keys, purpose and checksum, never the large capture
            -- value. As for the envelope/input metadata, avoid carrying that
            -- value through every subsequent metadata expression.
            IF jsonb_typeof(domain)='object' AND domain ? 'capture' THEN
                domain := jsonb_set(domain,'{capture}','null'::jsonb,false);
            END IF;
            IF ((domain) ?& ARRAY['purpose','capture','capture_checksum']
                AND (domain)-ARRAY['purpose','capture','capture_checksum']='{}'::jsonb
                AND jsonb_typeof(capture)='object'
                AND domain->'capture_checksum'=
                    private_work_sha256_array(convert_to(capture_original::text,'UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
        ELSE
            IF (domain ?& ARRAY['purpose','capture_bytes','capture_checksum']
                AND (domain)-'purpose'-'capture_bytes'-'capture_checksum'='{}'::jsonb
                AND domain->'capture_checksum'=
                    private_work_sha256_array(convert_to(domain->>'capture_bytes','UTF8'))) IS NOT TRUE THEN
                RAISE EXCEPTION 'private validator input capture mismatch' USING ERRCODE='23514';
            END IF;
            capture:=(domain->>'capture_bytes')::jsonb;
        END IF;
        input_text := capture->>'input_bytes';
        validator_text := capture->>'validator_bytes';
        -- Input predicates below use the complete original input_text. Keep
        -- its key for exact field validation without carrying that large value
        -- through every subsequent metadata/checksum expression.
        IF jsonb_typeof(capture)='object' AND capture ? 'input_bytes' THEN
            capture := jsonb_set(capture,'{input_bytes}','null'::jsonb,false);
        END IF;
        worker_hex := capture->>'worker_checksum';
        input_hex := capture->>'input_checksum';
        validator_hex := capture->>'validator_checksum';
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
                (SELECT jsonb_agg(get_byte(decode(worker_hex,'hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND capture->>'validator_checksum'=encode(sha256(convert_to(validator_text,'UTF8')),'hex')
            AND capture->>'input_checksum'=encode(sha256(convert_to(input_text,'UTF8')),'hex')
            AND envelope->'workflow_checksum'=
                (SELECT jsonb_agg(get_byte(decode(validator_hex,'hex'),n) ORDER BY n) FROM generate_series(0,31)n)
            AND envelope->'input_checksum'=
                (SELECT jsonb_agg(get_byte(decode(input_hex,'hex'),n) ORDER BY n) FROM generate_series(0,31)n)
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
    RETURN NEW;
END $$;
