-- Flatten only small message/ordinal rows before ordered aggregation.
-- Preserve the exact historical order, null/coercion and prefix semantics.
CREATE FUNCTION component_review_diagnostic_messages(report_errors jsonb)
RETURNS jsonb LANGUAGE sql IMMUTABLE AS $diagnostics$
    WITH rules AS MATERIALIZED (
        SELECT x.ordinal AS rule_ordinal,
               x.rule->>'rule_id' AS rule_id,
               x.rule->'errors' AS messages
        FROM jsonb_array_elements(report_errors) WITH ORDINALITY AS x(rule,ordinal)
    ), messages AS MATERIALIZED (
        SELECT r.rule_ordinal, y.ordinal AS message_ordinal,
               to_jsonb(r.rule_id||': '||(y.message #>> '{}')) AS message
        FROM rules r
        CROSS JOIN LATERAL jsonb_array_elements(r.messages)
            WITH ORDINALITY AS y(message,ordinal)
    )
    SELECT COALESCE(jsonb_agg(message ORDER BY rule_ordinal,message_ordinal),'[]'::jsonb)
    FROM messages
$diagnostics$;

CREATE OR REPLACE FUNCTION verify_review_work_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE c jsonb:=NEW.confirmation_bytes::jsonb;
BEGIN
    IF (c ?& ARRAY['format','scope','submission_id','subject_checksum','work_id','run_id','delivery_checksum',
        'validator_selection_checksum','evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'q1_qualified','human_q2','activation']
        AND c-ARRAY['format','scope','submission_id','subject_checksum','work_id','run_id','delivery_checksum',
        'validator_selection_checksum','evidence_id','evidence_checksum','checks_succeeded','errors','queue_bindings',
        'q1_qualified','human_q2','activation']='{}'::jsonb
        AND c->>'format'='component-review-work-confirmation/1' AND c->>'scope'='structural-observations-only'
        AND c->'q1_qualified'='false'::jsonb AND c->'human_q2'='false'::jsonb AND c->'activation'='false'::jsonb
        AND (c->>'submission_id')::uuid=NEW.submission_id AND (c->>'work_id')::uuid=NEW.work_id
        AND c->'delivery_checksum'=(SELECT jsonb_agg(get_byte(NEW.delivery_checksum,n) ORDER BY n) FROM generate_series(0,31)n)
        AND EXISTS(SELECT 1 FROM reborn_component_review_requests r
            JOIN brassclaw_turns w ON w.validator_submission_id=r.submission_id
            JOIN brassclaw_monty_private_deliveries d ON d.work_id=w.work_id
            JOIN reborn_validator_q1_runs v ON v.submission_id=r.submission_id
            JOIN reborn_component_review_evidence e ON e.evidence_id=v.evidence_id
            WHERE r.submission_id=NEW.submission_id AND r.subject_checksum=c->>'subject_checksum'
                AND w.work_id=NEW.work_id AND w.execution_run_id=(c->>'run_id')::uuid
                AND d.checksum=NEW.delivery_checksum AND w.private_cancel_revision=0
                AND v.validator_selection_checksum=c->>'validator_selection_checksum'
                AND v.evidence_id=(c->>'evidence_id')::uuid AND e.checksum=c->>'evidence_checksum'
                AND to_jsonb(v.succeeded)=c->'checks_succeeded'
                AND c->'errors'=component_review_diagnostic_messages(e.evidence_bytes::jsonb->'report'->'aggregation'->'errors')
                AND c->'queue_bindings'=(SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'queue_id',b.queue_id,'checksum',b.checksum) ORDER BY ids.ordinal),'[]'::jsonb)
                    FROM reborn_component_review_queue_requests q
                    CROSS JOIN LATERAL unnest(q.queue_ids) WITH ORDINALITY ids(id,ordinal)
                    JOIN reborn_component_review_queue_bindings b ON b.queue_id=ids.id AND b.submission_id=q.submission_id
                    WHERE q.submission_id=r.submission_id))) IS NOT TRUE THEN
        RAISE EXCEPTION 'review confirmation differs from delivered original observations' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
