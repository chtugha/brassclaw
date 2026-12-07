-- A positive qualification binding to passive /4 preparation. This creates no
-- phase Work, candidate verdict, Q2 approval, queue transition or activation.
-- Historical original and passive selections remain immutable and unchanged.
CREATE TABLE reborn_component_review_phase_qualifications (
    submission_id UUID NOT NULL,
    phase TEXT NOT NULL CHECK (phase='q1'),
    binding_bytes TEXT NOT NULL CHECK (octet_length(binding_bytes)>0),
    checksum TEXT NOT NULL CHECK (checksum=encode(sha256(convert_to(binding_bytes,'UTF8')),'hex')),
    profile_id UUID NOT NULL REFERENCES reborn_component_review_evidence(evidence_id),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (submission_id,phase),
    FOREIGN KEY (submission_id,phase)
        REFERENCES reborn_component_validator_selections(submission_id,phase),
    CHECK (binding_bytes IS JSON OBJECT WITH UNIQUE KEYS)
);

CREATE FUNCTION verify_catalogue_q1_preparation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE b jsonb:=NEW.binding_bytes::jsonb; p jsonb; e jsonb;
 s reborn_component_review_submissions%ROWTYPE;
 v reborn_component_validator_selections%ROWTYPE;
 q reborn_validation_queue%ROWTYPE;
 original reborn_component_review_queue_bindings%ROWTYPE;
 profile reborn_component_review_evidence%ROWTYPE;
 component text; proof jsonb;
