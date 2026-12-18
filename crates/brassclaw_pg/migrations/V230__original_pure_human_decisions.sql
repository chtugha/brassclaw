-- Own-root authored Pure decisions. Historical pure-component-approval/1,
-- shipped qualification and their closure grants remain unchanged.
CREATE TABLE reborn_component_human_decisions (
 decision_id UUID PRIMARY KEY CHECK(decision_id<>'00000000-0000-0000-0000-000000000000'),
 submission_id UUID NOT NULL UNIQUE REFERENCES reborn_component_review_submissions(submission_id),
 approval_id UUID UNIQUE,
 decision_bytes TEXT NOT NULL CHECK(decision_bytes IS JSON OBJECT WITH UNIQUE KEYS),
 checksum TEXT NOT NULL CHECK(checksum=encode(sha256(convert_to(decision_bytes,'UTF8')),'hex')),
 recorded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE reborn_component_own_approvals (
 approval_id UUID PRIMARY KEY CHECK(approval_id<>'00000000-0000-0000-0000-000000000000'),
 decision_id UUID NOT NULL UNIQUE REFERENCES reborn_component_human_decisions(decision_id),
 submission_id UUID NOT NULL UNIQUE REFERENCES reborn_component_review_submissions(submission_id),
 component_id UUID NOT NULL,
 candidate_version BIGINT NOT NULL CHECK(candidate_version>0),
 approval_bytes TEXT NOT NULL CHECK(approval_bytes IS JSON OBJECT WITH UNIQUE KEYS),
 checksum TEXT NOT NULL CHECK(checksum=encode(sha256(convert_to(approval_bytes,'UTF8')),'hex')),
 recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 UNIQUE(submission_id,component_id,candidate_version),
 FOREIGN KEY(component_id,candidate_version) REFERENCES reborn_component_revisions(component_id,version)
);
ALTER TABLE reborn_component_human_decisions ADD CONSTRAINT human_decision_own_approval
 FOREIGN KEY(approval_id) REFERENCES reborn_component_own_approvals(approval_id)
 DEFERRABLE INITIALLY DEFERRED;

CREATE FUNCTION verify_original_pure_human_decision() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE d JSONB:=NEW.decision_bytes::jsonb; v JSONB; s reborn_component_review_submissions%ROWTYPE;
 c reborn_component_review_phase_confirmations%ROWTYPE; original reborn_component_review_queue_bindings%ROWTYPE;
 q reborn_validation_queue%ROWTYPE; actual TEXT;
BEGIN
 IF (d ?& ARRAY['format','decision_id','submission_id','subject_checksum','reviewer','decision',
    'semantic_review','review_bytes','review_checksum','preparation_bytes','preparation_checksum','approval_id']
    AND d-ARRAY['format','decision_id','submission_id','subject_checksum','reviewer','decision',
    'semantic_review','review_bytes','review_checksum','preparation_bytes','preparation_checksum','approval_id']='{}'::jsonb
    AND d->>'format'='component-human-decision/1'
    AND d->>'decision_id'=NEW.decision_id::text AND d->>'submission_id'=NEW.submission_id::text
    AND d->>'decision' IN ('approve','reject') AND jsonb_typeof(d->'semantic_review')='string'
    AND btrim(d->>'semantic_review')<>'' AND jsonb_typeof(d->'review_bytes')='string'
    AND (d->>'review_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND d->>'review_checksum'=encode(sha256(convert_to('component-human-review/1','UTF8')
        ||decode('00','hex')||convert_to(d->>'review_bytes','UTF8')),'hex')
    AND jsonb_typeof(d->'preparation_bytes')='string'
    AND (d->>'preparation_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND d->>'preparation_checksum'=encode(sha256(convert_to(d->>'preparation_bytes','UTF8')),'hex')
    AND jsonb_typeof(d->'reviewer')='object'
    AND (d->'reviewer') ?& ARRAY['tenant_id','user_id']
    AND (d->'reviewer')-ARRAY['tenant_id','user_id','agent_id','project_id']='{}'::jsonb
    AND jsonb_typeof(d->'reviewer'->'tenant_id')='string'
    AND jsonb_typeof(d->'reviewer'->'user_id')='string'
    AND jsonb_typeof(d->'reviewer'->'agent_id')='string'
    AND (NOT (d->'reviewer' ? 'project_id') OR jsonb_typeof(d->'reviewer'->'project_id')='string')
    AND btrim(d->'reviewer'->>'user_id')<>''
    AND CASE WHEN d->>'decision'='approve' THEN NEW.approval_id IS NOT NULL
        AND d->>'approval_id'=NEW.approval_id::text
        ELSE NEW.approval_id IS NULL AND d->'approval_id'='null'::jsonb END) IS NOT TRUE THEN
    RAISE EXCEPTION 'invalid original human decision' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 SELECT * INTO STRICT c FROM reborn_component_review_phase_confirmations
    WHERE submission_id=NEW.submission_id AND phase='q1';
 SELECT * INTO STRICT original FROM reborn_component_review_queue_bindings
    WHERE submission_id=NEW.submission_id AND component_id=s.component_id;
 v:=(d->>'review_bytes')::jsonb;
 IF (s.subject_bytes::jsonb->'candidate'->>'class_code'='22'
    AND (s.subject_bytes::jsonb->'function_partner' IS NULL OR s.subject_bytes::jsonb->'function_partner'='null'::jsonb)
    AND d->>'subject_checksum'=s.checksum
    AND v ?& ARRAY['format','subject','original_preparation_bytes','plan_bytes','checking_inputs',
        'case_set_reference_bytes','phase_selection_bytes','phase_preparation_bytes',
        'qualification_binding_bytes','phase_confirmation_bytes','gates']
    AND v-ARRAY['format','subject','original_preparation_bytes','plan_bytes','checking_inputs',
        'case_set_reference_bytes','phase_selection_bytes','phase_preparation_bytes',
        'qualification_binding_bytes','phase_confirmation_bytes','gates']='{}'::jsonb
    AND v->>'format'='component-human-review/1'
    AND v->'subject'->>'submission_id'=NEW.submission_id::text
    AND v->'subject'->>'subject_checksum'=s.checksum
    AND v->'gates'=jsonb_build_object('status','qualified_q1_passed','queue','q2_pending_exact',
        'current_base_checked',false,'semantic_review_required',true,'q2_decision_supported',true)
    AND v->>'phase_confirmation_bytes'=c.confirmation_bytes
    AND c.confirmation_bytes::jsonb->>'scope'='qualified-pure-q1'
    AND c.confirmation_bytes::jsonb->'q1_qualified'='true'::jsonb
    AND c.confirmation_bytes::jsonb->'checks_succeeded'='true'::jsonb
    AND c.confirmation_bytes::jsonb->'errors'='[]'::jsonb
    AND EXISTS(SELECT 1 FROM reborn_component_review_phase_qualifications p
        JOIN reborn_component_validator_selections selected USING(submission_id,phase)
        WHERE p.submission_id=NEW.submission_id AND p.phase='q1'
        AND v->>'qualification_binding_bytes'=p.binding_bytes
        AND v->>'phase_selection_bytes'=selected.selection_bytes
        AND v->>'phase_preparation_bytes'=selected.selection_bytes::jsonb->>'preparation_bytes')) IS NOT TRUE THEN
    RAISE EXCEPTION 'human decision requires its exact positive full Pure Q1' USING ERRCODE='23514';
 END IF;
 -- Same queue-before-component-before-revision-head order as the owner. This
 -- is a review freshness check, never the active catalogue generation CAS.
 SELECT * INTO STRICT q FROM reborn_validation_queue WHERE id=original.queue_id FOR UPDATE;
 SELECT review_component_bytes(to_jsonb(p)) INTO STRICT actual FROM reborn_python_code p
    WHERE p.id=q.component_id AND p.tenant_id=q.tenant_id AND p.user_id=q.user_id
    AND p.agent_id=q.agent_id AND p.project_id=q.project_id FOR UPDATE;
 PERFORM 1 FROM reborn_component_revision_heads h WHERE h.component_id=s.component_id
    AND h.class_code=22 AND h.last_version=s.candidate_version FOR UPDATE;
 IF NOT FOUND OR (q.state=2 AND q.component_class=22 AND q.original_binding_required
    AND q.q1_component_bytes=actual AND q.q1_queue_bytes=review_queue_bytes(q)
    AND original.binding_bytes::jsonb->>'component_bytes'=actual
    AND original.binding_bytes::jsonb->>'queue_bytes'=review_queue_bytes(q)
    AND d->'reviewer'->>'tenant_id'=q.tenant_id
    AND d->'reviewer'->>'agent_id'=q.agent_id
    AND (NOT (d->'reviewer' ? 'project_id') OR d->'reviewer'->>'project_id'=q.project_id)) IS NOT TRUE THEN
    RAISE EXCEPTION 'human decision candidate or caller scope changed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION verify_component_own_approval() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a JSONB:=NEW.approval_bytes::jsonb; d reborn_component_human_decisions%ROWTYPE;
 s reborn_component_review_submissions%ROWTYPE; r reborn_component_revisions%ROWTYPE;
 iface JSONB; actual_root JSONB;
BEGIN
 SELECT * INTO STRICT d FROM reborn_component_human_decisions WHERE decision_id=NEW.decision_id;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 SELECT * INTO STRICT r FROM reborn_component_revisions
    WHERE component_id=NEW.component_id AND version=NEW.candidate_version;
 actual_root:=jsonb_build_object('uuid',r.component_id,'class_code',r.class_code,'version',r.version,
    'checksum',(SELECT jsonb_agg(get_byte(decode(r.checksum,'hex'),n) ORDER BY n) FROM generate_series(0,31)n));
 IF (a ?& ARRAY['format','profile','validation_mode','approval_id','decision_id','decision_checksum',
        'submission_id','subject_checksum','root','context','interface_bytes','interface_checksum',
        'phase_confirmation_checksum','phase_qualification_checksum','catalogue_activated']
    AND a-ARRAY['format','profile','validation_mode','approval_id','decision_id','decision_checksum',
        'submission_id','subject_checksum','root','context','interface_bytes','interface_checksum',
        'phase_confirmation_checksum','phase_qualification_checksum','catalogue_activated']='{}'::jsonb
    AND a->>'format'='component-own-approval/1' AND a->>'profile'='standalone-pure/1'
    AND a->>'validation_mode'='authored' AND a->'catalogue_activated'='false'::jsonb
    AND a->>'approval_id'=NEW.approval_id::text AND a->>'decision_id'=NEW.decision_id::text
    AND a->>'submission_id'=NEW.submission_id::text AND a->>'subject_checksum'=s.checksum
    AND a->>'decision_checksum'=d.checksum AND d.submission_id=NEW.submission_id
    AND d.approval_id=NEW.approval_id AND d.decision_bytes::jsonb->>'decision'='approve'
    AND s.component_id=NEW.component_id AND s.candidate_version=NEW.candidate_version
    AND r.class_code=22 AND a->'root'=actual_root
    AND a->'context'=s.subject_bytes::jsonb->'dependencies'
    AND jsonb_typeof(a->'interface_bytes')='string'
    AND (a->>'interface_bytes') IS JSON OBJECT WITH UNIQUE KEYS
    AND a->>'interface_checksum'=encode(sha256(convert_to(a->>'interface_bytes','UTF8')),'hex')
    AND EXISTS(SELECT 1 FROM reborn_component_review_phase_confirmations c
        JOIN reborn_component_review_phase_qualifications p USING(submission_id,phase)
        WHERE c.submission_id=NEW.submission_id AND c.phase='q1'
        AND a->>'phase_confirmation_checksum'=encode(c.checksum,'hex')
        AND a->>'phase_qualification_checksum'=p.checksum)) IS NOT TRUE THEN
    RAISE EXCEPTION 'own Pure approval original differs' USING ERRCODE='23514';
 END IF;
 iface:=(a->>'interface_bytes')::jsonb;
 IF (iface ?& ARRAY['format','exports','default_export','input_contract','result_contract']
    AND iface-ARRAY['format','exports','default_export','input_contract','result_contract']='{}'::jsonb
    AND iface->>'format'='preload-public-interface/1'
    AND jsonb_typeof(iface->'exports')='object' AND iface->'exports'<>'{}'::jsonb
    AND jsonb_typeof(iface->'input_contract')='object'
    AND jsonb_typeof(iface->'result_contract')='object') IS NOT TRUE THEN
    RAISE EXCEPTION 'own Pure public interface malformed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;

CREATE TRIGGER original_pure_human_decision_integrity BEFORE INSERT ON reborn_component_human_decisions
 FOR EACH ROW EXECUTE FUNCTION verify_original_pure_human_decision();
CREATE TRIGGER component_own_approval_integrity BEFORE INSERT ON reborn_component_own_approvals
 FOR EACH ROW EXECUTE FUNCTION verify_component_own_approval();
CREATE TRIGGER component_human_decisions_immutable BEFORE UPDATE OR DELETE ON reborn_component_human_decisions
 FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER component_human_decisions_no_truncate BEFORE TRUNCATE ON reborn_component_human_decisions
 FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER component_own_approvals_immutable BEFORE UPDATE OR DELETE ON reborn_component_own_approvals
 FOR EACH ROW EXECUTE FUNCTION protect_component_review_records();
CREATE TRIGGER component_own_approvals_no_truncate BEFORE TRUNCATE ON reborn_component_own_approvals
 FOR EACH STATEMENT EXECUTE FUNCTION protect_component_review_records();

-- Neither immutable decision can be acknowledged without its actual atomic
-- disposition. This runs only for this insertion, not on later author edits.
CREATE FUNCTION require_original_pure_decision_disposition() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE d JSONB:=NEW.decision_bytes::jsonb; original reborn_component_review_queue_bindings%ROWTYPE;
BEGIN
 SELECT * INTO STRICT original FROM reborn_component_review_queue_bindings
    WHERE submission_id=NEW.submission_id;
 IF d->>'decision'='approve' THEN
    IF NOT EXISTS(SELECT 1 FROM reborn_component_own_approvals a
        WHERE a.approval_id=NEW.approval_id AND a.decision_id=NEW.decision_id
            AND a.submission_id=NEW.submission_id)
        OR EXISTS(SELECT 1 FROM reborn_validation_queue WHERE id=original.queue_id)
        OR NOT EXISTS(SELECT 1 FROM reborn_component_graduation_receipts r
            WHERE r.queue_id=original.queue_id AND r.component_id=original.component_id AND r.q2_actor='human') THEN
        RAISE EXCEPTION 'Pure approval disposition incomplete' USING ERRCODE='23514';
    END IF;
 ELSE
    IF EXISTS(SELECT 1 FROM reborn_component_own_approvals a WHERE a.submission_id=NEW.submission_id)
        OR NOT EXISTS(SELECT 1 FROM reborn_validation_queue q WHERE q.id=original.queue_id
            AND q.state IN (3,4)
            AND q.counter=(((original.binding_bytes::jsonb->>'queue_bytes')::jsonb->>'counter')::integer+1)
            AND q.review_feedback=d->>'semantic_review') THEN
        RAISE EXCEPTION 'Pure rejection disposition incomplete' USING ERRCODE='23514';
    END IF;
 END IF;
 RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER original_pure_human_decision_disposition
 AFTER INSERT ON reborn_component_human_decisions DEFERRABLE INITIALLY DEFERRED
 FOR EACH ROW EXECUTE FUNCTION require_original_pure_decision_disposition();
