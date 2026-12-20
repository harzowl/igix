//! Deterministic hostile-input coverage for ILSF sample decoding.

use igix_formats_ilsf::IlsfSample;
use igix_test_support::hostile::hostile_samples;
use igix_test_support::write_u32_le;

fn sample_seed(format: u16, frames: u32, payload: &[u8]) -> Vec<u8> {
    let mut header = [0_u8; 0x14];

    header[0..4].copy_from_slice(b"ILSF");
    header[4..6].copy_from_slice(&format.to_le_bytes());
    header[6] = 16;
    header[8] = 1;
    write_u32_le(&mut header, 0x0c, 22_050);
    header[0x10..0x14].copy_from_slice(&frames.to_le_bytes());

    let mut bytes = header.to_vec();

    bytes.extend_from_slice(payload);

    bytes
}

#[test]
fn hostile_ilsf_inputs_never_panic() {
    let seeds = [
        sample_seed(1, 2, &[0x34, 0x12, 0xfe, 0xff]),
        sample_seed(2, 3, &[0x44, 0x44]),
    ];

    for seed in seeds {
        for sample in hostile_samples(&seed) {
            let result = IlsfSample::parse(&sample.bytes);

            if sample.truncated {
                assert!(result.is_err());
            }

            if let Ok(parsed) = result {
                let _ = parsed.decode_pcm();
            }
        }
    }
}
