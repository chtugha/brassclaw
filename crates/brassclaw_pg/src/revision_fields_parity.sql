
CREATE TEMP TABLE pr3_revision_field_parity (checked integer NOT NULL);
DO $probe$
DECLARE code smallint; expected_id uuid:='00112233-4455-6677-8899-aabbccddeeff';
 original jsonb; field text; replacement jsonb; bytes text;
 variants text[]; old_outcome text; new_outcome text; checked integer:=0;
BEGIN
 FOREACH code IN ARRAY ARRAY[0,1,2,3,10,13,21,22,23,50]::smallint[] LOOP
  original:=jsonb_build_object('format','component-revision/1','uuid',expected_id,'class_code',code,
    'document',jsonb_build_object('payload',E'quoted \\" original'),'dependencies','[]'::jsonb,
    'association',CASE WHEN code BETWEEN 1 AND 3 THEN to_jsonb('association'::text) ELSE 'null'::jsonb END);
  variants:=ARRAY[original::text,'null','[]','"scalar"','{}','{'];
  FOR field IN SELECT jsonb_object_keys(original) LOOP
   variants:=array_append(variants,(original-field)::text);
   FOR replacement IN SELECT value FROM jsonb_array_elements('[null,"wrong",true,1,{},[]]') LOOP
    variants:=array_append(variants,jsonb_set(original,ARRAY[field],replacement)::text);
   END LOOP;
  END LOOP;
  FOREACH bytes IN ARRAY variants LOOP
   BEGIN
    EXECUTE '__ORIGINAL_PREDICATES__' INTO old_outcome USING bytes,expected_id,code;
    old_outcome:='ok:'||old_outcome;
   EXCEPTION WHEN OTHERS THEN old_outcome:='error:'||SQLSTATE; END;
   BEGIN
    SELECT 'ok:'||brassclaw_component_revision_fields(bytes,expected_id,code)::text INTO new_outcome;
   EXCEPTION WHEN OTHERS THEN new_outcome:='error:'||SQLSTATE; END;
   IF old_outcome IS DISTINCT FROM new_outcome THEN
    RAISE EXCEPTION 'native revision predicate mismatch at class %, variant %, old %, new %',code,checked,old_outcome,new_outcome;
   END IF;
   checked:=checked+1;
  END LOOP;
 END LOOP;
 INSERT INTO pr3_revision_field_parity VALUES(checked);
END $probe$;
SELECT checked FROM pr3_revision_field_parity;
