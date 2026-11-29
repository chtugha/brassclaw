-- Retain subsequent passive preparation without rewriting original bytes,
-- source meaning, immutable work identities or exact Pure Case foreign keys.
ALTER TABLE reborn_component_validator_selections
    ADD COLUMN phase TEXT NOT NULL DEFAULT 'original',
    DROP CONSTRAINT reborn_component_validator_selections_pkey,
    ADD PRIMARY KEY(submission_id,phase),
    DROP CONSTRAINT validator_preparation_version_scope;

ALTER TABLE reborn_component_validator_selections
ADD CONSTRAINT validator_preparation_version_scope CHECK ((
    (phase='original'
        AND NOT (selection_bytes::jsonb ?| ARRAY['phase','preparation_bytes','preparation_checksum'])
        AND (
    (selection_bytes::jsonb->>'format'='component-validator-selection/1'
        AND selection_bytes::jsonb->>'scope'='preparation-only'
        AND NOT (selection_bytes::jsonb ? 'qualification'))
    OR
    (selection_bytes::jsonb->>'format'='component-validator-selection/2'
        AND selection_bytes::jsonb->>'scope'='qualified-pure-source-prerequisite'
        AND selection_bytes::jsonb->'candidate'->>'class_code'='22'
        AND jsonb_typeof(selection_bytes::jsonb->'qualification')='object'
        AND selection_bytes::jsonb->'qualification'->>'profile'='pure_source_structure'
        AND ((selection_bytes::jsonb->'qualification') - ARRAY['profile','workflow_proof','prerequisite_proofs','required_checks_checksum','worker_checksum','package_checksum'])='{}'::jsonb
        AND jsonb_typeof(selection_bytes::jsonb->'qualification'->'workflow_proof')='object'
        AND jsonb_typeof(selection_bytes::jsonb->'qualification'->'prerequisite_proofs')='array'
        AND jsonb_array_length(selection_bytes::jsonb->'qualification'->'prerequisite_proofs')>0
        AND selection_bytes::jsonb->'qualification'->>'required_checks_checksum' ~ '^[0-9a-f]{64}$'
        AND selection_bytes::jsonb->'qualification'->>'worker_checksum' ~ '^[0-9a-f]{64}$'
        AND selection_bytes::jsonb->'qualification'->>'package_checksum' ~ '^[0-9a-f]{64}$')
    OR
    (selection_bytes::jsonb->>'format'='component-validator-selection/3'
        AND selection_bytes::jsonb->>'scope'='qualified-function-source-prerequisite'
        AND selection_bytes::jsonb->'candidate'->>'class_code' IN ('1','2','3','22')
        AND jsonb_typeof(selection_bytes::jsonb->'qualification')='object'
        AND selection_bytes::jsonb->'qualification'->>'profile'='function_source_structure'
        AND ((selection_bytes::jsonb->'qualification') - ARRAY['profile','workflow_proof','prerequisite_proofs','required_checks_checksum','worker_checksum','package_checksum'])='{}'::jsonb
        AND jsonb_typeof(selection_bytes::jsonb->'qualification'->'workflow_proof')='object'
        AND jsonb_typeof(selection_bytes::jsonb->'qualification'->'prerequisite_proofs')='array'
        AND jsonb_array_length(selection_bytes::jsonb->'qualification'->'prerequisite_proofs')>0
        AND selection_bytes::jsonb->'qualification'->>'required_checks_checksum' ~ '^[0-9a-f]{64}$'
        AND selection_bytes::jsonb->'qualification'->>'worker_checksum' ~ '^[0-9a-f]{64}$'
        AND selection_bytes::jsonb->'qualification'->>'package_checksum' ~ '^[0-9a-f]{64}$')
    )) OR (
        phase='q1'
        AND selection_bytes::jsonb->>'format'='component-validator-selection/4'
        AND selection_bytes::jsonb->>'scope'='phase-preparation-only'
        AND selection_bytes::jsonb->>'phase'=phase
        AND (selection_bytes::jsonb - ARRAY['format','scope','phase','submission_id','subject_checksum',
            'candidate','validator_selection_bytes','validator_selection_checksum',
            'preparation_bytes','preparation_checksum'])='{}'::jsonb
        AND selection_bytes::jsonb ?& ARRAY['format','scope','phase','submission_id','subject_checksum',
            'candidate','validator_selection_bytes','validator_selection_checksum',
            'preparation_bytes','preparation_checksum']
        AND jsonb_typeof(selection_bytes::jsonb->'candidate')='object'
        AND jsonb_typeof(selection_bytes::jsonb->'validator_selection_bytes')='string'
        AND jsonb_typeof(selection_bytes::jsonb->'preparation_bytes')='string'
        AND selection_bytes::jsonb->>'validator_selection_checksum'=
            encode(sha256(convert_to(selection_bytes::jsonb->>'validator_selection_bytes','UTF8')),'hex')
        AND selection_bytes::jsonb->>'preparation_checksum'=
            encode(sha256(convert_to(selection_bytes::jsonb->>'preparation_bytes','UTF8')),'hex')
    )
) IS TRUE);

