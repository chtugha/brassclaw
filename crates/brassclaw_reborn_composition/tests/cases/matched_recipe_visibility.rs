//! Stale/ineligible matched metadata never becomes broad keyword delivery.
use super::*;
use brassclaw_engine::memory::retrieval_source::RetrievalSourceError;
use brassclaw_skills::validator_components::{
    STRUCTURAL_PRESENCE_SOURCE, structural_validator_recipe_drafts,
};

#[tokio::test]
async fn matched_private_or_pending_recipe_is_an_error_before_compatibility_assembly() {
    let rig = PgRig::start().await;
    let scope = unique_scope();
    // Genuine canonical structural workflow metadata, not an executable test
    // success stub. Its dependencies need not be loaded: refusal occurs before
    // IBS, and the exact unavailable error must identify that earlier boundary.
    let drafts =
        structural_validator_recipe_drafts(22, "PythonCode", STRUCTURAL_PRESENCE_SOURCE).unwrap();
    let document = drafts.last().unwrap().document();
    let step_link = document["variants"][0]["step_link"]
        .as_str()
        .expect("canonical variant step link");
    for (status, private) in [("validated", true), ("pending", false)] {
        let recipe = Uuid::new_v4();
        insert_recipe(
            &rig.pool,
            &scope,
            recipe,
            Some(document["step_descriptions"].to_string()),
            Some(document["variants"].to_string()),
            RecipeFixtureRouting {
                tier: "mature",
                wilson_lower: 1.0,
                validation_status: status,
            },
        )
        .await;
        if private {
            rig.pool.get().await.unwrap().execute("UPDATE reborn_recipes SET consumer_tags=ARRAY['02:orchestrator','05:validator'] WHERE id=$1",&[&recipe]).await.unwrap();
        }
        let query = format!("inspect {}", recipe.as_simple());
        insert_intent_input(
            &rig.pool,
            &scope,
            &query,
            2,
            (recipe, 21),
            100,
            Some(step_link.into()),
        )
        .await;
        let result = source(&rig)
            .fetch_for_turn(&scope, &query, TOKEN_BUDGET, SENDER)
            .await;
        assert!(
            matches!(result,Err(RetrievalSourceError::Engine(ref message)) if message=="matched recipe is unavailable"),
            "ineligible match must not succeed, fall through or fail only later during assembly: {result:?}"
        );
    }
}
