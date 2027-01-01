//! Receipt rules: named fields, native acceptance, and denominators.

use honest_core::Verdict;
use mx_block_exact::cert::{
    certify_output, count_receipts, gpu_native_arm, render_receipt, verify_receipt, Class,
};
use mx_block_exact::fixture::{fixture_a, fixture_b};

#[test]
fn native_result_is_accepted_only_when_it_equals_the_target() {
    let (fmt, left, right) = fixture_a();
    let matched = certify_output(fmt, &left, &right, None, None, Some(0x4200_0000)).unwrap();
    assert_eq!(matched.native_accepted, Some(true));
    let missed = certify_output(fmt, &left, &right, None, None, Some(0x4200_0001)).unwrap();
    assert_eq!(missed.native_accepted, Some(false));
    assert_eq!(missed.class, Class::NativeExactSufficient);
}

#[test]
fn failure_to_certify_is_not_a_wrong_result() {
    let (fmt, left, right) = fixture_b();
    let receipt = certify_output(fmt, &left, &right, None, None, Some(0)).unwrap();
    assert_eq!(receipt.class, Class::RecomputeRequired);
    assert!(!receipt.wrong_result);
    assert_eq!(receipt.native_accepted, Some(false));
    assert_eq!(receipt.exact_sum, "150994953*2^7");
    assert_eq!(receipt.target_f32_bits, 0x5090_0001);
    assert!(verify_receipt(&render_receipt(&receipt)).accepted());
}

#[test]
fn campaign_prints_both_denominators() {
    let mut receipts = Vec::new();
    for fixture in [fixture_a(), fixture_b()] {
        let (fmt, left, right) = fixture;
        receipts.push(certify_output(fmt, &left, &right, None, None, None).unwrap());
    }
    let counts = count_receipts(&receipts);
    assert_eq!(counts.certified_outputs, 1);
    assert_eq!(counts.repaired_outputs, 1);
    assert_eq!(counts.outputs_checked, 2);
    assert_eq!(counts.certified_rate(), "1/2");
    assert_eq!(counts.repaired_rate(), "1/2");
}

#[test]
fn bare_ieee_wording_does_not_verify() {
    let text = "format=IEEE\nrounding=IEEE\n";
    assert!(!verify_receipt(text).accepted());
}

#[test]
fn gpu_native_arm_is_could_not_look() {
    assert_eq!(gpu_native_arm(), Verdict::CouldNotLook);
}

#[test]
fn receipt_names_scale_block_rounding_and_bound() {
    let (fmt, left, right) = fixture_a();
    let receipt = certify_output(fmt, &left, &right, None, None, None).unwrap();
    let text = render_receipt(&receipt);
    for needle in [
        "format=MXFP4-E2M1",
        "scale_type=UE8M0",
        "block_size=32",
        "rounding=roundTiesToEven-binary32",
        "bound=CertiSum-row-B_row",
        "class=native-exact-sufficient",
    ] {
        assert!(text.contains(needle), "missing {needle}");
    }
    assert!(!text.to_ascii_lowercase().contains("ieee"));
}
