# Risk register

One line per change that touches money, auth or permissions, order or payment state, data erasure or
privacy, or a contract other modules use. The weekly run checks the open lines first and clears them.

| Date | What changed | What proves it | Cleared |
|---|---|---|---|
| 2026-12-24 | `POST /logout` accepts `"scope": "session"` to end one sign-in; without it every sign-in still ends | `tests/logout_scope_live.rs`, `cookie_mode_journey` in `tests/auth_hardening_probes.rs` | |
| 2026-12-24 | Public sign-up: a derived username is made free and valid, a chosen one that is taken is refused, `POST /resend-verification` is new, and sign-in names an unverified account after the right password | `tests/public_sign_up_live.rs`, `gated_router_wire_probes` in `tests/auth_hardening_probes.rs` | |
| 2026-12-31 | Refresh, sign-in and every ending of a session run under one lock (the account row); a spent refresh token may be retried for 30 seconds; ended rows record why; access tokens carry `sid`; an ending also closes sign-ins held for their second step | `tests/session_races_live.rs`, `tests/mfa_challenge_endings_live.rs`, `tests/refresh_rotation_live.rs`, `tests/session_end_reason_migration.rs` | |
| 2026-12-31 | In cookie mode a sign-in ends the sign-in whose refresh cookie it replaces; each browser app may have its own refresh cookie; a host's limits are asked inside the refresh; `POST /logout` with only an access token ends the sign-in it names | `tests/refresh_cookie_live.rs`, `tests/logout_scope_live.rs`, `cookie_mode_journey` in `tests/auth_hardening_probes.rs` | |
