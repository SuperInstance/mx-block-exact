//! # mx-block-exact
//!
//! Decode OCP MX v1.1 blocks into `dyadic-exact` values, apply the CertiSum
//! row bound, and recompute every output the bound does not certify.
//!
//! A receipt names format, scale type, block size, rounding, and the bound.
//! `native-exact-sufficient` means `T-bar < 2^24` and the exponent guards
//! hold. Otherwise the class is `recompute-required`. A native result is
//! accepted only when it equals the named binary32 target. Failure to
//! certify is not a wrong result.
//!
//! This release is the CPU decode and bound. The GPU native arm is a later
//! measurement and is recorded as `CouldNotLook`.
//!
//! ```
//! use mx_block_exact::cert::{certify_output, verify_receipt, Class};
//! use mx_block_exact::fixture::fixture_a;
//!
//! let (fmt, left, right) = fixture_a();
//! let receipt = certify_output(fmt, &left, &right, None, None, None).unwrap();
//! assert_eq!(receipt.class, Class::NativeExactSufficient);
//! assert_eq!(receipt.exact_t, Some(128));
//! assert_eq!(receipt.target_f32_bits, 0x4200_0000);
//! assert!(verify_receipt(&mx_block_exact::cert::render_receipt(&receipt)).accepted());
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bound;
pub mod cert;
pub mod fixture;
pub mod mx;

pub use cert::{certify_output, verify_receipt, Class, Counts, Receipt};
pub use mx::{Block, ElemFormat};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
