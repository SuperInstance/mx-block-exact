//! Pre-registered kills. The fixtures and the kill conditions are frozen in
//! `PRE-REGISTRATION.md`. A fired kill is a failed test. The fixtures are
//! not re-tuned.

use dyadic_exact::gemm::exact_dot;
use mx_block_exact::bound::bound_output;
use mx_block_exact::cert::{certify_output, direct_sum, render_receipt, verify_receipt, Class};
use mx_block_exact::fixture::{fixture_a, fixture_b};
use mx_block_exact::mx::decode_row;

fn prereg_sha256() -> String {
    let text = std::fs::read("PRE-REGISTRATION.md").expect("PRE-REGISTRATION.md");
    let mut hasher = honest_core::Sha256::new();
    hasher.update(&text);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn preregistration_hash_is_frozen() {
    let recorded = std::fs::read_to_string("PRE-REGISTRATION.sha256").expect("hash file");
    let recorded = recorded.split_whitespace().next().expect("digest");
    assert_eq!(prereg_sha256(), recorded);
}

#[test]
fn kill_sufficient_condition_does_not_accept_large_t() {
    let (fmt, left, right) = fixture_b();
    let bound = bound_output(fmt, &left, &right, None, None).expect("fixture B bound");
    assert!(
        bound.exact_t >= mx_block_exact::bound::T_LIMIT,
        "fixture B exact T must stay at least 2^24"
    );
    assert!(
        !bound.sufficient,
        "KILL FIRED: sufficient condition accepted fixture B"
    );
    let receipt = certify_output(fmt, &left, &right, None, None, None).expect("fixture B receipt");
    assert_eq!(receipt.class, Class::RecomputeRequired);
    assert!(!receipt.wrong_result);
}

#[test]
fn kill_exact_recompute_matches_direct_dyadic_sum() {
    for (name, fixture) in [("A", fixture_a()), ("B", fixture_b())] {
        let (fmt, left, right) = fixture;
        let receipt = certify_output(fmt, &left, &right, None, None, None).expect("receipt");
        let direct = direct_sum(fmt, &left, &right, None, None).expect("direct sum");
        let left_row = decode_row(fmt, &left, None).expect("left");
        let right_row = decode_row(fmt, &right, None).expect("right");
        let again = exact_dot(&left_row, &right_row).expect("exact_dot");
        assert_eq!(
            direct, again,
            "KILL FIRED: fixture {name} direct sums disagree"
        );
        assert_eq!(
            receipt.exact_sum,
            direct.to_string(),
            "KILL FIRED: fixture {name} recompute disagrees with dyadic-exact"
        );
    }
}

#[test]
fn kill_certificate_omitting_scale_or_block_does_not_verify() {
    let (fmt, left, right) = fixture_a();
    let receipt = certify_output(fmt, &left, &right, None, None, None).expect("receipt");
    let text = render_receipt(&receipt);
    assert!(verify_receipt(&text).accepted());

    let no_scale: String = text
        .lines()
        .filter(|line| !line.starts_with("scale_type="))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !verify_receipt(&no_scale).accepted(),
        "KILL FIRED: certificate omitting scale_type verified"
    );

    let no_block: String = text
        .lines()
        .filter(|line| !line.starts_with("block_size="))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !verify_receipt(&no_block).accepted(),
        "KILL FIRED: certificate omitting block_size verified"
    );
}

#[test]
fn fixture_a_is_the_frozen_small_case() {
    let (fmt, left, right) = fixture_a();
    let bound = bound_output(fmt, &left, &right, None, None).expect("fixture A bound");
    assert_eq!(bound.exact_t, 128);
    assert!(bound.exact_t < mx_block_exact::bound::T_LIMIT);
    assert_eq!(bound.t_bar, 128);
    assert!(bound.sufficient);
    let receipt = certify_output(fmt, &left, &right, None, None, None).expect("receipt");
    assert_eq!(receipt.class, Class::NativeExactSufficient);
    assert_eq!(receipt.exact_sum, "1*2^5");
    assert_eq!(receipt.target_f32_bits, 0x4200_0000);
}
