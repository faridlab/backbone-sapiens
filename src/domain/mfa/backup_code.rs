//! Backup codes: the one-time codes a person keeps on paper for the day their
//! authenticator app is gone.
//!
//! A batch is ten codes of ten characters from a 32-letter alphabet without
//! the look-alikes `0 O 1 I`, so each code carries 50 bits and reads aloud
//! without ambiguity. The codes are shown once, when minted; only a salted
//! argon2id hash of each is stored, and each verifies once.

use rand::Rng;
use zeroize::Zeroize;

/// Codes in a batch.
pub const BACKUP_CODE_COUNT: usize = 10;
/// Characters in a code.
pub const BACKUP_CODE_LEN: usize = 10;
/// The letters a code is made of: digits and capitals without `0`, `1`, `I`
/// and `O`, which read as one another.
pub const BACKUP_CODE_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// A backup code in its canonical form: ten characters of
/// [`BACKUP_CODE_ALPHABET`]. Wiped when dropped and never printed by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct BackupCode(String);

/// Why text is not a backup code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BackupCodeError {
    /// Not ten characters of the alphabet once separators are removed.
    #[error("a backup code is ten letters and digits")]
    Malformed,
}

impl BackupCode {
    /// A new random code from `rng`.
    pub fn generate(rng: &mut impl Rng) -> Self {
        let code = (0..BACKUP_CODE_LEN)
            .map(|_| char::from(BACKUP_CODE_ALPHABET[rng.gen_range(0..BACKUP_CODE_ALPHABET.len())]))
            .collect();
        Self(code)
    }

    /// A batch of [`BACKUP_CODE_COUNT`] distinct codes from `rng`.
    pub fn generate_batch(rng: &mut impl Rng) -> Vec<Self> {
        let mut batch: Vec<Self> = Vec::with_capacity(BACKUP_CODE_COUNT);
        while batch.len() < BACKUP_CODE_COUNT {
            let code = Self::generate(rng);
            if !batch.contains(&code) {
                batch.push(code);
            }
        }
        batch
    }

    /// Parse what a person typed: case is ignored, and spaces and hyphens
    /// (`ABCDE-FGHJK`) are separators, not part of the code.
    ///
    /// # Errors
    /// [`BackupCodeError::Malformed`] unless ten alphabet characters remain.
    pub fn parse(input: &str) -> Result<Self, BackupCodeError> {
        let code: String = input
            .chars()
            .filter(|c| *c != ' ' && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let well_formed = code.len() == BACKUP_CODE_LEN
            && code.bytes().all(|b| BACKUP_CODE_ALPHABET.contains(&b));
        if well_formed {
            Ok(Self(code))
        } else {
            Err(BackupCodeError::Malformed)
        }
    }

    /// The code's ten characters: what is hashed, and what its owner is shown.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Drop for BackupCode {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for BackupCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackupCode(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_is_ten_distinct_codes_of_ten_readable_characters() {
        let batch = BackupCode::generate_batch(&mut rand::thread_rng());
        assert_eq!(batch.len(), BACKUP_CODE_COUNT);
        for code in &batch {
            assert_eq!(code.as_str().len(), BACKUP_CODE_LEN);
            assert!(
                code.as_str()
                    .bytes()
                    .all(|b| BACKUP_CODE_ALPHABET.contains(&b)),
                "{}",
                code.as_str()
            );
            assert!(!code.as_str().contains(['0', '1', 'I', 'O']));
        }
        for (i, a) in batch.iter().enumerate() {
            assert!(
                batch.iter().skip(i + 1).all(|b| a != b),
                "codes in a batch are distinct"
            );
        }
    }

    #[test]
    fn the_alphabet_is_thirty_two_distinct_characters() {
        let mut letters = BACKUP_CODE_ALPHABET.to_vec();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), 32);
    }

    #[test]
    fn typed_codes_are_normalised() {
        let canonical = BackupCode::parse("ABCDE23456").expect("well formed");
        assert_eq!(BackupCode::parse("abcde-23456"), Ok(canonical.clone()));
        assert_eq!(BackupCode::parse(" ABCDE 23456 "), Ok(canonical));
    }

    #[test]
    fn malformed_codes_are_refused() {
        for bad in [
            "",
            "ABCDE2345",
            "ABCDE234567",
            "ABCDE2345O",
            "ABCDE23451",
            "ABCDE2345!",
            "ÄBCDE23456",
        ] {
            assert_eq!(
                BackupCode::parse(bad),
                Err(BackupCodeError::Malformed),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_code_never_prints_itself() {
        let code = BackupCode::parse("ABCDE23456").expect("well formed");
        assert_eq!(format!("{code:?}"), "BackupCode(..)");
    }
}
