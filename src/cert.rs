//! Receipt for one GEMM output, and for a checked set of outputs.
//!
//! The receipt names format, scale type, block size, rounding, and the
//! CertiSum row bound. It never treats a bare "IEEE" label as a spec.
//! A native result is accepted only when its bits equal the named target.
//! Failure to certify is recorded as `recompute-required`, not as a wrong
//! result.

use crate::bound::{bound_output, Bound, BoundError};
use crate::mx::{decode_row, Block, DecodeError, ElemFormat};
use determinism_cert::cert;
use determinism_cert::json::Json;
use dyadic_exact::{downcast, gemm, Dyadic};
use float_rounding_cert::spec::{refuses_overclaim, SchedulePin, Spec};
use honest_core::{Refusal, Sha256, Verdict};

/// Rounding named on every receipt. The target is the correctly rounded
/// binary32 value of the exact sum, ties to even.
pub const ROUNDING: &str = "roundTiesToEven-binary32";
/// Bound named on every receipt.
pub const BOUND_NAME: &str = "CertiSum-row-B_row";
/// Packing named on every receipt. Logical codes, not a physical layout.
pub const PACKING: &str = "logical-codes";

/// Exactness class of one output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// `T-bar < 2^24` and the exponent guards hold.
    NativeExactSufficient,
    /// The sufficient condition did not hold. The exact sum is the result.
    RecomputeRequired,
}

impl Class {
    /// Wire name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::NativeExactSufficient => "native-exact-sufficient",
            Self::RecomputeRequired => "recompute-required",
        }
    }
}

/// Why a receipt could not be issued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CertError {
    /// Decode refused the block.
    Decode(DecodeError),
    /// The bound refused the rows.
    Bound(BoundError),
    /// Exact recompute overflowed or the lengths disagreed.
    Exact,
    /// The named spec was incomplete or overclaimed.
    Spec(&'static str),
    /// The determinism certificate could not be issued.
    Determinism(String),
}

impl From<DecodeError> for CertError {
    fn from(e: DecodeError) -> Self {
        Self::Decode(e)
    }
}

/// One output receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// Element format name.
    pub format: String,
    /// Scale type name.
    pub scale_type: String,
    /// Scaling block size.
    pub block_size: usize,
    /// Named packing.
    pub packing: String,
    /// Named rounding.
    pub rounding: String,
    /// Named bound.
    pub bound: String,
    /// Exactness class.
    pub class: Class,
    /// Exact `T`, when the integer bound was formed.
    pub exact_t: Option<u128>,
    /// Row bound `T-bar`, when the integer bound was formed.
    pub t_bar: Option<u128>,
    /// `lambda` exponent, when both units are powers of two.
    pub lambda_exp: Option<i32>,
    /// Whether the exponent guards held.
    pub guards_hold: Option<bool>,
    /// Exact sum, printed as `mantissa*2^exponent`.
    pub exact_sum: String,
    /// Correctly rounded binary32 bits of the exact sum.
    pub target_f32_bits: u32,
    /// Whether that downcast was inexact.
    pub target_inexact: bool,
    /// Determinism verdict re-derived for the named target bits.
    pub determinism_decision: String,
    /// A native result is accepted only when it equals the target.
    pub native_accepted: Option<bool>,
    /// Failure to certify is not a wrong result.
    pub wrong_result: bool,
    /// GPU native arm. This release did not measure it.
    pub gpu_native: &'static str,
}

/// Counts for a checked set of outputs. Every rate keeps its denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    /// Outputs whose sufficient condition held.
    pub certified_outputs: usize,
    /// Outputs whose sufficient condition failed and were recomputed.
    pub repaired_outputs: usize,
    /// Outputs checked.
    pub outputs_checked: usize,
}

impl Counts {
    /// `certified_outputs/outputs_checked`.
    pub fn certified_rate(self) -> String {
        format!("{}/{}", self.certified_outputs, self.outputs_checked)
    }

    /// `repaired_outputs/outputs_checked`.
    pub fn repaired_rate(self) -> String {
        format!("{}/{}", self.repaired_outputs, self.outputs_checked)
    }
}

