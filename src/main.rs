//! Run the pre-registered fixtures and print receipts with denominators.

#![forbid(unsafe_code)]

use mx_block_exact::cert::{
    certify_output, count_receipts, gpu_native_arm, render_receipt, verify_receipt,
};
use mx_block_exact::fixture::{fixture_a, fixture_b};

fn main() {
    let mut receipts = Vec::new();
    for (name, fixture) in [("fixture-a", fixture_a()), ("fixture-b", fixture_b())] {
        let (fmt, left, right) = fixture;
        let receipt = certify_output(fmt, &left, &right, None, None, None)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let text = render_receipt(&receipt);
        let verdict = verify_receipt(&text);
        println!("fixture={name}");
        print!("{text}");
        println!("verify={}", verdict.code());
        receipts.push(receipt);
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
