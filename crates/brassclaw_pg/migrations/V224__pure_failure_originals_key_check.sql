-- JSON extraction must precede subtraction of allowed receipt-stage keys.
-- Preserve the exact V223 failure/native/case bindings and SHA-array encoder.
CREATE OR REPLACE FUNCTION verify_original_pure_case_failure() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE f JSONB:=NEW.failure_bytes::jsonb;
BEGIN
    IF (f ?& ARRAY['format','case_id','invocation_id','phase','execution_bytes','failure','native','originals']
        AND (f-ARRAY['format','case_id','invocation_id','phase','execution_bytes','failure','native','originals'])='{}'::jsonb
        AND f->>'format'='original-pure-case-technical-failure/1'
        AND (f->>'case_id')::uuid=NEW.case_id AND (f->>'invocation_id')::uuid=NEW.invocation_id
        AND f->>'phase'=NEW.phase
        AND jsonb_typeof(f->'failure')='object' AND jsonb_typeof(f->'originals')='object'
        AND ((f->'originals')-ARRAY['open','preload','preload_terminal','start','terminal','release','unresolved'])='{}'::jsonb
        AND NOT EXISTS(SELECT 1 FROM jsonb_each(f->'originals') AS r(stage,value)
            WHERE (value ?& ARRAY['ordinal','request_id','checksum','bytes']
                AND (value-ARRAY['ordinal','request_id','checksum','bytes'])='{}'::jsonb
                AND jsonb_typeof(value->'bytes')='string'
                AND (value->>'bytes')::jsonb->>'format'='original-pure-native-receipt/1'
                AND (value->>'bytes')::jsonb->'ordinal'=value->'ordinal'
                AND (value->>'bytes')::jsonb->'request_id'=value->'request_id'
                AND value->'checksum'=private_work_sha256_array(convert_to(value->>'bytes','UTF8'))) IS NOT TRUE)
        AND f->'native'->>'format'='original-pure-native-receipts/2'
        AND f->'native'->'task'=(f->>'execution_bytes')::jsonb->'task'
        AND (f->>'execution_bytes')::jsonb->>'format'='original-pure-case-execution/1'
        AND ((f->>'execution_bytes')::jsonb->>'case_id')::uuid=NEW.case_id
        AND ((f->>'execution_bytes')::jsonb->>'invocation_id')::uuid=NEW.invocation_id
        AND EXISTS(SELECT 1 FROM brassclaw_monty_tool_invocations i
            JOIN brassclaw_monty_task_admissions a ON a.run_id=i.run_id
            JOIN brassclaw_turns w ON w.work_id=a.private_work_id
            JOIN reborn_original_pure_cases c ON c.case_id=w.original_pure_case_id
            WHERE i.invocation_id=NEW.invocation_id AND i.run_id=NEW.case_id
                AND i.attempt_count=1 AND i.selection_bytes::jsonb->>'capability_id'='builtin.pure_review.invoke_original'
                AND i.arguments_bytes::jsonb='{}'::jsonb AND a.origin_kind='private_work'
                AND w.work_id=NEW.case_id AND w.original_pure_case_id=NEW.case_id
                AND (f->>'execution_bytes')::jsonb->'case_checksum'=(SELECT jsonb_agg(get_byte(c.checksum,n) ORDER BY n) FROM generate_series(0,31)n)
                AND (f->>'execution_bytes')::jsonb->'worker_checksum'=c.case_bytes::jsonb->'worker_checksum'
                AND (f->>'execution_bytes')::jsonb->'scope'->>'tenant_id'=c.execution_context->>'tenant_id'
                AND COALESCE((f->>'execution_bytes')::jsonb->'scope'->'agent_id','null'::jsonb) IS NOT DISTINCT FROM c.execution_context->'agent_id'
                AND (f->>'execution_bytes')::jsonb->'scope'->'project_id' IS NOT DISTINCT FROM c.execution_context->'project_id'
                AND (f->>'execution_bytes')::jsonb->'scope'->'thread_id'='null'::jsonb
                AND (f->>'execution_bytes')::jsonb->'scope'->>'user_id'=c.execution_context->'actor'->>'user_id')) IS NOT TRUE THEN
        RAISE EXCEPTION 'original Pure technical failure must retain its actual case/native invocation' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
