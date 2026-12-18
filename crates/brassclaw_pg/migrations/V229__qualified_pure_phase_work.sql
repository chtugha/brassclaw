-- Connected standalone Pure Q1. Historical Catalogue, Source and authored
-- approval contracts retain their original bytes and meaning. No approval or
-- activation is issued by these custody guards.
CREATE FUNCTION require_pure_phase_input_originals(submission UUID, refs JSONB) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE plan reborn_pure_behavior_plans%ROWTYPE; cases JSONB; expected JSONB;
BEGIN
 IF (refs ?& ARRAY['format','source_delivery','source_confirmation','plan','case_set','limits']
    AND refs-ARRAY['format','source_delivery','source_confirmation','plan','case_set','limits']='{}'::jsonb
    AND refs->>'format'='original-pure-checking-inputs/1'
    AND refs->'case_set' ?& ARRAY['bytes','checksum']
    AND (refs->'case_set')-ARRAY['bytes','checksum']='{}'::jsonb
    AND (refs->'case_set'->>'bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND refs->'case_set'->>'checksum'=encode(sha256(convert_to(refs->'case_set'->>'bytes','UTF8')),'hex')
    AND refs->'limits' ?& ARRAY['max_depth','max_nodes','max_bytes']
    AND (refs->'limits')-ARRAY['max_depth','max_nodes','max_bytes']='{}'::jsonb
    AND NOT EXISTS(SELECT 1 FROM jsonb_each(refs->'limits') l
        WHERE jsonb_typeof(l.value)<>'number' OR l.value::text !~ '^[1-9][0-9]*$')) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure phase input references malformed' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT plan FROM reborn_pure_behavior_plans WHERE submission_id=submission;
 cases:=(refs->'case_set'->>'bytes')::jsonb;
 IF (refs->'plan'=jsonb_build_object('id',plan.plan_id,'checksum',encode(plan.checksum,'hex'))
    AND refs->'limits'=jsonb_build_object(
        'max_depth',((plan.preparation_bytes::jsonb->>'execution_limits_bytes')::jsonb->'max_value_depth'),
        'max_nodes',((plan.preparation_bytes::jsonb->>'execution_limits_bytes')::jsonb->'max_value_nodes'),
        'max_bytes',((plan.preparation_bytes::jsonb->>'execution_limits_bytes')::jsonb->'max_value_bytes'))
    AND refs->'source_delivery'=jsonb_build_object('id',submission,'checksum',encode(plan.source_delivery_checksum,'hex'))
    AND refs->'source_confirmation'=jsonb_build_object('id',submission,'checksum',encode(plan.source_confirmation_checksum,'hex'))
    AND EXISTS(SELECT 1 FROM reborn_component_review_work_confirmations c
        JOIN brassclaw_monty_private_deliveries d ON d.work_id=c.work_id
        WHERE c.submission_id=submission AND c.checksum=plan.source_confirmation_checksum
        AND d.checksum=plan.source_delivery_checksum AND c.work_id=submission
        AND c.confirmation_bytes::jsonb->'checks_succeeded'='true'::jsonb
        AND c.confirmation_bytes::jsonb->'errors'='[]'::jsonb
        AND c.confirmation_bytes::jsonb->'q1_qualified'='false'::jsonb)
    AND cases ?& ARRAY['format','plan','source_delivery','source_confirmation','cases']
    AND cases-ARRAY['format','plan','source_delivery','source_confirmation','cases']='{}'::jsonb
    AND cases->>'format'='complete-original-pure-case-set/1'
    AND cases->'plan'=refs->'plan' AND cases->'source_delivery'=refs->'source_delivery'
    AND cases->'source_confirmation'=refs->'source_confirmation'
    AND jsonb_typeof(cases->'cases')='array') IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure phase Source or plan original differs' USING ERRCODE='23514';
 END IF;
 SELECT COALESCE(jsonb_agg(jsonb_build_object('id',pc.case_id,
        'original_checksum',encode(c.checksum,'hex'),'settlement_checksum',encode(s.checksum,'hex'))
        ORDER BY pc.export COLLATE "C",pc.ordinal),'[]'::jsonb)
    INTO expected FROM reborn_pure_behavior_plan_cases pc
    JOIN reborn_original_pure_cases c ON c.case_id=pc.case_id AND c.submission_id=submission
    JOIN reborn_original_pure_case_settlements s ON s.case_id=pc.case_id
    WHERE pc.plan_id=plan.plan_id AND pc.bound_inputs_bytes IS NOT NULL;
 IF (cases->'cases'=expected
    AND jsonb_array_length(expected)=(SELECT count(*) FROM reborn_pure_behavior_plan_cases pc
        WHERE pc.plan_id=plan.plan_id AND pc.bound_inputs_bytes IS NOT NULL)
    AND NOT EXISTS(SELECT 1 FROM reborn_pure_behavior_plan_cases pc
        JOIN reborn_original_pure_cases c ON c.case_id=pc.case_id
        WHERE pc.plan_id=plan.plan_id AND pc.bound_inputs_bytes IS NULL)) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure phase requires its complete actual Case settlements' USING ERRCODE='23514';
 END IF;
END $$;

CREATE FUNCTION verify_pure_q1_preparation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE b jsonb:=NEW.binding_bytes::jsonb; p jsonb; e jsonb;
 s reborn_component_review_submissions%ROWTYPE;
 v reborn_component_validator_selections%ROWTYPE;
 q reborn_validation_queue%ROWTYPE;
 original reborn_component_review_queue_bindings%ROWTYPE;
 profile reborn_component_review_evidence%ROWTYPE;
 component text; proof jsonb;
BEGIN
 IF (b ?& ARRAY['format','phase','submission_id','subject_checksum','selection_checksum',
        'preparation_checksum','profile','profile_bytes','queue_bindings','original_pure_inputs']
    AND b-ARRAY['format','phase','submission_id','subject_checksum','selection_checksum',
        'preparation_checksum','profile','profile_bytes','queue_bindings','original_pure_inputs']='{}'::jsonb
    AND b->>'format'='pure-q1-preparation-binding/1' AND b->>'phase'=NEW.phase
    AND (b->>'submission_id')::uuid=NEW.submission_id
    AND b->>'submission_id'=NEW.submission_id::text
    AND b->'profile' ?& ARRAY['id','checksum'] AND (b->'profile')-ARRAY['id','checksum']='{}'::jsonb
    AND (b->'profile'->>'id')::uuid=NEW.profile_id
    AND b->'profile'->>'id'=NEW.profile_id::text
    AND b->'profile'->>'checksum' ~ '^[0-9a-f]{64}$'
    AND jsonb_typeof(b->'profile_bytes')='string'
    AND (b->>'profile_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND jsonb_typeof(b->'queue_bindings')='array' AND jsonb_array_length(b->'queue_bindings')=1) IS NOT TRUE THEN
    RAISE EXCEPTION 'invalid Pure Q1 preparation binding' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 SELECT * INTO STRICT v FROM reborn_component_validator_selections
    WHERE submission_id=NEW.submission_id AND phase=NEW.phase;
 SELECT * INTO STRICT profile FROM reborn_component_review_evidence WHERE evidence_id=NEW.profile_id;
 p:=(b->>'profile_bytes')::jsonb;
 IF (s.subject_bytes::jsonb->'candidate'->>'class_code'='22'
    AND (s.subject_bytes::jsonb->'function_partner' IS NULL OR s.subject_bytes::jsonb->'function_partner'='null'::jsonb)
    AND b->>'subject_checksum'=s.checksum AND b->>'selection_checksum'=v.checksum
    AND v.selection_bytes IS JSON OBJECT WITH UNIQUE KEYS
    AND v.selection_bytes::jsonb->>'format'='component-validator-selection/4'
    AND v.selection_bytes::jsonb->>'scope'='phase-preparation-only'
    AND v.selection_bytes::jsonb->'candidate'=s.subject_bytes::jsonb->'candidate'
    AND b->>'preparation_checksum'=v.selection_bytes::jsonb->>'preparation_checksum'
    AND p ?& ARRAY['format','contract_bytes','contract_checksum','rules','validator_selection_checksum',
        'worker_checksum','application_checksum','support','checking_functions','literal_workflow',
        'original_workflow','literal_origin','original_origin']
    AND p-ARRAY['format','contract_bytes','contract_checksum','rules','validator_selection_checksum',
        'worker_checksum','application_checksum','support','checking_functions','literal_workflow',
        'original_workflow','literal_origin','original_origin']='{}'::jsonb
    AND p->>'format'='pure-q1-checking-profile/1'
    AND p->>'contract_checksum'='617a78d9ad1d641c77cce54ffbf4186e2572a0e58b5a1152cf177e6b3190f0f1'
    AND p->>'contract_checksum'=encode(sha256(convert_to(p->>'contract_bytes','UTF8')),'hex')
    AND (p->>'contract_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND p->>'validator_selection_checksum'=v.selection_bytes::jsonb->>'validator_selection_checksum'
    AND p->>'worker_checksum' ~ '^[0-9a-f]{64}$' AND p->>'application_checksum' ~ '^[0-9a-f]{64}$'
    AND jsonb_typeof(p->'support')='object'
    AND p->'support' ?& ARRAY['complete-profile','literal-workflow','original-workflow','original-inputs',
        'original-plan','native-observer','retained-observer','profile-retention']
    AND (p->'support')-ARRAY['complete-profile','literal-workflow','original-workflow','original-inputs',
        'original-plan','native-observer','retained-observer','profile-retention']='{}'::jsonb
    AND NOT EXISTS(SELECT 1 FROM jsonb_each(p->'support') support_entry
        WHERE jsonb_typeof(support_entry.value)<>'string' OR (support_entry.value#>>'{}') !~ '^[0-9a-f]{64}$')
    AND jsonb_typeof(p->'rules')='array' AND jsonb_array_length(p->'rules')=2
    AND jsonb_typeof(p->'checking_functions')='array' AND jsonb_array_length(p->'checking_functions')>0
    AND jsonb_typeof(p->'literal_workflow')='array' AND jsonb_array_length(p->'literal_workflow')>0
    AND jsonb_typeof(p->'original_workflow')='array' AND jsonb_array_length(p->'original_workflow')>0
    AND p->>'literal_origin' IN ('native-development','provisioning')
    AND p->>'original_origin' IN ('native-development','provisioning')
    AND profile.checksum=b->'profile'->>'checksum'
    AND profile.evidence_bytes IS JSON OBJECT WITH UNIQUE KEYS) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure profile differs from its original phase' USING ERRCODE='23514';
 END IF;
 e:=profile.evidence_bytes::jsonb;
 IF (e->>'kind'='behavior' AND e->>'validation_mode'='system_seed' AND e->'succeeded'='true'::jsonb
    AND (((p->>'literal_origin'='native-development' OR p->>'original_origin'='native-development')
        AND e->'report'->>'format'='pure-q1-checking-profile-original/1'
        AND e->'report'->>'profile_bytes'=b->>'profile_bytes')
    OR (p->>'literal_origin'='provisioning' AND p->>'original_origin'='provisioning'
        AND e->'report'->>'format'='shipped-validation-transfer/1'
        AND e->'report'->>'validation_origin'='provisioning'
        AND e->'report'->'installation_execution'='false'::jsonb
        AND e->'report'->'identity'->>'pure_q1_checking_profile_bytes'=b->>'profile_bytes'))) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure profile original origin differs' USING ERRCODE='23514';
 END IF;
 IF (SELECT count(DISTINCT value->>'rule_id') FROM jsonb_array_elements(p->'rules'))<>2 THEN
    RAISE EXCEPTION 'Pure profile rule inventory differs' USING ERRCODE='23514';
 END IF;
 FOR proof IN SELECT value FROM jsonb_array_elements(p->'rules') LOOP
    IF (proof ?& ARRAY['rule_id','component','export'] AND proof-ARRAY['rule_id','component','export']='{}'::jsonb
        AND proof->>'component'=(proof->>'component')::uuid::text
        AND CASE proof->>'rule_id'
            WHEN 'python_pure_behavior_plan' THEN proof->>'export'='check_review_pure_plan'
                AND proof->>'component'='636ad156-a524-5ed4-8105-165a94065742'
            WHEN 'python_pure_behavior_comparison' THEN proof->>'export'='compare_review_pure_behavior_after_plan'
                AND proof->>'component'='0816542d-382d-5034-971d-78d5c2a31a29'
            ELSE false END) IS NOT TRUE THEN
        RAISE EXCEPTION 'Pure profile rule/export differs' USING ERRCODE='23514';
    END IF;
 END LOOP;
 FOR proof IN SELECT value FROM jsonb_array_elements(p->'checking_functions')
        UNION ALL SELECT value FROM jsonb_array_elements(p->'literal_workflow')
        UNION ALL SELECT value FROM jsonb_array_elements(p->'original_workflow') LOOP
    IF (proof ?& ARRAY['id','checksum'] AND proof-ARRAY['id','checksum']='{}'::jsonb
        AND proof->>'id'=(proof->>'id')::uuid::text AND proof->>'checksum' ~ '^[0-9a-f]{64}$'
        AND (EXISTS(SELECT 1 FROM reborn_component_review_evidence pin_evidence
                WHERE pin_evidence.evidence_id=(proof->>'id')::uuid AND pin_evidence.checksum=proof->>'checksum')
            OR EXISTS(SELECT 1 FROM reborn_pure_component_approvals pin_approval
                WHERE pin_approval.approval_id=(proof->>'id')::uuid AND pin_approval.checksum=proof->>'checksum'))) IS NOT TRUE THEN
        RAISE EXCEPTION 'Pure profile prerequisite original differs' USING ERRCODE='23514';
    END IF;
 END LOOP;
 PERFORM require_pure_phase_input_originals(NEW.submission_id,b->'original_pure_inputs');
 SELECT * INTO STRICT original FROM reborn_component_review_queue_bindings
    WHERE submission_id=NEW.submission_id AND component_id=s.component_id;
 IF (EXISTS(SELECT 1 FROM reborn_component_review_queue_requests r WHERE r.submission_id=NEW.submission_id
        AND cardinality(r.queue_ids)=1 AND original.queue_id=ANY(r.queue_ids))
    AND b->'queue_bindings'=jsonb_build_array(jsonb_build_object('id',original.queue_id,'checksum',original.checksum))) IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure Q1 requires its nonempty original queue' USING ERRCODE='23514';
 END IF;
 -- The same queue-before-component lock order as the existing author/CAS owner.
 SELECT * INTO STRICT q FROM reborn_validation_queue WHERE id=original.queue_id FOR UPDATE;
 SELECT review_component_bytes(to_jsonb(c)) INTO STRICT component
    FROM reborn_python_code c WHERE c.id=q.component_id AND c.tenant_id=q.tenant_id
        AND c.user_id=q.user_id AND c.agent_id=q.agent_id AND c.project_id=q.project_id FOR UPDATE;
 IF (q.state=1 AND q.component_class=22 AND q.component_id=s.component_id
    AND q.original_binding_required
    AND original.binding_bytes::jsonb->>'component_bytes'=component
    AND original.binding_bytes::jsonb->>'queue_bytes'=review_queue_bytes(q)
    AND original.binding_bytes::jsonb->'candidate'=s.subject_bytes::jsonb->'candidate') IS NOT TRUE THEN
    RAISE EXCEPTION 'Pure Q1 original queue or component changed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;

DROP TRIGGER catalogue_q1_preparation_integrity ON reborn_component_review_phase_qualifications;
CREATE TRIGGER catalogue_q1_preparation_integrity BEFORE INSERT
 ON reborn_component_review_phase_qualifications FOR EACH ROW
 WHEN (NEW.binding_bytes::jsonb->>'format' IS DISTINCT FROM 'pure-q1-preparation-binding/1')
 EXECUTE FUNCTION verify_catalogue_q1_preparation_binding();
CREATE TRIGGER pure_q1_preparation_integrity BEFORE INSERT
 ON reborn_component_review_phase_qualifications FOR EACH ROW
 WHEN (NEW.binding_bytes::jsonb->>'format'='pure-q1-preparation-binding/1')
 EXECUTE FUNCTION verify_pure_q1_preparation_binding();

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
                    AND ((s.subject_bytes::jsonb->'candidate'->>'class_code'='23' AND p.binding_bytes::jsonb->>'format'='catalogue-q1-preparation-binding/1')
                        OR (s.subject_bytes::jsonb->'candidate'->>'class_code'='22' AND p.binding_bytes::jsonb->>'format'='pure-q1-preparation-binding/1'))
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
    RETURN NEW;
END $$;


CREATE OR REPLACE FUNCTION verify_catalogue_phase_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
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
        AND c->>'format'='component-review-phase-confirmation/1' AND c->>'scope' IN ('qualified-catalogue-q1','qualified-pure-q1')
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
                AND s.checksum=c->>'subject_checksum' AND ((s.subject_bytes::jsonb->'candidate'->>'class_code'='23'
                    AND c->>'scope'='qualified-catalogue-q1' AND p.binding_bytes::jsonb->>'format'='catalogue-q1-preparation-binding/1')
                OR (s.subject_bytes::jsonb->'candidate'->>'class_code'='22'
                    AND c->>'scope'='qualified-pure-q1' AND p.binding_bytes::jsonb->>'format'='pure-q1-preparation-binding/1'))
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