BEGIN
 IF (b ?& ARRAY['format','phase','submission_id','subject_checksum','selection_checksum',
        'preparation_checksum','profile','profile_bytes','queue_bindings']
    AND b-ARRAY['format','phase','submission_id','subject_checksum','selection_checksum',
        'preparation_checksum','profile','profile_bytes','queue_bindings']='{}'::jsonb
    AND b->>'format'='catalogue-q1-preparation-binding/1' AND b->>'phase'=NEW.phase
    AND (b->>'submission_id')::uuid=NEW.submission_id
    AND b->>'submission_id'=NEW.submission_id::text
    AND b->'profile' ?& ARRAY['id','checksum'] AND (b->'profile')-ARRAY['id','checksum']='{}'::jsonb
    AND (b->'profile'->>'id')::uuid=NEW.profile_id
    AND b->'profile'->>'id'=NEW.profile_id::text
    AND b->'profile'->>'checksum' ~ '^[0-9a-f]{64}$'
    AND jsonb_typeof(b->'profile_bytes')='string'
    AND (b->>'profile_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND jsonb_typeof(b->'queue_bindings')='array' AND jsonb_array_length(b->'queue_bindings')=1) IS NOT TRUE THEN
    RAISE EXCEPTION 'invalid Catalogue Q1 preparation binding' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 SELECT * INTO STRICT v FROM reborn_component_validator_selections
    WHERE submission_id=NEW.submission_id AND phase=NEW.phase;
 SELECT * INTO STRICT profile FROM reborn_component_review_evidence WHERE evidence_id=NEW.profile_id;
 p:=(b->>'profile_bytes')::jsonb;
 IF (s.subject_bytes::jsonb->'candidate'->>'class_code'='23'
    AND (s.subject_bytes::jsonb->'function_partner' IS NULL OR s.subject_bytes::jsonb->'function_partner'='null'::jsonb)
    AND b->>'subject_checksum'=s.checksum AND b->>'selection_checksum'=v.checksum
    AND v.selection_bytes IS JSON OBJECT WITH UNIQUE KEYS
    AND v.selection_bytes::jsonb->>'format'='component-validator-selection/4'
    AND v.selection_bytes::jsonb->>'scope'='phase-preparation-only'
    AND v.selection_bytes::jsonb->'candidate'=s.subject_bytes::jsonb->'candidate'
    AND b->>'preparation_checksum'=v.selection_bytes::jsonb->>'preparation_checksum'
    AND p ?& ARRAY['format','contract_bytes','contract_checksum','rules','validator_selection_checksum',
        'worker_checksum','application_checksum','support','checking_functions','checking_workflows','workflow_origin']
    AND p-ARRAY['format','contract_bytes','contract_checksum','rules','validator_selection_checksum',
        'worker_checksum','application_checksum','support','checking_functions','checking_workflows','workflow_origin']='{}'::jsonb
    AND p->>'format'='catalogue-q1-checking-profile/1'
    -- Exact single-owner contract bytes in Composition, not a second SQL matrix.
    AND p->>'contract_checksum'='0bc3c6a0175ea10d0f263039367b2864a7149e0e66eeea8faa59a159f307078a'
    AND p->>'contract_checksum'=encode(sha256(convert_to(p->>'contract_bytes','UTF8')),'hex')
    AND (p->>'contract_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND p->>'validator_selection_checksum'=v.selection_bytes::jsonb->>'validator_selection_checksum'
    AND p->>'worker_checksum' ~ '^[0-9a-f]{64}$' AND p->>'application_checksum' ~ '^[0-9a-f]{64}$'
    AND jsonb_typeof(p->'support')='object' AND p->'support'<>'{}'::jsonb
    AND p->'support' ?& ARRAY['fixture','author','administrative-consumer','public-consumer',
        'queue','subject','binding','catalogue-schema','catalogue-formatted-projection-schema',
        'catalogue-lineage-schema','original-schema','original-policy','complete-profile-contract',
        'native-original-custody','retained-coverage','retained-native-observer','prefix-public-consumer']
    AND (p->'support')-ARRAY['fixture','author','administrative-consumer','public-consumer',
        'queue','subject','binding','catalogue-schema','catalogue-formatted-projection-schema',
        'catalogue-lineage-schema','original-schema','original-policy','complete-profile-contract',
        'native-original-custody','retained-coverage','retained-native-observer','prefix-public-consumer']='{}'::jsonb
    AND NOT EXISTS(SELECT 1 FROM jsonb_each(p->'support') support_entry
        WHERE jsonb_typeof(support_entry.value)<>'string' OR (support_entry.value#>>'{}') !~ '^[0-9a-f]{64}$')
    AND jsonb_typeof(p->'rules')='array' AND jsonb_array_length(p->'rules')=3
    AND jsonb_typeof(p->'checking_functions')='array' AND jsonb_array_length(p->'checking_functions')>0
    AND jsonb_typeof(p->'checking_workflows')='array' AND jsonb_array_length(p->'checking_workflows')>0
    AND profile.checksum=b->'profile'->>'checksum'
    AND profile.evidence_bytes IS JSON OBJECT WITH UNIQUE KEYS) IS NOT TRUE THEN
    RAISE EXCEPTION 'Catalogue profile differs from its original phase' USING ERRCODE='23514';
 END IF;
 e:=profile.evidence_bytes::jsonb;
 IF (e->>'kind'='behavior' AND e->>'validation_mode'='system_seed' AND e->'succeeded'='true'::jsonb
    AND ((p->>'workflow_origin'='native-development'
        AND e->'report'->>'format'='catalogue-q1-checking-profile-original/1'
        AND e->'report'->>'profile_bytes'=b->>'profile_bytes')
    OR (p->>'workflow_origin'='provisioning'
        AND e->'report'->>'format'='shipped-validation-transfer/1'
        AND e->'report'->>'validation_origin'='provisioning'
        AND e->'report'->'installation_execution'='false'::jsonb
        AND e->'report'->'identity'->>'catalogue_q1_checking_profile_bytes'=b->>'profile_bytes'))) IS NOT TRUE THEN
    RAISE EXCEPTION 'Catalogue profile original origin differs' USING ERRCODE='23514';
 END IF;
 IF (SELECT count(DISTINCT value->>'rule_id') FROM jsonb_array_elements(p->'rules'))<>3 THEN
    RAISE EXCEPTION 'Catalogue profile rule inventory differs' USING ERRCODE='23514';
 END IF;
 FOR proof IN SELECT value FROM jsonb_array_elements(p->'rules') LOOP
    IF (proof ?& ARRAY['rule_id','component','export'] AND proof-ARRAY['rule_id','component','export']='{}'::jsonb
        AND proof->>'component'=(proof->>'component')::uuid::text
        AND CASE proof->>'rule_id'
            WHEN 'catalogue_structure' THEN proof->>'export'='check_review_catalogue_structure'
            WHEN 'catalogue_workflow_references' THEN proof->>'export'='check_review_catalogue_references'
            WHEN 'structural_presence' THEN proof->>'export'='check_structural_presence'
            ELSE false END) IS NOT TRUE THEN
        RAISE EXCEPTION 'Catalogue profile rule/export differs' USING ERRCODE='23514';
    END IF;
 END LOOP;
 FOR proof IN SELECT value FROM jsonb_array_elements(p->'checking_functions')
        UNION ALL SELECT value FROM jsonb_array_elements(p->'checking_workflows') LOOP
    IF (proof ?& ARRAY['id','checksum'] AND proof-ARRAY['id','checksum']='{}'::jsonb
        AND proof->>'id'=(proof->>'id')::uuid::text AND proof->>'checksum' ~ '^[0-9a-f]{64}$'
        AND (EXISTS(SELECT 1 FROM reborn_component_review_evidence pin_evidence
                WHERE pin_evidence.evidence_id=(proof->>'id')::uuid AND pin_evidence.checksum=proof->>'checksum')
            OR EXISTS(SELECT 1 FROM reborn_pure_component_approvals pin_approval
                WHERE pin_approval.approval_id=(proof->>'id')::uuid AND pin_approval.checksum=proof->>'checksum'))) IS NOT TRUE THEN
        RAISE EXCEPTION 'Catalogue profile prerequisite original differs' USING ERRCODE='23514';
    END IF;
 END LOOP;
 SELECT * INTO STRICT original FROM reborn_component_review_queue_bindings
    WHERE submission_id=NEW.submission_id AND component_id=s.component_id;
 IF (EXISTS(SELECT 1 FROM reborn_component_review_queue_requests r WHERE r.submission_id=NEW.submission_id
        AND cardinality(r.queue_ids)=1 AND original.queue_id=ANY(r.queue_ids))
    AND b->'queue_bindings'=jsonb_build_array(jsonb_build_object('id',original.queue_id,'checksum',original.checksum))) IS NOT TRUE THEN
    RAISE EXCEPTION 'Catalogue Q1 requires its nonempty original queue' USING ERRCODE='23514';
 END IF;
 -- The same queue-before-component lock order as the existing author/CAS owner.
 SELECT * INTO STRICT q FROM reborn_validation_queue WHERE id=original.queue_id FOR UPDATE;
 SELECT review_component_bytes(to_jsonb(c)) INTO STRICT component
    FROM reborn_extension_catalogues c WHERE c.id=q.component_id AND c.tenant_id=q.tenant_id
        AND c.user_id=q.user_id AND c.agent_id=q.agent_id AND c.project_id=q.project_id FOR UPDATE;
 IF (q.state=1 AND q.component_class=23 AND q.component_id=s.component_id
    AND q.original_binding_required
    AND original.binding_bytes::jsonb->>'component_bytes'=component
    AND original.binding_bytes::jsonb->>'queue_bytes'=review_queue_bytes(q)
    AND original.binding_bytes::jsonb->'candidate'=s.subject_bytes::jsonb->'candidate') IS NOT TRUE THEN
    RAISE EXCEPTION 'Catalogue Q1 original queue or component changed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;

CREATE TRIGGER catalogue_q1_preparation_integrity BEFORE INSERT
 ON reborn_component_review_phase_qualifications FOR EACH ROW
 EXECUTE FUNCTION verify_catalogue_q1_preparation_binding();
CREATE TRIGGER catalogue_q1_preparation_immutable BEFORE UPDATE OR DELETE
 ON reborn_component_review_phase_qualifications FOR EACH ROW
 EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER catalogue_q1_preparation_no_truncate BEFORE TRUNCATE
 ON reborn_component_review_phase_qualifications FOR EACH STATEMENT
 EXECUTE FUNCTION protect_component_review_records();
