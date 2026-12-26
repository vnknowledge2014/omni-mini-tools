use omni_utility_core::ExecuteOptions;
use serde_json::json;

#[test]
fn every_registered_slug_has_a_handler() {
    let opts = ExecuteOptions::default();
    let mut missing = Vec::new();
    for slug in omni_utility_core::registry().keys() {
        if let Err(err) = omni_utility_tools::execute(slug, &json!({}), &opts) {
            if err.message.contains("handler does not support")
                || err.message.contains("no handler registered")
            {
                missing.push(format!("{slug}: {}", err.message));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "missing handlers ({}):\n{}",
        missing.len(),
        missing.join("\n")
    );
}

#[test]
fn every_slug_is_routed() {
    let opts = ExecuteOptions::default();
    let mut missing = Vec::new();
    for slug in omni_utility_core::registry().keys() {
        let res = omni_utility_tools::execute(slug, &json!({}), &opts);
        if let Err(err) = &res {
            if err.code == omni_utility_core::ErrorCode::NotFound {
                missing.push(slug.clone());
            }
        }
    }
    assert!(
        missing.is_empty(),
        "not routed ({}): {}",
        missing.len(),
        missing.join(", ")
    );
}
