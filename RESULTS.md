# Results — mx-block-exact 0.1.0

Run: 2027-01-01
Host: CPU only
Pre-registration sha256: `df406b4fa8afbff0dc3c5f9a0c16f47db6fa3a644ad9e07ec87e376c28d976c3`
The hash was frozen before the first `cargo test`. The fixtures were not re-tuned.

## Gates

| gate | result |
|---|---|
| `cargo test` on rustc 1.99.1 | 19/19 |
| `cargo +1.75.0 test` | 19/19 |
| `cargo clippy --all-targets -- -D warnings` on 1.99.1 | clean |
| `cargo +1.101.0 clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |

The 19 tests are 6 certificate tests, 6 decode tests, 5 kill tests, and 2 doctests. CI runs `cargo test --all-targets`, which does not run the 2 doctests.

## Frozen fixtures

`cargo run --quiet` printed:

```text
fixture A class=native-exact-sufficient exact_t=128 t_bar=128 lambda_exp=-2 guards_hold=true exact_sum=1*2^5 target_f32_bits=0x42000000 target_inexact=false verify=ACCEPT
fixture B class=recompute-required exact_t=77309415936 t_bar=77309415936 lambda_exp=-2 guards_hold=true exact_sum=150994953*2^7 target_f32_bits=0x50900001 target_inexact=true verify=ACCEPT
certified_outputs/outputs_checked=1/2
repaired_outputs/outputs_checked=1/2
gpu_native=COULD-NOT-LOOK
```

Fixture A exact sum is 32, which is exactly `0x42000000`.
Fixture B exact sum is 19327353984. The correctly rounded binary32 value is 19327354880, bits `0x50900001`, and the downcast is inexact. The receipt still names that target.

## Kills

| kill | result |
|---|---|
| K1 sufficient condition accepts fixture B | HELD, 0/1 accepted |
| K2 exact recompute disagrees with direct `dyadic-exact` sum | HELD, 0/2 disagreements |
| K3 certificate omitting scale type or block size verifies | HELD, 0/2 omissions verified |

K1 denominator: fixture B is 1 output, and the sufficient condition accepted 0/1.
K2 denominator: fixtures A and B are 2 outputs, and the recompute matched the direct sum on 2/2.
K3 denominator: two omitted-field receipts, and 0/2 verified. The complete fixture A receipt verified 1/1.

## Counts

On the two-output campaign:

- certified_outputs/outputs_checked = 1/2
- repaired_outputs/outputs_checked = 1/2

Failure to certify fixture B is recorded as `recompute-required`. `wrong_result=false`.

## Not measured

- GPU native MXFP4 arm on the RTX 4050: CouldNotLook. No kernel was launched.
- Qwen3-8B training across MI350X and GB200: out of scope.
- CertiSum's reported 99.2% and latency figures were not re-measured. The paper does not print the raw GEMM-output denominator for 99.2%.

Nothing was published in that session. Subsequently published on crates.io (max 0.1.0 at this prose correction).
