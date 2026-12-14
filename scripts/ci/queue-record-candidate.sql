-- Isolated one-pass field-comparison experiment, not an installed migration.
LOCK TABLE reborn_component_review_queue_bindings IN ACCESS EXCLUSIVE MODE;
DO $guard$ BEGIN
 IF EXISTS(SELECT 1 FROM reborn_component_review_queue_bindings) THEN RAISE EXCEPTION 'original binding window missed'; END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_proc WHERE oid='review_queue_agrees(smallint,jsonb,jsonb)'::regprocedure AND encode(sha256(convert_to(prosrc,'UTF8')),'hex')='9cf3749bb7ade850d0a89649ddb13e9c6d5b70a24f293bf4c7255ada292811a0' AND NOT prosecdef AND proconfig IS NULL) THEN RAISE EXCEPTION 'original queue comparison differs'; END IF;
END $guard$;
-- Isolated prototype: complete /1 required projection and overlapping fields,
-- compared once per document key. Preserve the predecessor nonobject path.
CREATE OR REPLACE FUNCTION review_queue_agrees(code smallint, document jsonb, actual jsonb)
RETURNS boolean LANGUAGE sql IMMUTABLE STRICT AS $$
 SELECT CASE WHEN jsonb_typeof(document)='object' AND jsonb_typeof(actual)='object' THEN
   document ?& review_queue_fields(code)
   AND NOT EXISTS (SELECT 1 FROM jsonb_object_keys(document) d(key)
     WHERE CASE WHEN d.key=ANY(review_queue_fields(code)) THEN
       document->d.key IS DISTINCT FROM COALESCE(actual->d.key,'null'::jsonb)
     ELSE actual ? d.key AND document->d.key IS DISTINCT FROM actual->d.key END)
 ELSE document ?& review_queue_fields(code)
   AND review_queue_projection(code,document)=review_queue_projection(code,actual)
   AND NOT EXISTS(SELECT 1 FROM jsonb_each(document) d JOIN jsonb_each(actual) a ON d.key=a.key
     WHERE d.value IS DISTINCT FROM a.value) END
$$;