-- Explicit successor of V213. Legacy private Work must never borrow a phase
-- selection even if a caller supplies its otherwise exact capture checksum.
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
                    (SELECT jsonb_agg(get_byte(sha256(convert_to('{}','UTF8')),n) ORDER BY n) FROM generate_series(0,31)n))) IS NOT TRUE THEN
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
    ELSE
        IF (envelope->'domain' ?& ARRAY['purpose','capture_bytes','capture_checksum']
            AND (envelope->'domain')-'purpose'-'capture_bytes'-'capture_checksum'='{}'::jsonb
            AND envelope->'domain'->'capture_checksum'=
                (SELECT jsonb_agg(get_byte(sha256(convert_to(envelope->'domain'->>'capture_bytes','UTF8')),n) ORDER BY n)
                    FROM generate_series(0,31)n)) IS NOT TRUE THEN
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

-- Preserve V211 exact Source/Pure Case semantics and both referenced unique keys.
CREATE OR REPLACE FUNCTION verify_original_pure_case() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE c JSONB:=NEW.case_bytes::jsonb;
BEGIN
    IF (c ?& ARRAY['format','case_id','submission_id','subject_checksum','source_delivery',
            'source_confirmation','source_selection_checksum','worker_checksum','candidate','export','inputs','context']
        AND (c-ARRAY['format','case_id','submission_id','subject_checksum','source_delivery',
            'source_confirmation','source_selection_checksum','worker_checksum','candidate','export','inputs','context'])='{}'::jsonb
        AND c->>'format'='original-pure-case/1'
        AND (c->>'case_id')::uuid=NEW.case_id AND (c->>'submission_id')::uuid=NEW.submission_id
        AND c->>'subject_checksum'=NEW.subject_checksum AND c->'context'=NEW.execution_context
        AND c->>'source_selection_checksum'=NEW.source_selection_checksum
        AND c->'source_delivery'=jsonb_build_object('id',NEW.source_work_id,'checksum',encode(NEW.source_delivery_checksum,'hex'))
        AND c->'source_confirmation'=jsonb_build_object('id',NEW.submission_id,'checksum',encode(NEW.source_confirmation_checksum,'hex'))
        AND jsonb_typeof(c->'inputs')='object' AND jsonb_typeof(c->'export')='string' AND length(c->>'export')>0
        AND EXISTS(SELECT 1 FROM reborn_component_review_submissions s
            JOIN reborn_component_validator_selections v USING(submission_id)
            JOIN reborn_component_review_work_confirmations f USING(submission_id)
            JOIN brassclaw_turns w ON w.work_id=f.work_id AND w.validator_submission_id=s.submission_id
            JOIN brassclaw_monty_private_preparations p ON p.work_id=w.work_id AND p.checksum=w.private_definition_checksum
            WHERE s.submission_id=NEW.submission_id AND s.checksum=NEW.subject_checksum
                AND w.record_kind='private_work' AND w.status='settled' AND w.private_cancel_revision=0
                AND w.private_request_bytes::jsonb->'context'=NEW.execution_context
                AND v.phase='original' AND v.checksum=NEW.source_selection_checksum
                AND v.selection_bytes::jsonb->>'format'='component-validator-selection/2'
                AND v.selection_bytes::jsonb->>'scope'='qualified-pure-source-prerequisite'
                AND f.checksum=NEW.source_confirmation_checksum AND f.work_id=NEW.source_work_id
                AND f.delivery_checksum=NEW.source_delivery_checksum
                AND f.confirmation_bytes::jsonb->'checks_succeeded'='true'::jsonb
                AND f.confirmation_bytes::jsonb->'errors'='[]'::jsonb
                AND f.confirmation_bytes::jsonb->'q1_qualified'='false'::jsonb
                AND f.confirmation_bytes::jsonb->'human_q2'='false'::jsonb
                AND f.confirmation_bytes::jsonb->'activation'='false'::jsonb
                AND c->'worker_checksum'=p.definition_bytes::jsonb->'worker_checksum'
                AND c->'candidate'->>'class_code'='22'
                AND EXISTS(SELECT 1 FROM reborn_component_revisions r
                    WHERE r.component_id=s.component_id AND r.version=s.candidate_version
                        AND r.component_id=(c->'candidate'->>'uuid')::uuid
                        AND r.version=(c->'candidate'->>'version')::bigint AND r.class_code=22
                        AND c->'candidate'=jsonb_build_object('uuid',r.component_id,'class_code',r.class_code,
                            'version',r.version,'checksum',
                            (SELECT jsonb_agg(get_byte(decode(r.checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n))))) IS NOT TRUE THEN
        RAISE EXCEPTION 'original Pure case requires its exact positive Source prerequisite' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
