-- Test-only differential probes; the actual binding table and its constraints
-- remain untouched. Baseline trigger comes from immutable V206 in the caller.
CREATE TABLE pr3_old_queue_probe AS TABLE reborn_component_review_queue_bindings WITH NO DATA;
CREATE TABLE pr3_new_queue_probe AS TABLE reborn_component_review_queue_bindings WITH NO DATA;
CREATE TABLE pr3_guard_entry AS TABLE reborn_component_review_queue_bindings WITH NO DATA;
CREATE TABLE pr3_guard_results(checked integer NOT NULL,differences jsonb NOT NULL);
CREATE TRIGGER pr3_old BEFORE INSERT ON pr3_old_queue_probe FOR EACH ROW EXECUTE FUNCTION pr3_old_queue_binding();
CREATE TRIGGER pr3_new BEFORE INSERT ON pr3_new_queue_probe FOR EACH ROW EXECUTE FUNCTION verify_original_queue_binding();
CREATE FUNCTION pr3_compare_queue_guards() RETURNS trigger LANGUAGE plpgsql AS $audit$
DECLARE b jsonb:=NEW.binding_bytes::jsonb; item record; field text; old_ok boolean; new_ok boolean;
 old_state text; new_state text; new_bytes text; converted jsonb; checked integer:=0; differences jsonb:='[]'::jsonb;
BEGIN
 IF octet_length(NEW.binding_bytes)>1000000 THEN RAISE EXCEPTION 'differential fixture unexpectedly large'; END IF;
 FOR item IN
 SELECT 'original' AS label,NEW.binding_bytes AS bytes
 UNION ALL SELECT 'outer-invalid','{' UNION ALL SELECT 'outer-null','null'
 UNION ALL SELECT 'outer-array','[]' UNION ALL SELECT 'outer-number','1'
 UNION ALL SELECT 'missing-'||k,(b-k)::text FROM unnest(ARRAY['format','queue_id','submission_id','subject_checksum','candidate','base','component_bytes','queue_bytes','reviewed_bytes']) k
 UNION ALL SELECT 'null-'||k,jsonb_set(b,ARRAY[k],'null'::jsonb)::text FROM unnest(ARRAY['format','queue_id','submission_id','subject_checksum','candidate','base','component_bytes','queue_bytes','reviewed_bytes']) k
 UNION ALL SELECT 'reviewed-invalid',jsonb_set(b,'{reviewed_bytes}','"{"'::jsonb)::text
 UNION ALL SELECT 'both-invalid',(b||jsonb_build_object('reviewed_bytes','{','component_bytes','{'))::text
 UNION ALL SELECT 'reviewed-scalar',jsonb_set(b,'{reviewed_bytes}','"null"'::jsonb)::text
 UNION ALL SELECT 'both-scalar',(b||jsonb_build_object('reviewed_bytes','null','component_bytes','null'))::text
 UNION ALL SELECT 'reviewed-object',jsonb_set(b,'{reviewed_bytes}','"{}"'::jsonb)::text
 UNION ALL SELECT 'reviewed-whitespace',jsonb_set(b,'{reviewed_bytes}',to_jsonb('  '||(b->>'reviewed_bytes')||'  '))::text
 UNION ALL SELECT 'queue-whitespace',jsonb_set(b,'{queue_bytes}',to_jsonb('  '||(b->>'queue_bytes')||'  '))::text
 UNION ALL SELECT 'unknown-field',(b||'{"unknown_field":true}'::jsonb)::text
 UNION ALL SELECT 'wrong-subject',jsonb_set(b,'{subject_checksum}','"wrong"'::jsonb)::text
 UNION ALL SELECT 'wrong-candidate',jsonb_set(b,'{candidate,checksum}','"wrong"'::jsonb)::text
 UNION ALL SELECT 'wrong-version',jsonb_set(b,'{candidate,version}','999999'::jsonb)::text
 UNION ALL SELECT 'missing-candidate-uuid',jsonb_set(b,'{candidate}',(b->'candidate')-'uuid')::text
 UNION ALL SELECT 'candidate-extra',jsonb_set(b,'{candidate}',(b->'candidate')||'{"extra":true}'::jsonb)::text
 LOOP
  old_ok:=false;new_ok:=false;old_state:=NULL;new_state:=NULL;
  BEGIN
   INSERT INTO pr3_old_queue_probe(queue_id,submission_id,component_id,binding_bytes,checksum) VALUES(NEW.queue_id,NEW.submission_id,NEW.component_id,item.bytes,NEW.checksum);
   old_ok:=true;DELETE FROM pr3_old_queue_probe;
  EXCEPTION WHEN OTHERS THEN old_state:=SQLSTATE;
  END;
  BEGIN
   new_bytes:=item.bytes;
   IF TG_NARGS=1 AND TG_ARGV[0]='compact' THEN
    converted:=item.bytes::jsonb;
    IF converted->>'format'='component-review-queue-binding/1' THEN
     converted:=jsonb_set(converted,'{format}','"component-review-queue-binding/2"');
     IF item.label='null-reviewed_bytes' THEN
      -- /1 null is invalid; the equivalent /2 refusal is an absent reference.
      -- /2 explicit null intentionally means the retained component carrier.
      converted:=converted-'reviewed_bytes';
     ELSIF jsonb_typeof(converted->'component_bytes')='string'
       AND converted->'reviewed_bytes'=converted->'component_bytes' THEN
      converted:=jsonb_set(converted,'{reviewed_bytes}','null');
     END IF;
     new_bytes:=converted::text;
    END IF;
   END IF;
   INSERT INTO pr3_new_queue_probe(queue_id,submission_id,component_id,binding_bytes,checksum) VALUES(NEW.queue_id,NEW.submission_id,NEW.component_id,new_bytes,NEW.checksum);
   new_ok:=true;DELETE FROM pr3_new_queue_probe;
  EXCEPTION WHEN OTHERS THEN new_state:=SQLSTATE;
  END;
  IF old_ok IS DISTINCT FROM new_ok THEN RAISE EXCEPTION 'native guard acceptance differs: % old % new %',item.label,old_state,new_state; END IF;
  IF old_state IS DISTINCT FROM new_state THEN differences:=differences||jsonb_build_array(jsonb_build_object('case',item.label,'old',old_state,'new',new_state)); END IF;
  checked:=checked+1;
 END LOOP;
 IF checked<>36 THEN RAISE EXCEPTION 'native guard differential inventory differs: %',checked; END IF;
 INSERT INTO pr3_guard_results VALUES(checked,differences);
 RETURN NEW;
END $audit$;
CREATE TRIGGER pr3_guard_differential AFTER INSERT ON pr3_guard_entry FOR EACH ROW EXECUTE FUNCTION pr3_compare_queue_guards();
CREATE TABLE pr3_compact_guard_entry AS TABLE reborn_component_review_queue_bindings WITH NO DATA;
CREATE TRIGGER pr3_compact_guard_differential AFTER INSERT ON pr3_compact_guard_entry FOR EACH ROW EXECUTE FUNCTION pr3_compare_queue_guards('compact');
