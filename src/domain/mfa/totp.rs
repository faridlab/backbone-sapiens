//! Time-based one-time passwords (RFC 6238 over the HOTP of RFC 4226).
//!
//! The parameters are the ones every authenticator app reads by default:
//! HMAC-SHA1, a 30-second step and 6 digits. SHA-1 is kept for that
//! compatibility, not for collision resistance: HOTP only needs HMAC-SHA1 to be
//! a pseudo-random function, which it still is (RFC 4226, appendix A).
//!
//! A code is accepted for the current step and one step either side, so a phone
//! clock that drifts up to 30 seconds still signs in. A code is accepted only
//! for a step later than the last one the device accepted, so a code someone
//! watched being typed cannot be used again within its window.

use hmac::{Hmac, Mac};
use rand::RngCore;
use sha1::Sha1;
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

/// Seconds per time step (RFC 6238 `X`).
pub const STEP_SECONDS: u64 = 30;
/// Digits in a code.
pub const DIGITS: u32 = 6;
/// Steps accepted either side of the current one.
pub const WINDOW_STEPS: u64 = 1;
/// Bytes of a seed the module mints: 160 bits, the HMAC-SHA1 block-friendly
/// length RFC 4226 recommends.
pub const SEED_LEN: usize = 20;

/// The RFC 4648 base32 alphabet authenticator apps read seeds in.
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A TOTP seed. Its bytes are wiped when it is dropped and never printed.
pub struct TotpSeed(Vec<u8>);

/// Why bytes or text do not make a seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TotpSeedError {
    /// Fewer than 16 bytes (128 bits, the RFC 4226 minimum).
    #[error("a TOTP seed needs at least 16 bytes")]
    TooShort,
    /// The text is not RFC 4648 base32.
    #[error("the TOTP seed is not base32")]
    NotBase32,
}

impl TotpSeed {
    /// A new random seed of [`SEED_LEN`] bytes from `rng`.
    pub fn generate(rng: &mut impl RngCore) -> Self {
        let mut bytes = vec![0u8; SEED_LEN];
        rng.fill_bytes(&mut bytes);
        Self(bytes)
    }

    /// A seed over `bytes` (an opened stored seed, or a test vector).
    ///
    /// # Errors
    /// [`TotpSeedError::TooShort`] under 16 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TotpSeedError> {
        if bytes.len() < 16 {
            return Err(TotpSeedError::TooShort);
        }
        Ok(Self(bytes.to_vec()))
    }

    /// A seed from its base32 text, as an authenticator app shows it
    /// (case and spaces ignored, padding optional).
    ///
    /// # Errors
    /// [`TotpSeedError::NotBase32`] or [`TotpSeedError::TooShort`].
    pub fn from_base32(text: &str) -> Result<Self, TotpSeedError> {
        Self::from_bytes(&base32_decode(text).ok_or(TotpSeedError::NotBase32)?)
    }

    /// The seed's bytes, to seal for storage. Never log them.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    /// The seed as unpadded base32, the form an authenticator app is given.
    #[must_use]
    pub fn to_base32(&self) -> String {
        base32_encode(&self.0)
    }

    /// The code of `step`.
    #[must_use]
    pub fn code_at_step(&self, step: u64) -> TotpCode {
        TotpCode(hotp(&self.0, step, DIGITS))
    }
}

impl Drop for TotpSeed {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for TotpSeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TotpSeed(..)")
    }
}

/// A six-digit code as a person typed it, parsed once at the boundary.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TotpCode(u32);

/// Why text is not a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TotpCodeError {
    /// Not exactly six digits (spaces aside).
    #[error("a code is six digits")]
    Malformed,
}

