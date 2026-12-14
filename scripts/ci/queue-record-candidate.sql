-- Private physical-storage experiment; no original bytes or native queue guard changed.
-- Preserve the seven original V101 JSON field predicates. Decode the exact
-- immutable revision once, instead of once for each separate field CHECK.
-- Length/preparation, checksum, FK, immutability and allocation checks stay
-- separate and unchanged. No historical bytes or history records are rewritten.
CREATE FUNCTION brassclaw_component_revision_fields(
    bytes text, expected_component uuid, expected_class smallint
) RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE document jsonb := bytes::jsonb;
BEGIN
    RETURN (
        jsonb_typeof(document) = 'object'
        AND (document->>'format' = 'component-revision/1') IS TRUE
        AND ((document->>'uuid')::uuid = expected_component) IS TRUE
        AND ((document->>'class_code')::smallint = expected_class) IS TRUE
        AND (jsonb_typeof(document->'document') = 'object') IS TRUE
        AND (jsonb_typeof(document->'dependencies') = 'array') IS TRUE
        AND (CASE WHEN expected_class BETWEEN 1 AND 3 THEN
            jsonb_typeof(document->'association') = 'string'
            ELSE document->'association' = 'null'::jsonb END) IS TRUE
    ) IS TRUE;
END $$;

DO $$ DECLARE c record; removed integer := 0;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
        WHERE conrelid='reborn_component_revisions'::regclass AND contype='c'
          AND pg_get_constraintdef(oid) LIKE '%revision_bytes%jsonb%'
    LOOP
        EXECUTE format('ALTER TABLE reborn_component_revisions DROP CONSTRAINT %I',c.conname);
        removed := removed + 1;
    END LOOP;
    IF removed <> 7 THEN RAISE EXCEPTION 'unexpected component revision field constraint inventory' USING ERRCODE='23514'; END IF;
END $$;
ALTER TABLE reborn_component_revisions ADD CONSTRAINT component_revision_fields
    CHECK (brassclaw_component_revision_fields(revision_bytes,component_id,class_code) IS TRUE);

DO $$ BEGIN
 ALTER TABLE reborn_component_revisions ALTER COLUMN revision_bytes SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_component_review_submissions ALTER COLUMN subject_bytes SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_python_code ALTER COLUMN content SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;
DO $$ BEGIN
 ALTER TABLE reborn_python_code ALTER COLUMN formatted_content SET COMPRESSION lz4;
EXCEPTION WHEN feature_not_supported THEN
 RAISE NOTICE 'native backend retains existing compression';
END $$;

CREATE OR REPLACE FUNCTION verify_original_queue_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE raw json := NEW.binding_bytes::json; keys text[]; fields record; b jsonb; legacy boolean:=false; same_carrier boolean; component_carrier text; reviewed_carrier text; s reborn_component_review_submissions%ROWTYPE;
 q reborn_validation_queue%ROWTYPE; r reborn_component_revisions%ROWTYPE;
 ref jsonb; partner jsonb; base jsonb; document jsonb; current_bytes text; expected jsonb; table_name text; subject_document jsonb; reviewed_document jsonb; current_document jsonb;
BEGIN
 LOOP
 BEGIN
 IF NOT legacy AND json_typeof(raw)='object' THEN
   SELECT array_agg(key) INTO keys FROM json_object_keys(raw) key;
   IF cardinality(keys)<>(SELECT count(DISTINCT key) FROM unnest(keys) key)
      OR EXISTS(SELECT 1 FROM unnest(keys) key WHERE NOT key=ANY(ARRAY['format','queue_id','submission_id','subject_checksum','candidate','base','component_bytes','queue_bytes','reviewed_bytes'])) THEN
     -- Preserve predecessor numeric/Unicode/duplicate handling for nonstandard
     -- envelopes, including unknown fields; only ordinary unique fields stream.
     legacy:=true; b:=raw::jsonb;
     component_carrier:=b->>'component_bytes'; reviewed_carrier:=b->>'reviewed_bytes';
   ELSE
     SELECT * INTO fields FROM json_to_record(raw) AS record(
       format jsonb,queue_id jsonb,submission_id jsonb,subject_checksum jsonb,
       candidate jsonb,base jsonb,component_bytes text,queue_bytes jsonb,reviewed_bytes text);
     b:=jsonb_build_object('format',fields.format,'queue_id',fields.queue_id,
       'submission_id',fields.submission_id,'subject_checksum',fields.subject_checksum,
       'candidate',fields.candidate,'base',COALESCE(fields.base,'null'::jsonb),'queue_bytes',fields.queue_bytes);
     IF NOT ('base'=ANY(keys)) THEN b:=b-'base'; END IF;
     component_carrier:=fields.component_bytes; reviewed_carrier:=fields.reviewed_bytes;
   END IF;
 ELSE
   -- Keep full predecessor JSONB validation for non-object roots as well.
   legacy:=true; b:=raw::jsonb;
   component_carrier:=b->>'component_bytes'; reviewed_carrier:=b->>'reviewed_bytes';
 END IF;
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
 EXCEPTION WHEN data_exception OR check_violation OR program_limit_exceeded THEN
   -- The fast path may only accept a complete native match. On a representation
   -- refusal, retain the predecessor's full JSONB decoding and exact error
   -- semantics. Operational/transport/cancellation failures are not retried.
   IF legacy THEN RAISE; END IF;
 END;
 legacy:=true;
 END LOOP;
END $$;
