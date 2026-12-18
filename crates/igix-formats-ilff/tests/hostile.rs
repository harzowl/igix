//! Deterministic hostile-input coverage for ILFF parsers.

use igix_formats_ilff::{IlffFile, ResourceArchive};
use igix_test_support::build_ilff_archive;
use igix_test_support::hostile::hostile_samples;

#[test]
fn hostile_ilff_inputs_never_panic() {
    let seed = build_ilff_archive(&[("LOCAL:models/prop.mef", b"BODY", b"payload")]);

    for sample in hostile_samples(&seed) {
        let file = IlffFile::parse(&sample.bytes);
        let archive = ResourceArchive::parse(&sample.bytes);

        if sample.truncated {
            assert!(file.is_err());
            assert!(archive.is_err());
        }
    }
}
