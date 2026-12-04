//! The crate follows the package rules.

#[test]
fn runtime_dependencies_follow_the_policy() {
    // async-trait: the named exception every package uses through this crate's re-export.
    testing_for_rust_laravel::deps::assert_runtime_deps_allowed(env!("CARGO_MANIFEST_DIR"), &["async-trait"]);
}

#[test]
fn the_manifest_keeps_the_package_rules() {
    testing_for_rust_laravel::manifest::assert_manifest_conforms(env!("CARGO_MANIFEST_DIR"));
}
