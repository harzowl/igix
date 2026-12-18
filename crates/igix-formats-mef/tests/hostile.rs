//! Deterministic hostile-input coverage for MEF model parsing.

use igix_formats_mef::MefModel;
use igix_test_support::fixtures::build_rigid_model;
use igix_test_support::hostile::hostile_samples;

#[test]
fn hostile_mef_inputs_never_panic() {
    let seed = build_rigid_model();

    for sample in hostile_samples(&seed) {
        let result = MefModel::parse(&sample.bytes);

        if sample.truncated {
            assert!(result.is_err());
        }
    }
}
