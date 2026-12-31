//! No log statement of the module names a field that holds personal data or a secret.
//!
//! The log lines of the hook triggers are generated from the `log(...)` actions in `schema/hooks`,
//! and most of them need a rare write to run, so this reads the source instead of running it.
//! `log_privacy_live.rs` captures what the sign-in flows really write.

use std::path::Path;

/// Names that may not be handed to a log statement. Where one is needed, log the row's id: the row
/// has the value.
const PRIVATE: &[&str] = &[
    "email",
    "old_email",
    "new_email",
    "saml_email",
    "saml_user_id",
    "provider_user_id",
    "to",
    "username",
    "first_name",
    "last_name",
    "display_name",
    "phone",
    "phone_number",
    "ip",
    "ip_address",
    "source_ip",
    "user_agent",
    "device_name",
    "device_fingerprint",
    "file_url",
    "url",
    "otp",
    "code",
    "token",
    "token_hash",
    "password",
    "password_hash",
    "secret",
    // Free text: people write names in it, and an error text can repeat an address.
    "reason",
    "termination_reason",
    "revoked_reason",
    "justification",
    "resolution_note",
    "error_message",
    "last_error",
];

const LEVELS: &[&str] = &["trace!(", "debug!(", "info!(", "warn!(", "error!("];

fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read a source folder") {
        let path = entry.expect("read an entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// The arguments of a macro call, from after its opening parenthesis to the closing one.
fn arguments(rest: &str) -> &str {
    let (mut depth, mut in_text, mut escaped) = (1, false, false);
    for (at, c) in rest.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_text => escaped = true,
            '"' => in_text = !in_text,
            '(' if !in_text => depth += 1,
            ')' if !in_text => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return &rest[..at];
        }
    }
    rest
}

/// The words of a log statement that name a value: identifiers, column names such as `"email"`,
/// and names inside `{...}` of the message; not the words of the message itself.
fn named_values(arguments: &str) -> Vec<String> {
    let mut code = String::new();
    for (n, part) in arguments.split('"').enumerate() {
        let is_text = n % 2 == 1;
        if !is_text || !part.contains(' ') {
            code.push_str(part);
        } else {
            for hole in part.split('{').skip(1) {
                code.push(' ');
                code.push_str(hole.split(['}', ':']).next().unwrap_or_default());
            }
        }
        code.push(' ');
    }
    code.split(|c: char| !c.is_alphanumeric() && c != '_')
        .map(str::to_string)
        .collect()
}

#[test]
fn no_log_statement_names_a_private_field() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let (mut statements, mut found) = (0, Vec::new());
    for file in files {
        let source = std::fs::read_to_string(&file).expect("read a source file");
        for level in LEVELS {
            for (at, _) in source.match_indices(level) {
                statements += 1;
                for name in named_values(arguments(&source[at + level.len()..])) {
                    // The generated handlers log their error code as `code`; it is a constant.
                    let is_error_code = name == "code" && source[at..].starts_with("error!(error");
                    if PRIVATE.contains(&name.as_str()) && !is_error_code {
                        let line = source[..at].lines().count();
                        found.push(format!("{}:{line}: {name}", file.display()));
                    }
                }
            }
        }
    }
    assert!(statements > 200, "only {statements} log statements found");
    assert!(
        found.is_empty(),
        "{} log fields hold personal data or a secret:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn the_debug_text_of_a_type_that_carries_a_secret_or_an_address_leaves_it_out() {
    use backbone_sapiens::application::service::{
        EnrolmentStart, IssuedChallenge, IssuedTrustKey, MfaProof, RefreshTokenOwner,
    };
    use backbone_sapiens::infrastructure::auth::jwt::Claims;

    let private = || "private-value".to_string();
    let texts = [
        format!("{:?}", MfaProof::Code(private())),
        format!("{:?}", MfaProof::BackupCode(private())),
        format!(
            "{:?}",
            EnrolmentStart {
                device_id: uuid::Uuid::nil(),
                secret: private(),
                otpauth_url: private(),
            }
        ),
        format!(
            "{:?}",
            IssuedChallenge {
                token: private(),
                expires_in: 60,
            }
        ),
        format!(
            "{:?}",
            RefreshTokenOwner {
                session_id: uuid::Uuid::nil(),
                user_id: uuid::Uuid::nil(),
                email: private(),
            }
        ),
        format!(
            "{:?}",
            IssuedTrustKey {
                key_id: uuid::Uuid::nil(),
                key: private(),
                scope: "scope".into(),
                expires_at: chrono::Utc::now(),
            }
        ),
        format!(
            "{:?}",
            Claims {
                sub: "a-user-id".into(),
                exp: 2,
                iat: 1,
                iss: "issuer".into(),
                aud: "audience".into(),
                roles: Vec::new(),
                email: private(),
                sid: None,
            }
        ),
    ];
    for text in texts {
        assert!(!text.contains("private-value"), "{text}");
    }
}

/// The engine writes the parameters of an `audit_log` step to the log, whole.
#[test]
fn no_audit_step_of_a_workflow_names_a_private_field() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema/workflows");
    let (mut steps, mut found) = (0, Vec::new());
    for entry in std::fs::read_dir(folder).expect("the workflows") {
        let path = entry.expect("read an entry").path();
        let source = std::fs::read_to_string(&path).expect("read a workflow");
        let mut in_audit = false;
        for (n, line) in source.lines().enumerate() {
            let line = line.trim();
            if line.starts_with("action: audit_log") {
                in_audit = true;
                steps += 1;
            } else if line.starts_with("- name:") || line.starts_with("on_success:") {
                in_audit = false;
            } else if in_audit {
                let name = line.split(':').next().unwrap_or_default();
                let name = name.trim_start_matches("original_");
                // A fixed text, or `reason: "{{ validation_error }}"`, is the module's own.
                let is_own_text = !line.contains("{{") || line.contains("validation_error");
                let private =
                    PRIVATE.contains(&name) || matches!(name, "blocked_ip" | "resolution_notes");
                if private && !is_own_text {
                    found.push(format!("{}:{}: {line}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(steps > 20, "the scan reads the steps: {steps}");
    assert!(found.is_empty(), "{}", found.join("\n"));
}