impl TotpCode {
    /// Parse `input`: six ASCII digits; spaces are ignored, since apps show
    /// codes as `123 456`.
    ///
    /// # Errors
    /// [`TotpCodeError::Malformed`] for anything else.
    pub fn parse(input: &str) -> Result<Self, TotpCodeError> {
        let mut value: u32 = 0;
        let mut count: u32 = 0;
        for c in input.chars().filter(|c| *c != ' ') {
            let digit = c.to_digit(10).ok_or(TotpCodeError::Malformed)?;
            count += 1;
            if count > DIGITS {
                return Err(TotpCodeError::Malformed);
            }
            value = value * 10 + digit;
        }
        if count == DIGITS {
            Ok(Self(value))
        } else {
            Err(TotpCodeError::Malformed)
        }
    }

    /// The code as six digits, zero-padded.
    #[must_use]
    pub fn as_digits(&self) -> String {
        format!("{:06}", self.0)
    }
}

impl std::fmt::Debug for TotpCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TotpCode(..)")
    }
}

/// Why a well-formed code is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpRejection {
    /// It is not the code of any step in the window.
    Mismatch,
    /// It is the code of a step the device already accepted a code for (or an
    /// earlier one): a replay.
    Replayed,
}

/// The time step `unix_seconds` falls in.
#[must_use]
pub fn step_at(unix_seconds: u64) -> u64 {
    unix_seconds / STEP_SECONDS
}

/// Check `code` against `seed` at `now_unix`, given the last step the device
/// accepted (`None` when it never accepted one). Answers the step the code
/// belongs to, which the caller stores as the new last-used step.
///
/// All steps of the window are computed and compared in constant time, so the
/// answer's timing does not tell which step matched.
///
/// # Errors
/// [`TotpRejection::Mismatch`] when no step of the window has this code,
/// [`TotpRejection::Replayed`] when the matching step is not later than
/// `last_used_step`.
pub fn verify(
    seed: &TotpSeed,
    code: TotpCode,
    now_unix: u64,
    last_used_step: Option<u64>,
) -> Result<u64, TotpRejection> {
    let current = step_at(now_unix);
    let first = current.saturating_sub(WINDOW_STEPS);
    let last = current.saturating_add(WINDOW_STEPS);
    let mut matched: Option<u64> = None;
    for step in first..=last {
        let candidate = seed.code_at_step(step);
        if bool::from(candidate.0.to_be_bytes().ct_eq(&code.0.to_be_bytes())) {
            // The latest matching step wins; two steps sharing a code is a
            // one-in-a-million coincidence, and the later one is the safer to burn.
            matched = Some(step);
        }
    }
    let step = matched.ok_or(TotpRejection::Mismatch)?;
    match last_used_step {
        Some(used) if step <= used => Err(TotpRejection::Replayed),
        _ => Ok(step),
    }
}

/// The `otpauth://` URL an authenticator app scans (the Key URI format of
/// Google Authenticator, which the other apps follow).
#[must_use]
pub fn otpauth_url(seed: &TotpSeed, issuer: &str, account: &str) -> String {
    let issuer = percent_encode(issuer);
    format!(
        "otpauth://totp/{issuer}:{account}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}",
        account = percent_encode(account),
        secret = seed.to_base32(),
    )
}

/// HOTP (RFC 4226 section 5.3): HMAC-SHA1 over the big-endian counter, then
/// dynamic truncation to `digits` decimal digits.
fn hotp(key: &[u8], counter: u64, digits: u32) -> u32 {
    // HMAC takes a key of any length, so `new_from_slice` cannot fail; the
    // fallback keeps a panic off the path all the same and answers a value
    // larger than any code of `digits` digits, so nothing typed matches it.
    let Ok(mut mac) = Hmac::<Sha1>::new_from_slice(key) else {
        return u32::MAX;
    };
    mac.update(&counter.to_be_bytes());
    let digest: [u8; 20] = mac.finalize().into_bytes().into();
    let offset = usize::from(digest[19] & 0x0f);
    let binary = (u32::from(digest[offset] & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    binary % 10u32.pow(digits)
}

/// RFC 4648 base32, unpadded.
fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(
                BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize],
            ));
        }
    }
    if bits > 0 {
        out.push(char::from(
            BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize],
        ));
    }
    out
}

