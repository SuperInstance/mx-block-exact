//! Print the pre-registered fixture counts with their denominators.

use mx_block_exact::cert::{certify_output, count_receipts, gpu_native_arm};
use mx_block_exact::fixture::{fixture_a, fixture_b};

fn main() {
    let mut receipts = Vec::new();
    for fixture in [fixture_a(), fixture_b()] {
        let (fmt, left, right) = fixture;
        receipts
            .push(certify_output(fmt, &left, &right, None, None, None).expect("fixture issues"));
    }
    let counts = count_receipts(&receipts);
    println!(
        "certified_outputs/outputs_checked={}",
        counts.certified_rate()
    );
    println!(
        "repaired_outputs/outputs_checked={}",
        counts.repaired_rate()
    );
    println!("gpu_native={}", gpu_native_arm().code());
}
