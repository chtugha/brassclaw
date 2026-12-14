-- Private diagnostic candidate only; not an applied application migration.
BEGIN;
SET LOCAL lock_timeout='25ms'; SET LOCAL statement_timeout='1000ms';
LOCK TABLE reborn_component_review_queue_bindings IN ACCESS EXCLUSIVE MODE;
DO $guard$ BEGIN
 IF EXISTS(SELECT 1 FROM reborn_component_review_queue_bindings) THEN RAISE EXCEPTION 'original binding window missed'; END IF;
IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='verify_original_queue_binding()'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='e00f8896253e660ad9fc2c1aaba77c1cb00849bcc1444165f3c6aa3f9377aa92' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'original verify_original_queue_binding differs'; END IF;
IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='review_component_bytes(jsonb)'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='f1b91e40a43855abf74635ff90b1d35e3ee509b7d4a46fc0d79d25eeaeea60a0' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'original review_component_bytes differs'; END IF;
IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='review_queue_agrees(smallint,jsonb,jsonb)'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='da7759f836401ae8f40c9391e7f2c4f42487c5bdddb1e483b3e1f6d275ecd689' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'original review_queue_agrees differs'; END IF;
END $guard$;
CREATE FUNCTION review_component_document(c jsonb) RETURNS jsonb LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT (c-ARRAY['created_at','updated_at','usage_count','success_count','failure_count',
 'wilson_lower','tier','confidence','last_audit_at','audit_failure_count','validation_status',
 'validation_errors','review_feedback','review_attempts','rejected_at','queue_code']::text[])
$$;
CREATE OR REPLACE FUNCTION review_component_bytes(c jsonb) RETURNS text LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT review_component_document(c)::text
$$;
CREATE OR REPLACE FUNCTION review_queue_agrees(code smallint, document jsonb, actual jsonb) RETURNS boolean LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT CASE WHEN jsonb_typeof(document)='object' AND jsonb_typeof(actual)='object' THEN
   document ?& review_queue_fields(code)
   AND NOT EXISTS(SELECT 1 FROM unnest(review_queue_fields(code)) f(key)
     WHERE coalesce(document->f.key,'null'::jsonb) IS DISTINCT FROM coalesce(actual->f.key,'null'::jsonb))
   AND NOT EXISTS(SELECT 1 FROM jsonb_object_keys(document) d(key)
     WHERE actual ? d.key AND document->d.key IS DISTINCT FROM actual->d.key)
 ELSE document ?& review_queue_fields(code)
   AND review_queue_projection(code,document)=review_queue_projection(code,actual)
   AND NOT EXISTS(SELECT 1 FROM jsonb_each(document) d JOIN jsonb_each(actual) a ON d.key=a.key
     WHERE d.value IS DISTINCT FROM a.value) END
$$;
CREATE OR REPLACE FUNCTION verify_original_queue_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE b jsonb := NEW.binding_bytes::jsonb; s reborn_component_review_submissions%ROWTYPE;
 q reborn_validation_queue%ROWTYPE; r reborn_component_revisions%ROWTYPE;
 ref jsonb; partner jsonb; base jsonb; document jsonb; current_bytes text; expected jsonb; table_name text; subject_document jsonb; reviewed_document jsonb; current_document jsonb;