/// RFC 4648 base32 to bytes; case, spaces and `=` padding are ignored.
fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for c in text.chars().filter(|c| *c != ' ' && *c != '=') {
        let upper = c.to_ascii_uppercase();
        let value = u32::try_from(
            BASE32_ALPHABET
                .iter()
                .position(|a| char::from(*a) == upper)?,
        )
        .ok()?;
        buffer = ((buffer << 5) | value) & 0xffff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buffer >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

/// Percent-encode everything but the RFC 3986 unreserved characters.
fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The RFC 6238 appendix B seed for HMAC-SHA1: ASCII "12345678901234567890".
    const RFC_SEED: &[u8] = b"12345678901234567890";

    fn rfc_seed() -> TotpSeed {
        TotpSeed::from_bytes(RFC_SEED).expect("the RFC seed is 20 bytes")
    }

    /// RFC 6238 appendix B, SHA1 rows: (unix time, 8-digit TOTP). The module
    /// uses 6 digits; the 8-digit table pins the HOTP and step arithmetic and
    /// its last six digits are the 6-digit code (truncation is a modulo).
    const RFC_VECTORS: &[(u64, u32)] = &[
        (59, 94_287_082),
        (1_111_111_109, 7_081_804),
        (1_111_111_111, 14_050_471),
        (1_234_567_890, 89_005_924),
        (2_000_000_000, 69_279_037),
        (20_000_000_000, 65_353_130),
    ];

    #[test]
    fn rfc6238_sha1_vectors_at_eight_digits() {
        for (time, expected) in RFC_VECTORS {
            assert_eq!(hotp(RFC_SEED, step_at(*time), 8), *expected, "T = {time}");
        }
    }

    #[test]
    fn rfc6238_sha1_vectors_at_six_digits() {
        let seed = rfc_seed();
        for (time, expected) in RFC_VECTORS {
            assert_eq!(
                seed.code_at_step(step_at(*time)).0,
                expected % 1_000_000,
                "T = {time}"
            );
        }
    }

    #[test]
    fn rfc4226_hotp_vectors() {
        // RFC 4226 appendix D, counters 0..9.
        let expected = [
            755_224, 287_082, 359_152, 969_429, 338_314, 254_676, 287_922, 162_583, 399_871,
            520_489,
        ];
        for (counter, code) in expected.iter().enumerate() {
            assert_eq!(
                hotp(RFC_SEED, counter as u64, 6),
                *code,
                "counter {counter}"
            );
        }
    }

    #[test]
    fn a_code_of_the_current_step_is_accepted_and_answers_its_step() {
        let seed = rfc_seed();
        let now = 1_234_567_890;
        let code = seed.code_at_step(step_at(now));
        assert_eq!(verify(&seed, code, now, None), Ok(step_at(now)));
    }

    #[test]
    fn the_window_is_one_step_either_side_and_no_more() {
        let seed = rfc_seed();
        let now = 1_234_567_890;
        let current = step_at(now);
        assert_eq!(
            verify(&seed, seed.code_at_step(current - 1), now, None),
            Ok(current - 1)
        );
        assert_eq!(
            verify(&seed, seed.code_at_step(current + 1), now, None),
            Ok(current + 1)
        );
        assert_eq!(
            verify(&seed, seed.code_at_step(current - 2), now, None),
            Err(TotpRejection::Mismatch)
        );
        assert_eq!(
            verify(&seed, seed.code_at_step(current + 2), now, None),
            Err(TotpRejection::Mismatch)
        );
    }

    #[test]
    fn the_window_edges_follow_the_step_boundary() {
        let seed = rfc_seed();
        // The first and last second of one step see the same window.
        let step = 41_152_263;
        let first_second = step * STEP_SECONDS;
        let last_second = first_second + STEP_SECONDS - 1;
        let old = seed.code_at_step(step - 1);
        assert!(verify(&seed, old, first_second, None).is_ok());
        assert!(verify(&seed, old, last_second, None).is_ok());
        // One second later the step advances and the old code falls out.
        assert_eq!(
            verify(&seed, old, last_second + 1, None),
            Err(TotpRejection::Mismatch)
        );
    }

    #[test]
    fn the_window_at_the_epoch_does_not_underflow() {
        let seed = rfc_seed();
        assert_eq!(verify(&seed, seed.code_at_step(0), 0, None), Ok(0));
        assert_eq!(verify(&seed, seed.code_at_step(1), 0, None), Ok(1));
    }

    #[test]
    fn a_code_for_a_step_already_used_is_a_replay() {
        let seed = rfc_seed();
        let now = 1_234_567_890;
        let current = step_at(now);
        let code = seed.code_at_step(current);
        let used = verify(&seed, code, now, None).expect("first use is accepted");
        assert_eq!(
            verify(&seed, code, now, Some(used)),
            Err(TotpRejection::Replayed)
        );
        // Ten seconds later, still inside the window: still a replay.
        assert_eq!(
            verify(&seed, code, now + 10, Some(used)),
            Err(TotpRejection::Replayed)
        );
    }

    #[test]
    fn an_older_code_after_a_newer_one_is_a_replay() {
        let seed = rfc_seed();
        let now = 1_234_567_890;
        let current = step_at(now);
        assert_eq!(
            verify(&seed, seed.code_at_step(current - 1), now, Some(current)),
            Err(TotpRejection::Replayed)
        );
        assert_eq!(
            verify(&seed, seed.code_at_step(current + 1), now, Some(current)),
            Ok(current + 1)
        );
    }

    #[test]
    fn codes_parse_with_spaces_and_refuse_anything_else() {
        assert_eq!(
            TotpCode::parse("123456").map(|c| c.as_digits()),
            Ok("123456".into())
        );
        assert_eq!(
            TotpCode::parse("012 345").map(|c| c.as_digits()),
            Ok("012345".into())
        );
        for bad in ["", "12345", "1234567", "12a456", "١٢٣٤٥٦", "-12345"] {
            assert_eq!(
                TotpCode::parse(bad),
                Err(TotpCodeError::Malformed),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn base32_round_trips_and_matches_rfc4648() {
        // RFC 4648 section 10 vectors (unpadded).
        for (plain, encoded) in [
            ("", ""),
            ("f", "MY"),
            ("fo", "MZXQ"),
            ("foo", "MZXW6"),
            ("foob", "MZXW6YQ"),
            ("fooba", "MZXW6YTB"),
            ("foobar", "MZXW6YTBOI"),
        ] {
            assert_eq!(base32_encode(plain.as_bytes()), encoded);
            assert_eq!(base32_decode(encoded).as_deref(), Some(plain.as_bytes()));
        }
        assert_eq!(
            base32_decode("mzxw 6ytb oi======").as_deref(),
            Some(b"foobar".as_slice())
        );
        assert_eq!(base32_decode("MZ1W"), None);
    }

    #[test]
    fn a_generated_seed_is_twenty_bytes_and_thirty_two_base32_characters() {
        let seed = TotpSeed::generate(&mut rand::thread_rng());
        assert_eq!(seed.expose().len(), SEED_LEN);
        assert_eq!(seed.to_base32().len(), 32);
        let back = TotpSeed::from_base32(&seed.to_base32()).expect("round trip");
        assert_eq!(back.expose(), seed.expose());
    }

    #[test]
    fn a_seed_under_sixteen_bytes_is_refused() {
        assert_eq!(
            TotpSeed::from_bytes(&[0u8; 15]).map(|_| ()),
            Err(TotpSeedError::TooShort)
        );
    }

    #[test]
    fn the_otpauth_url_names_the_parameters_apps_read() {
        let seed = rfc_seed();
        let url = otpauth_url(&seed, "Acme Corp", "ana@example.com");
        assert_eq!(
            url,
            "otpauth://totp/Acme%20Corp:ana%40example.com?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Acme%20Corp&algorithm=SHA1&digits=6&period=30"
        );
    }

    #[test]
    fn a_seed_never_prints_its_bytes() {
        assert_eq!(format!("{:?}", rfc_seed()), "TotpSeed(..)");
    }
}