/// Named spec for one format. The format field carries scale type and block size.
pub fn named_spec(fmt: ElemFormat) -> Spec {
    Spec {
        format: format!(
            "{} scale {} block {}",
            fmt.name(),
            fmt.scale_type(),
            fmt.block_size()
        ),
        rounding: ROUNDING.into(),
        fma: "not-assumed".into(),
        schedule: SchedulePin::Unpinned,
        accumulator: "binary32-if-sufficient-else-dyadic-exact".into(),
        exceptional_policy: "nan-scale-refused".into(),
        reference_relation: "bit-identity-with-named-target".into(),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn target_digest(bits: u32) -> String {
    sha256_hex(&bits.to_le_bytes())
}

fn device(id: &str, platform: &str, digest: &str) -> Json {
    Json::Obj(vec![
        ("id".into(), Json::Str(id.into())),
        ("platform".into(), Json::Str(platform.into())),
        ("output_sha256".into(), Json::Str(digest.into())),
    ])
}

/// Issue and re-verify a bitwise determinism certificate for the named target.
/// The stored verdict is not trusted: `verify` re-derives it.
pub fn determinism_decision(target_bits: u32) -> Result<String, CertError> {
    let digest = target_digest(target_bits);
    let body = Json::Obj(vec![
        (
            "claim".into(),
            Json::Obj(vec![
                ("class".into(), Json::Str("bitwise".into())),
                ("bound".into(), Json::Null),
            ]),
        ),
        (
            "artefact".into(),
            Json::Obj(vec![
                ("name".into(), Json::Str("mx-block-exact-target".into())),
                ("dtype".into(), Json::Str("bytes".into())),
                ("count".into(), Json::Int(4)),
                ("by_construction".into(), Json::Bool(true)),
            ]),
        ),
        ("fixture_kind".into(), Json::Str("synthetic".into())),
        (
            "devices".into(),
            Json::Arr(vec![
                device("exact-oracle", "cpu-dyadic-exact", &digest),
                device("named-target", "certificate", &digest),
            ]),
        ),
    ]);
    let (envelope, _) = cert::issue(&body).map_err(CertError::Determinism)?;
    let report = cert::verify(&envelope);
    if !report.ok {
        return Err(CertError::Determinism(report.errors.join("; ")));
    }
    report
        .decision
        .ok_or_else(|| CertError::Determinism("verifier returned no decision".into()))
}

fn exact_sum_text(sum: Dyadic) -> String {
    sum.to_string()
}

/// Certify one GEMM output. `native_bits`, when present, is accepted only
/// when it equals the named target.
pub fn certify_output(
    fmt: ElemFormat,
    left: &[Block],
    right: &[Block],
    left_tensor: Option<u32>,
    right_tensor: Option<u32>,
    native_bits: Option<u32>,
) -> Result<Receipt, CertError> {
    let spec = named_spec(fmt);
    if let Some(missing) = spec.missing_field() {
        return Err(CertError::Spec(missing));
    }
    if spec.format.to_ascii_lowercase().contains("ieee") {
        return Err(CertError::Spec("format names IEEE without the MX fields"));
    }

    let left_row = decode_row(fmt, left, left_tensor)?;
    let right_row = decode_row(fmt, right, right_tensor)?;
    let sum = gemm::exact_dot(&left_row, &right_row).map_err(|_| CertError::Exact)?;
    let rounded = downcast::to_f32_bits(&sum);

    let bound = bound_output(fmt, left, right, left_tensor, right_tensor);
    let (class, exact_t, t_bar, lambda_exp, guards_hold) = match bound {
        Ok(Bound {
            exact_t,
            t_bar,
            lambda_exp,
            guards_hold,
            sufficient,
            ..
        }) => {
            let class = if sufficient {
                Class::NativeExactSufficient
            } else {
                Class::RecomputeRequired
            };
            (
                class,
                Some(exact_t),
                Some(t_bar),
                Some(lambda_exp),
                Some(guards_hold),
            )
        }
        Err(BoundError::Unsound) => return Err(CertError::Bound(BoundError::Unsound)),
        Err(_) => (Class::RecomputeRequired, None, None, None, None),
    };

    let decision = determinism_decision(rounded.value)?;
    let native_accepted = native_bits.map(|bits| bits == rounded.value);
    let receipt = Receipt {
        format: fmt.name().into(),
        scale_type: fmt.scale_type().into(),
        block_size: fmt.block_size(),
        packing: PACKING.into(),
        rounding: ROUNDING.into(),
        bound: BOUND_NAME.into(),
        class,
        exact_t,
        t_bar,
        lambda_exp,
        guards_hold,
        exact_sum: exact_sum_text(sum),
        target_f32_bits: rounded.value,
        target_inexact: rounded.inexact,
        determinism_decision: decision,
        native_accepted,
        wrong_result: false,
        gpu_native: "CouldNotLook",
    };
    let text = render_receipt(&receipt);
    if let Some(reason) = refuses_overclaim(&text) {
        return Err(CertError::Spec(reason));
    }
    Ok(receipt)
}

/// Render a receipt as `key=value` lines.
pub fn render_receipt(receipt: &Receipt) -> String {
    let mut lines = vec![
        "mx-block-exact/0.1.0".to_string(),
        format!("format={}", receipt.format),
        format!("scale_type={}", receipt.scale_type),
        format!("block_size={}", receipt.block_size),
        format!("packing={}", receipt.packing),
        format!("rounding={}", receipt.rounding),
        format!("bound={}", receipt.bound),
        "bound_threshold=2^24".to_string(),
        "exponent_guards=2^-126<=lambda<=2^103".to_string(),
        format!("class={}", receipt.class.name()),
        format!("exact_sum={}", receipt.exact_sum),
        format!("target_f32_bits=0x{:08x}", receipt.target_f32_bits),
        format!("target_inexact={}", receipt.target_inexact),
        format!("determinism_decision={}", receipt.determinism_decision),
        format!("wrong_result={}", receipt.wrong_result),
        format!("gpu_native={}", receipt.gpu_native),
    ];
    if let Some(t) = receipt.exact_t {
        lines.push(format!("exact_t={t}"));
    }
    if let Some(t) = receipt.t_bar {
        lines.push(format!("t_bar={t}"));
    }
    if let Some(e) = receipt.lambda_exp {
        lines.push(format!("lambda_exp={e}"));
    }
    if let Some(g) = receipt.guards_hold {
        lines.push(format!("guards_hold={g}"));
    }
    match receipt.native_accepted {
        Some(v) => lines.push(format!("native_accepted={v}")),
        None => lines.push("native_accepted=none".into()),
    }
    lines.push(String::new());
    lines.join("\n")
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    text.lines().find_map(|line| line.strip_prefix(&prefix))
}

fn expected_scale_and_block(format: &str) -> Option<(&'static str, usize)> {
    match format {
        "MXFP4-E2M1" | "MXFP6-E2M3" | "MXFP6-E3M2" | "MXFP8-E4M3" | "MXFP8-E5M2" | "MXINT8" => {
            Some(("UE8M0", 32))
        }
        "NVFP4-E2M1" => Some(("E4M3", 16)),
        _ => None,
    }
}

/// Verify a rendered receipt. A receipt that omits scale type or block size
/// does not verify. The determinism decision is re-derived from the target bits.
pub fn verify_receipt(text: &str) -> Verdict {
    if let Some(_reason) = refuses_overclaim(text) {
        return Verdict::refuse(Refusal::UncertifiedClaim);
    }
    let required = [
        "format",
        "scale_type",
        "block_size",
        "packing",
        "rounding",
        "bound",
        "class",
        "exact_sum",
        "target_f32_bits",
        "determinism_decision",
    ];
    for key in required {
        match field(text, key) {
            Some(value) if !value.is_empty() => {}
            _ => return Verdict::refuse(Refusal::Malformed),
        }
    }
    let format = field(text, "format").unwrap_or("");
    let scale = field(text, "scale_type").unwrap_or("");
    let block = field(text, "block_size").unwrap_or("");
    let Some((want_scale, want_block)) = expected_scale_and_block(format) else {
        return Verdict::refuse(Refusal::Malformed);
    };
    if scale != want_scale || block != want_block.to_string() {
        return Verdict::refuse(Refusal::Inconsistent);
    }
    let rounding = field(text, "rounding").unwrap_or("");
    let bound = field(text, "bound").unwrap_or("");
    if rounding != ROUNDING || bound != BOUND_NAME {
        return Verdict::refuse(Refusal::Inconsistent);
    }
    let class = field(text, "class").unwrap_or("");
    if class != Class::NativeExactSufficient.name() && class != Class::RecomputeRequired.name() {
        return Verdict::refuse(Refusal::Malformed);
    }
    let bits_text = field(text, "target_f32_bits").unwrap_or("");
    let Some(hex) = bits_text.strip_prefix("0x") else {
        return Verdict::refuse(Refusal::Malformed);
    };
    let Ok(bits) = u32::from_str_radix(hex, 16) else {
        return Verdict::refuse(Refusal::Malformed);
    };
    let Ok(derived) = determinism_decision(bits) else {
        return Verdict::refuse(Refusal::Inconsistent);
    };
    if field(text, "determinism_decision") != Some(derived.as_str()) {
        return Verdict::refuse(Refusal::Inconsistent);
    }
    if derived != "PASS" {
        return Verdict::refuse(Refusal::Inconsistent);
    }
    Verdict::Accept
}

/// Count certified and repaired outputs. Failure to certify increments
/// `repaired_outputs` and does not mark a wrong result.
pub fn count_receipts(receipts: &[Receipt]) -> Counts {
    let certified_outputs = receipts
        .iter()
        .filter(|r| r.class == Class::NativeExactSufficient)
        .count();
    let repaired_outputs = receipts
        .iter()
        .filter(|r| r.class == Class::RecomputeRequired)
        .count();
    Counts {
        certified_outputs,
        repaired_outputs,
        outputs_checked: receipts.len(),
    }
}

/// Direct `dyadic-exact` sum of two decoded rows. The kill compares this
/// with the receipt's exact recompute.
pub fn direct_sum(
    fmt: ElemFormat,
    left: &[Block],
    right: &[Block],
    left_tensor: Option<u32>,
    right_tensor: Option<u32>,
) -> Result<Dyadic, CertError> {
    let left_row = decode_row(fmt, left, left_tensor)?;
    let right_row = decode_row(fmt, right, right_tensor)?;
    gemm::exact_dot(&left_row, &right_row).map_err(|_| CertError::Exact)
}

/// GPU native arm on this card. Not measured in this release.
pub fn gpu_native_arm() -> Verdict {
    Verdict::CouldNotLook
}
