//! Deterministic hostile-input coverage for FORM/MTP parsers.

use igix_formats_mtp::{MtpForm, MtpPackage};
use igix_test_support::fixtures::build_mtp_package;
use igix_test_support::hostile::hostile_samples;

#[test]
fn hostile_mtp_inputs_never_panic() {
    let seed = build_mtp_package("prop", &["tex_a"]);

    for sample in hostile_samples(&seed) {
        let form = MtpForm::parse(&sample.bytes);
        let package = MtpPackage::parse(&sample.bytes);

        if sample.truncated {
            assert!(form.is_err());
            assert!(package.is_err());
        }
    }
}
