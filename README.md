# mx-block-exact

A native MXFP4 multiply can be exact, or it can be a rounded sum whose bits
depend on the order of addition. This crate checks one output at a time.
It decodes the OCP MX v1.1 blocks, computes the CertiSum row bound, and
either records that the bound is enough for an exact native result or
recomputes the sum exactly.

The check is a CPU check. It does not run a GPU kernel, and it does not
claim that any card's MXFP4 path is exact.

## What a stranger can verify

```text
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --quiet
```

Those commands re-derive two frozen MXFP4 fixtures:

- fixture A has exact `T = 128`, below `2^24`, and the receipt class is
  `native-exact-sufficient`;
- fixture B has exact `T = 77309415936`, at least `2^24`, and the receipt
  class is `recompute-required`.

The run prints `certified_outputs/outputs_checked` and
`repaired_outputs/outputs_checked`. A result that fails the bound is
recomputed. That failure is not recorded as a wrong result.

```rust
use mx_block_exact::cert::{certify_output, render_receipt, verify_receipt, Class};
use mx_block_exact::fixture::fixture_a;

let (fmt, left, right) = fixture_a();
let receipt = certify_output(fmt, &left, &right, None, None, None).unwrap();
assert_eq!(receipt.class, Class::NativeExactSufficient);
assert_eq!(receipt.scale_type, "UE8M0");
assert_eq!(receipt.block_size, 32);
assert_eq!(receipt.target_f32_bits, 0x4200_0000);
assert!(verify_receipt(&render_receipt(&receipt)).accepted());
```

## What the receipt names

Every receipt names the element format, the scale type, the block size,
the packing, the rounding, and the bound. For the six OCP MX formats the
scale type is UE8M0 and the block size is 32. The rounding is
`roundTiesToEven` into binary32. The bound is the CertiSum row bound
`B_row`, used as `T-bar`.

The sufficient condition, re-derived from CertiSum Equation (1) and the
exponent guards in that paper, is:

- `T-bar < 2^24`
- `2^-126 <= lambda <= 2^103`

When both hold, the class is `native-exact-sufficient` and the receipt
records the correctly rounded binary32 target of the exact sum. When
either fails, the class is `recompute-required`. `dyadic-exact` then
supplies the exact sum and the same correctly rounded downcast.

A native device result is accepted only when its bits equal that named
target. This release did not measure a native MXFP4 result on the RTX
4050. That arm is `CouldNotLook`.

## Formats

| format | element | block | scale |
|---|---|---|---|
| MXFP4 | E2M1 | 32 | UE8M0 |
| MXFP6 | E2M3 or E3M2 | 32 | UE8M0 |
| MXFP8 | E4M3 or E5M2 | 32 | UE8M0 |
| MXINT8 | INT8 with implicit scale `2^-6` | 32 | UE8M0 |
| NVFP4 | E2M1 | 16 | E4M3 |

NVFP4 is not an OCP MX format. It is included because CertiSum says it
needs a format-specific bound. An E4M3 scale is not a pure power of two,
so this crate uses the smallest decoded exponent as the NVFP4 unit.

OCP MX v1.1 does not prescribe the physical layout of a block. This crate
names its packing: FP8 and INT8 are one byte per element; FP4 stores the
even element in the low nibble; FP6 is a little-endian bitstream. The
certificate path itself takes logical codes and names that packing
`logical-codes`.

## What this crate does not claim

- It does not claim a GPU MXFP4 kernel is exact.
- It does not claim CertiSum's training results. The Qwen3-8B run across
  MI350X and GB200 is out of scope.
- It does not say "IEEE" as the spec. A receipt that omits the scale type
  or the block size does not verify.
- CertiSum code was not found. The bound was re-derived from
  arXiv:2611.21584 and checked against `dyadic-exact`.

## Composition

| crate | version | role |
|---|---|---|
| `dyadic-exact` | 0.1.0 | exact decode of E2M1, FP6, and FP8, exact dot, binary32 downcast |
| `float-rounding-cert` | 0.1.0 | named-spec rule |
| `determinism-cert` | 0.1.3 | re-derived bitwise verdict for the named target |
| `honest-core` | 0.1.2 | closed refusals and SHA-256 |

`dyadic-exact` declares Rust 1.74. This crate declares Rust 1.75, because
`float-rounding-cert` 0.1.0 and `determinism-cert` 0.1.3 declare 1.75.

The crate has no third-party dependencies. `publish = false` at the 0.1.0 session. Subsequently published on crates.io (max 0.1.0 at this prose correction).

## License

MIT OR Apache-2.0.
