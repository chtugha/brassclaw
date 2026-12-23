//! Native predecessor-field upgrade fixture. Full tracked installation and
//! idempotence remain separate migration-owner tests.
#![cfg(test)]

use crate::pool::build_pool;

#[tokio::test]
async fn revision_field_upgrade_preserves_originals_guards_and_predicate_outcomes() {
    let url = std::env::var("TEST_PG_URL").expect("explicit dedicated test PostgreSQL URL");
    let pool = build_pool(&url).expect("test pool");
    let client = pool.get().await.expect("test client");
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let schema = format!("revision_field_upgrade_{unique}");
    client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema}; SET search_path TO {schema},public"
        ))
        .await
        .unwrap();
    // A private copy of the exact native predecessor, never an old production
    // table or migration-history rewrite. V234 must preserve all seven checks.
    client
        .batch_execute(include_str!(
            "../migrations/V101__immutable_component_revisions.sql"
        ))
        .await
        .unwrap();
    client.batch_execute("INSERT INTO reborn_component_revision_heads(component_id,class_code,last_version) VALUES('00112233-4455-6677-8899-aabbccddeeff',23,1);
        INSERT INTO reborn_component_revisions(component_id,class_code,version,revision_bytes,checksum)
        SELECT '00112233-4455-6677-8899-aabbccddeeff',23,1,bytes,encode(sha256(convert_to(bytes,'UTF8')),'hex')
        FROM (SELECT '{\"format\":\"component-revision/1\",\"uuid\":\"00112233-4455-6677-8899-aabbccddeeff\",\"class_code\":23,\"document\":{\"payload\":\"original escaped \\\" bytes\"},\"dependencies\":[],\"association\":null}'::text bytes) original").await.unwrap();
    let rows = client.query("SELECT pg_get_expr(conbin,conrelid) FROM pg_constraint WHERE conrelid='reborn_component_revisions'::regclass AND contype='c' AND pg_get_constraintdef(oid) LIKE '%revision_bytes%jsonb%' ORDER BY conname", &[]).await.unwrap();
    assert_eq!(rows.len(), 7);
    let expression = rows
        .iter()
        .map(|row| format!("({})", row.get::<_, String>(0)))
        .collect::<Vec<_>>()
        .join(" AND ");
    let row_sql = "SELECT to_jsonb(r)::text FROM reborn_component_revisions r";
    let guards_sql = "SELECT jsonb_agg(jsonb_build_array(oid::bigint,pg_get_constraintdef(oid),convalidated) ORDER BY oid)::text FROM pg_constraint WHERE conrelid='reborn_component_revisions'::regclass AND NOT (contype='c' AND pg_get_constraintdef(oid) LIKE '%revision_bytes%jsonb%') AND conname<>'component_revision_fields'";
    let triggers_sql = "SELECT jsonb_agg(to_jsonb(t) ORDER BY oid)::text FROM pg_trigger t WHERE tgrelid='reborn_component_revisions'::regclass";
    let mut originals = Vec::new();
    for sql in [row_sql, guards_sql, triggers_sql] {
        originals.push(
            client
                .query_one(sql, &[])
                .await
                .unwrap()
                .get::<_, String>(0),
        );
    }
    client
        .batch_execute(include_str!(
            "../migrations/V234__single_parse_component_revision_fields.sql"
        ))
        .await
        .unwrap();
    for (sql, original) in [row_sql, guards_sql, triggers_sql]
        .into_iter()
        .zip(originals)
    {
        assert_eq!(
            client
                .query_one(sql, &[])
                .await
                .unwrap()
                .get::<_, String>(0),
            original
        );
    }
    let old_query = format!(
        "SELECT ({expression}) IS TRUE FROM (SELECT $1::text AS revision_bytes,$2::uuid AS component_id,$3::smallint AS class_code) original"
    );
    let parity = include_str!("revision_fields_parity.sql")
        .replace("__ORIGINAL_PREDICATES__", &old_query.replace('\'', "''"));
    client.batch_execute(&parity).await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT checked FROM pr3_revision_field_parity", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        480
    );
    let error = client.execute("INSERT INTO reborn_component_revisions(component_id,class_code,version,revision_bytes,checksum)
        SELECT '00112233-4455-6677-8899-aabbccddeeff',23,2,bytes,encode(sha256(convert_to(bytes,'UTF8')),'hex')
        FROM (SELECT '{\"format\":\"invalid-format\",\"uuid\":\"00112233-4455-6677-8899-aabbccddeeff\",\"class_code\":23,\"document\":{},\"dependencies\":[],\"association\":null}'::text bytes) invalid", &[]).await.unwrap_err();
    assert_eq!(
        error.as_db_error().and_then(|error| error.constraint()),
        Some("component_revision_fields")
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM reborn_component_revisions", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    client
        .batch_execute(&format!(
            "SET search_path TO public; DROP SCHEMA {schema} CASCADE"
        ))
        .await
        .unwrap();
}
