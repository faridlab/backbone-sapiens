# Two-factor sign-in (TOTP)

Sapiens gives every host two-factor sign-in with an authenticator app (RFC 6238
TOTP). The module owns the mechanism: enrolment, code checks, backup codes and
the sign-in challenge. The host owns the policy: who must enrol, and by when.

The rules below are declared in `schema/hooks/two_factor.hook.yaml` (ids
`MFA-1` to `MFA-10`) and `schema/hooks/mfa_device.hook.yaml`, and proved by
`tests/mfa_two_factor_live.rs` and `tests/mfa_migration_roundtrip.rs`.

## What it does

| Part | Behaviour |
|---|---|
| Codes | HMAC-SHA1, 6 digits, 30-second step (the defaults every authenticator app reads). A code is accepted for the current step and one step either side. |
| Replay | A device remembers the last step it accepted (`mfa_devices.totp_last_used_step`). A code is accepted only for a later step, by a compare-and-set, so the same code is accepted once even when two requests carry it. |
| Lockout | Each attempt is counted before its code is checked. Five refused codes in a row lock the device for 15 minutes; backup codes still work while it is locked. |
| Seed at rest | The 160-bit seed is sealed with AES-256-GCM under a key derived from `CREDENTIAL_MASTER_KEY` (the credential store's envelope encryption), bound to its user, and stored as `k1:<base64>` in `mfa_devices.secret`. `totp_secret` is never written. Without the key, enrolment and code checks fail closed (`MFA_SECRET_STORE_UNAVAILABLE`). With a different key than the one that sealed the stored seeds, enrolment fails closed too: before it writes anything it opens the newest confirmed seed, and refuses when that does not open (a system with no confirmed seed yet enrols). |
| Enrolment | Start answers the secret and an `otpauth://` URL; the device is pending. Confirming with the first code activates it, sets `user_settings.mfa_enabled`, and answers 10 backup codes once. Restarting an unconfirmed enrolment replaces it. |
| Backup codes | 10 codes of 10 characters from `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` (no `0 O 1 I`; 50 bits each). Only an argon2id hash is stored. Each verifies once. Typed input ignores case, spaces and hyphens. |
| Sign-in | A user with a confirmed authenticator never gets tokens from the password alone: `login` answers a single-use challenge (5 minutes, 5 attempts). The second step takes a code or a backup code. |
| Policy | After the password, for a user without an authenticator, the module asks the host's `MfaPolicy`. `Required` with its grace passed holds the sign-in until the user enrols (`MFA_ENROLMENT_REQUIRED`). Inside the grace the user signs in and the answer carries the grace's end. |

The `MFASetup` engine workflow is gone: enrolment is a request and an answer,
so it is plain service code. The workflow waited for an event nothing raised
and would have put the backup codes in plain text on the outbox.

## Routes

### Sign-in (on the gated public auth router, `create_public_auth_routes`)

`POST /login` `{email, password, remember_me?}` answers one of:

- `200 {access_token, refresh_token?, expires_in, mfa_enrolment_due_at?}` —
  signed in (`refresh_token` rides a cookie in cookie mode, as before).
  `mfa_enrolment_due_at` (RFC 3339) appears while a required enrolment's grace runs.
- `200 {mfa_required: true, mfa_token, expires_in: 300, methods: ["totp", "backup_code"]}` —
  the second step is needed. No token is in the body.
- `403 {error, code: "MFA_ENROLMENT_REQUIRED", enrolment_required: true, mfa_token, expires_in: 600}` —
  the host's policy requires enrolment first.

`POST /login/mfa` `{mfa_token, code}` or `{mfa_token, backup_code}` answers the
tokens exactly as `/login` does.

`POST /login/mfa/enrolment` `{mfa_token}` (an enrolment challenge) answers
`{device_id, secret, otpauth_url}`.

`POST /login/mfa/enrolment/confirm` `{mfa_token, code}` answers the tokens plus
`backup_codes: [10 strings]`.

All three are throttled per challenge and per client address. A dead
challenge (unknown, expired, used, out of attempts) answers
`401 {code: "MFA_CHALLENGE_INVALID"}`.

### Self-service (`create_mfa_routes`, mount behind authentication)

The user is always the one in the verified `AuthContext`; without it every
route answers 401.

The routes that check a code or a backup code (`/mfa/enrolment/confirm`,
`/mfa/verify`, `/mfa/backup-codes/consume`, `/mfa/backup-codes/regenerate`,
`/mfa/disable`) share one budget: 10 checks per user and 60 per client address
in 15 minutes, counted before the code is checked. Past it they answer
`429 {code: "MFA_TOO_MANY_ATTEMPTS"}` (rule `MFA-11`).

| Route | Body | Answer |
|---|---|---|
| `GET /mfa` | | `{enrolled, enrolment_pending, backup_codes_remaining}` |
| `POST /mfa/enrolment` | `{device_name?}` | `{device_id, secret, otpauth_url}` |
| `POST /mfa/enrolment/confirm` | `{code}` | `{enrolled: true, backup_codes}` |
| `POST /mfa/verify` | `{code}` | `{verified: true}` (a step-up check) |
| `POST /mfa/backup-codes/consume` | `{backup_code}` | `{verified: true, backup_codes_remaining}` |
| `POST /mfa/backup-codes/regenerate` | `{code}` | `{backup_codes}` |
| `POST /mfa/disable` | `{code}` or `{backup_code}` | `{enrolled: false}` |

Refusals answer `{error, code}`:

| Code | Status | Meaning |
|---|---|---|
| `MFA_CODE_MALFORMED` | 400 | not six digits |
| `MFA_PROOF_REQUIRED` | 400 | send a code or a backup code, exactly one |
| `MFA_CODE_INVALID` | 422 | not the authenticator's code |
| `MFA_CODE_REPLAYED` | 422 | already used |
| `MFA_BACKUP_CODE_INVALID` | 422 | malformed, unknown, used or revoked |
| `MFA_DEVICE_LOCKED` | 429 | too many refused codes; wait or use a backup code |
| `MFA_TOO_MANY_ATTEMPTS` | 429 | too many code checks from this user or address; wait |
| `MFA_NOT_ENROLLED`, `MULTIPLE_TOTP_DEVICES`, `MFA_NO_PENDING_ENROLMENT`, `MAX_DEVICES_EXCEEDED`, `DUPLICATE_DEVICE_NAME` | 409 | the state does not allow it |
| `MFA_CHALLENGE_INVALID` | 401 | the sign-in step is dead; sign in again |
| `MFA_SECRET_STORE_UNAVAILABLE` | 503 | `CREDENTIAL_MASTER_KEY` missing or wrong |

### The two-factor tables

`SapiensModule::routes()` does not mount the generic routes of
`mfa_backup_codes` or `mfa_sessions`: only the two-factor service writes them.
`SapiensModule::credential_routes()` serves them read-only, on
`mfa_backup_code:read` and `mfa_session:read` (the module-wide `sapiens:read`
does not reach them).

## Service API

`SapiensModule::mfa_service` (`MfaService`) has `start_enrolment`,
`confirm_enrolment`, `verify_code`, `consume_backup_code`,
`regenerate_backup_codes`, `disable`, `is_enrolled` and `status`.
`AuthService::login(email, password, remember_me, &ClientInfo)` answers a
`LoginOutcome` (`Tokens`, `MfaRequired`, `MfaEnrolmentRequired`);
`complete_mfa_login`, `start_mfa_enrolment_login` and
`complete_mfa_enrolment_login` finish a held sign-in.

## The host's part

```rust
struct StaffPolicy { rollout: DateTime<Utc> }

#[async_trait::async_trait]
impl MfaPolicy for StaffPolicy {
    async fn requirement(&self, who: &MfaSubject<'_>) -> Result<MfaRequirement, MfaPolicyError> {
        if who.roles.iter().any(|r| r == "admin" || r == "owner") {
            Ok(MfaRequirement::Required { grace_until: Some(self.rollout + Duration::days(30)) })
        } else {
            Ok(MfaRequirement::Optional)
        }
    }
}

let module = SapiensModule::builder()
    .with_database(pool)
    .with_mfa_issuer("Serpa")                 // the name authenticator apps show
    .with_mfa_policy(Arc::new(StaffPolicy { rollout }))
    .build()?;
```

`MfaSubject` carries the user id, email and the role names Sapiens holds; a
host whose roles live elsewhere looks them up by `user_id`. A policy error
fails the sign-in closed. Without a policy two-factor is every user's choice
(`OptionalMfa`); an enrolled user is challenged either way.

To adopt:

1. Set `CREDENTIAL_MASTER_KEY` (32 bytes, raw or base64) in every environment
   and declare it in the host's `.env.*.example`. Rotating it makes stored
   seeds unreadable: users would enrol again.
2. Run the migrations (`20261013090030_add_declared_checks_882414c4`, then
   `20261206120000_mfa_totp_two_factor`).
3. Handle the new `LoginOutcome` wherever the host calls `AuthService::login`
   itself (a login bridge): forward `mfa_token` to the client, and call
   `complete_mfa_login` / the enrolment calls from the bridge's own second-step
   routes, or mount the gated public router's `/login/mfa*` routes.
4. Mount `create_mfa_routes(MfaRoutesState::new(module.mfa_service.clone(), module.auth_throttle_service.clone()))`
   behind the host's authentication layer.
5. Clients: a `/login` answer with `mfa_required` shows the code step; a 403
   with `MFA_ENROLMENT_REQUIRED` shows enrolment (QR from `otpauth_url`, then
   the code), and shows the backup codes once.
