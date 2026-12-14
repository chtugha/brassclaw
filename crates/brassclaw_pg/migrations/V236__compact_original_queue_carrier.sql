-- New /2 originals retain an identical component/reviewed carrier once.
-- Explicit null means the exact component_bytes string, never a missing input.
-- Historical /1 rows, checksums, native checks and storage policy stay intact.
CREATE OR REPLACE FUNCTION verify_original_queue_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE b jsonb := NEW.binding_bytes::jsonb; same_carrier boolean; component_carrier text; reviewed_carrier text; s reborn_component_review_submissions%ROWTYPE;
 q reborn_validation_queue%ROWTYPE; r reborn_component_revisions%ROWTYPE;
 ref jsonb; partner jsonb; base jsonb; document jsonb; current_bytes text; expected jsonb; table_name text; subject_document jsonb; reviewed_document jsonb; current_document jsonb;
BEGIN
 IF (b->>'format' IN ('component-review-queue-binding/1','component-review-queue-binding/2') AND (b->>'queue_id')::uuid=NEW.queue_id
   AND (b->>'submission_id')::uuid=NEW.submission_id AND (b->'candidate'->>'uuid')::uuid=NEW.component_id) IS NOT TRUE THEN
   RAISE EXCEPTION 'invalid original review binding' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT s FROM reborn_component_review_submissions WHERE submission_id=NEW.submission_id;
 IF b->>'subject_checksum' IS DISTINCT FROM s.checksum THEN RAISE EXCEPTION 'binding subject mismatch' USING ERRCODE='23514'; END IF;
 subject_document := s.subject_bytes::jsonb; ref := subject_document->'candidate'; base := subject_document->'base';
 IF (ref->>'uuid')::uuid<>NEW.component_id THEN
   partner := subject_document->'function_partner';
   IF partner->>'role' IS DISTINCT FROM 'changed' THEN RAISE EXCEPTION 'binding is not a changed root' USING ERRCODE='23514'; END IF;
   ref := partner->'candidate'; base := partner->'base';
 END IF;
 IF b->'candidate' IS DISTINCT FROM ref OR b->'base' IS DISTINCT FROM base THEN
   RAISE EXCEPTION 'binding root or base mismatch' USING ERRCODE='23514';
 END IF;
 SELECT * INTO STRICT r FROM reborn_component_revisions WHERE component_id=NEW.component_id
   AND version=(ref->>'version')::bigint AND class_code=(ref->>'class_code')::smallint AND checksum=ref->>'checksum';
 document := r.revision_bytes::jsonb->'document';
 component_carrier := b->>'component_bytes';
 reviewed_carrier := CASE WHEN b->>'format'='component-review-queue-binding/2' AND b->'reviewed_bytes'='null'::jsonb
   THEN component_carrier ELSE b->>'reviewed_bytes' END;
 same_carrier := reviewed_carrier IS NOT DISTINCT FROM component_carrier;
 IF NOT same_carrier THEN
   reviewed_document := reviewed_carrier::jsonb;
   IF review_queue_agrees(r.class_code,document,reviewed_document) IS NOT TRUE THEN
     RAISE EXCEPTION 'candidate differs from complete queued projection' USING ERRCODE='23514';
   END IF;
 END IF;
 SELECT * INTO STRICT q FROM reborn_validation_queue WHERE id=NEW.queue_id FOR UPDATE;
 IF q.component_id<>NEW.component_id OR q.component_class<>r.class_code OR q.state<>1
   OR NOT q.original_binding_required OR q.q1_component_bytes IS NOT NULL
   OR b->>'queue_bytes' IS DISTINCT FROM review_queue_bytes(q) THEN
   RAISE EXCEPTION 'queue cannot accept an original binding' USING ERRCODE='23514';
 END IF;
 table_name := review_queue_table(q.component_class);
 IF table_name IS NULL THEN RAISE EXCEPTION 'unsupported queue class' USING ERRCODE='23514'; END IF;
 EXECUTE format('SELECT review_component_document(to_jsonb(c)) FROM %I c WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5 AND class_code=$6 FOR UPDATE',table_name)
 INTO STRICT current_document USING q.component_id,q.tenant_id,q.user_id,q.agent_id,q.project_id,q.component_class;
 current_bytes := current_document::text;
 IF same_carrier THEN
   IF component_carrier IS DISTINCT FROM current_bytes THEN
     -- Noncanonical/different carriers still take the original JSON decoder
     -- and complete agreement check, including its malformed-input refusal.
     reviewed_document := reviewed_carrier::jsonb;
     IF review_queue_agrees(r.class_code,document,reviewed_document) IS NOT TRUE THEN
       RAISE EXCEPTION 'candidate differs from complete queued projection' USING ERRCODE='23514';
     END IF;
   ELSIF review_queue_agrees(r.class_code,document,current_document) IS NOT TRUE THEN
     RAISE EXCEPTION 'candidate differs from complete queued projection' USING ERRCODE='23514';
   END IF;
 END IF;
 IF NOT same_carrier OR q.proposed_payload IS NOT NULL THEN
   reviewed_document := COALESCE(reviewed_document,reviewed_carrier::jsonb);
   expected := review_queue_proposed(q.component_class,current_document,q.proposed_payload);
 END IF;
 IF base='null'::jsonb THEN
   IF q.proposed_payload IS NOT NULL THEN RAISE EXCEPTION 'new review cannot borrow an upgrade base' USING ERRCODE='23514'; END IF;
 ELSE
   SELECT revision_bytes::jsonb->'document' INTO STRICT document FROM reborn_component_revisions
     WHERE component_id=NEW.component_id AND version=(base->>'version')::bigint
       AND class_code=(base->>'class_code')::smallint AND checksum=base->>'checksum';
   IF review_queue_agrees(q.component_class,document,current_document) IS NOT TRUE THEN
     RAISE EXCEPTION 'original base differs from live comparison' USING ERRCODE='23514';
   END IF;
 END IF;
 IF component_carrier IS DISTINCT FROM current_bytes OR
   ((NOT same_carrier OR q.proposed_payload IS NOT NULL) AND reviewed_document IS DISTINCT FROM expected) THEN
   RAISE EXCEPTION 'queued candidate changed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;