BEGIN
 IF (b->>'format'='component-review-queue-binding/1' AND (b->>'queue_id')::uuid=NEW.queue_id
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
 reviewed_document := (b->>'reviewed_bytes')::jsonb;
 IF review_queue_agrees(r.class_code,document,reviewed_document) IS NOT TRUE THEN
   RAISE EXCEPTION 'candidate differs from complete queued projection' USING ERRCODE='23514';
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
 expected := review_queue_proposed(q.component_class,current_document,q.proposed_payload);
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
 IF b->>'component_bytes' IS DISTINCT FROM current_bytes OR reviewed_document IS DISTINCT FROM expected THEN
   RAISE EXCEPTION 'queued candidate changed' USING ERRCODE='23514';
 END IF;
 RETURN NEW;
END $$;
CREATE FUNCTION pr3_original_queue_agrees(code smallint, document jsonb, actual jsonb) RETURNS boolean LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT document ?& review_queue_fields(code)
   AND review_queue_projection(code,document)=review_queue_projection(code,actual)
   AND NOT EXISTS(SELECT 1 FROM jsonb_each(document) d JOIN jsonb_each(actual) a ON d.key=a.key
     WHERE d.value IS DISTINCT FROM a.value)
$$;
CREATE FUNCTION pr3_original_component_bytes(c jsonb) RETURNS text LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT (c-ARRAY['created_at','updated_at','usage_count','success_count','failure_count',
 'wilson_lower','tier','confidence','last_audit_at','audit_failure_count','validation_status',
 'validation_errors','review_feedback','review_attempts','rejected_at','queue_code']::text[])::text
$$;
DO $parity$
DECLARE code smallint; seed jsonb; left_value jsonb; right_value jsonb;
 old_result boolean; new_result boolean; old_state text; new_state text; checked integer:=0;
BEGIN
 FOREACH code IN ARRAY ARRAY[0,1,2,3,13,21,22,23]::smallint[] LOOP
  SELECT jsonb_object_agg(k,'null'::jsonb) INTO seed FROM unnest(review_queue_fields(code)) k;
  FOR left_value IN SELECT v FROM (VALUES (NULL::jsonb),('null'::jsonb),('[]'::jsonb),('1'::jsonb),('"text"'::jsonb),('{}'::jsonb),(seed),(seed||'{"extra":null}'::jsonb),(seed||'{"extra":[1,null,"x"]}'::jsonb),(seed||'{"name":"changed"}'::jsonb),(seed-'name'),(seed||'{"name":null,"content":"quoted \"x\"\n"}'::jsonb)) samples(v) LOOP
   FOR right_value IN SELECT v FROM (VALUES (NULL::jsonb),('null'::jsonb),('[]'::jsonb),('1'::jsonb),('"text"'::jsonb),('{}'::jsonb),(seed),(seed||'{"extra":null}'::jsonb),(seed||'{"extra":[1,null,"x"]}'::jsonb),(seed||'{"name":"changed"}'::jsonb),(seed-'name'),(seed||'{"name":null,"content":"quoted \"x\"\n"}'::jsonb)) samples(v) LOOP
    old_result:=NULL; new_result:=NULL; old_state:=NULL; new_state:=NULL;
    BEGIN old_result:=pr3_original_queue_agrees(code,left_value,right_value); EXCEPTION WHEN OTHERS THEN old_state:=SQLSTATE; END;
    BEGIN new_result:=review_queue_agrees(code,left_value,right_value); EXCEPTION WHEN OTHERS THEN new_state:=SQLSTATE; END;
    IF old_result IS DISTINCT FROM new_result OR old_state IS DISTINCT FROM new_state THEN RAISE EXCEPTION 'queue agreement parity differs for class %: % / %',code,old_state,new_state; END IF;
    checked:=checked+1;
   END LOOP;
   IF jsonb_typeof(left_value)='object' AND pr3_original_component_bytes(left_value) IS DISTINCT FROM review_component_bytes(left_value) THEN RAISE EXCEPTION 'component carrier bytes changed'; END IF;
  END LOOP;
 END LOOP;
 IF checked<>1152 THEN RAISE EXCEPTION 'parity inventory differs'; END IF;
 RAISE NOTICE 'pr3-queue-cache: 1152 agreement result/error pairs and component bytes agree';
END $parity$;
DROP FUNCTION pr3_original_queue_agrees(smallint,jsonb,jsonb);
DROP FUNCTION pr3_original_component_bytes(jsonb);
COMMIT;
