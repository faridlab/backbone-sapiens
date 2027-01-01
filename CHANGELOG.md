# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.24.0] - 2027-01-01

### Security

- **The log held personal data.** Every sign-in wrote the person's e-mail address, and so did every mail
  sent, refused or, without a mail server, dropped. The hook triggers wrote more: the address of an account
  on sign-up, address change and deletion; the client's IP address; the name and fingerprint of a device;
  the link to a finished data export; the person's id at an OAuth provider; and texts people type, such as
  the reason for an impersonation. No line holds any of it now. They name the user or the row by its id, and
  the row has the rest. Logs written before this release still hold the data: delete them, or keep them no
  longer than you may keep the addresses.

  The names of the log events (`log_event`) stay. **A dashboard or alert that reads one of these fields must
  read the id instead:** `email`, `old_email`, `new_email`, `ip_address`, `device_name`, `file_url`,
  `justification`, `reason` and `error_message` are gone; `device_fingerprint` became `device_trust_id`, and
  `provider_user_id` became `link_id`.
- A mail that could not be sent is logged with the kind of failure and the server's reply code, without the
  server's words, which often repeat the address.
- The `Debug` text of `MfaProof`, `EnrolmentStart`, `IssuedChallenge`, `IssuedTrustKey`,
  `RefreshTokenOwner` and `Claims` leaves out the code, seed, token, key or address they carry.

- **The engine's `PasswordReset` run stored the reset code, a link with it, and the user's password hash**: in
  its own row (`bb_workflow_instances.context`) and, code and link, in the outbox event that asked for the
  mail. Now the step that makes the code mails it, as `POST /forgot-password` does, and stores only its hash.
  **A host that sent this mail itself**, from the `NotificationRequested` event with the trigger
  `PasswordReset.send_reset_email`, must stop: that event is gone. The code lives 15 minutes, as the mail says;
  it lived an hour. The account-deletion and suspension runs also kept the whole user row and now keep only
  what their steps read. A run that is waiting goes on as before; the few caught between two other steps end
  without a reset or a deletion, and the person asks again. Rows written before this release keep what
  they hold; the codes in them have run out, the password hashes have not, so clear `context -> 'user'` and
  `context -> 'result'` of finished runs.
- **The engine also kept the answer of every step, as `context -> 'result'`**: the whole user row with the
  password hash, after the steps that read or suspend a user, in the runs `AccountDeletion`,
  `UserSuspension`, `PasswordReset` and `UserAnonymizationRequest`. A run that failed there kept it for good.
  Those steps now leave nothing there, and `suspend_user` and `unsuspend_user` answer only the id and the
  status.
- **The time of an answer told whether an address has an account.** `POST /forgot-password`,
  `/resend-verification` and `/register` waited for the mail server, and for the code to be stored, only when
  there was a mail to send. They now answer after the lookup of the account (`/register` after the account
  is made) and do the rest afterwards; a failure is logged with the user's id. **A test that reads the code
  or the mail right after the answer must wait for it.** A process that stops in that moment sends no mail,
  and the person asks again.
- **A password reset left the codes of other mails valid**, so an older mail could change the password once
  more within its 15 minutes. A reset now spends every code of the account.
- The suspension workflow refused nobody: the check that an administrator cannot be suspended read a field
  users do not have. It now reads the roles of the user and refuses one who has `ADMIN` or `SUPER_ADMIN`.
- **Who counts as an administrator in a workflow** is now one question to the database: a live user who holds
  `ADMIN` or `SUPER_ADMIN`. It read only the first 100 roles of a user and did not know `SUPER_ADMIN`. When the
  roles cannot be read, the step fails and nothing is done. This holds for deletion, suspension, data export,
  anonymization and impersonation.
- **The `AccountDeletion` workflow checks who asks.** The event names the requester (`requested_by`), and the
  workflow believed it. Now the user confirms with the password, an administrator may delete the account of
  somebody else, and every other requester is refused: a user without that role, an unknown one, or none. Ids are
  compared as ids, so one in capitals is the same person and still needs the password. **What the module cannot
  know is whether the event is true:** the host must put the signed-in user into `requested_by`, never a value
  from the request. The same goes for `suspended_by`, where the module refuses only a user who suspends
  themself, and for `PasswordConfirmedEvent`, which the host sends after it has checked the password.
- **A deletion waits 30 days unless the event says `skip_grace_period: true`.** A missing or empty value used to
  delete the user's own account at once.
- **The last administrator cannot be deleted.** The workflow refuses when it is asked and again when the time
  comes, and only administrators with an active account count.
- **More is removed with an account:** the e-mail verification codes, which hold the address, and the keys of
  remembered devices. More than 100 roles, sessions or codes are all removed; the rest stayed before. The run no
  longer keeps the name and address after it ends, whether the account was deleted or not. An open verification
  code no longer changes an account that is deleted.
- **`change_password` left the reset codes of earlier mails valid**, so one of them could change the password
  again within its 15 minutes. It now spends them with the change.
- **A mail server that hangs costs the person an attempt.** The forms answer before the mail is sent, and a
  send gives up after its limit (60 seconds by default), so a mail can be lost while the request has already
  been counted against the hourly limit. Mails still waiting when the process stops are lost the same way.
  The log says so; the person has to ask again.
- **Two or more requests at the same moment can still each send a verification mail.** `/resend-verification`
  keeps two minutes between two mails, but looks before it writes, so parallel requests pass together. The
  limits on the public forms bound how many. This release leaves it as it is.

`AccountDeletionActions` has the new methods `revoke_user_roles`, `fn_same_user`, `fn_has_role` and
`fn_is_last_administrator`, and `UserSuspensionActions` has `fn_has_role`. An implementation outside this crate
must add them.

- The `audit_log` steps of the workflows, which write to the log, no longer name an e-mail address, an IP
  address, or a reason or note that a person typed.

- **Needs `backbone-email` 3.25 or later.** Up to 3.24 it logged every mail in full at debug level, with its
  code, and the mail account's password. It also blocked a thread of the server while it sent, which with the
  mails that now go out after the answer could hold up other answers for as long as the mail server took.

### Fixed

- **The `AccountDeletion` workflow deleted nobody.** Each run failed: with a grace period when it noted the
  date, without one at its last step, after the sessions, roles and profile were gone. Both steps wrote fields
  that the user service refuses. They now write them in the step's own transaction. **A host that
  sends `AccountDeletionRequestedEvent` gets real deletions from now on.** Runs that failed before stay failed
  and nobody is told: look for them (`workflow = 'AccountDeletion' AND status IN ('failed', 'compensated')` in
  `bb_workflow_instances`; a run that broke at a step ends as `compensated`) and ask for those deletions again. An account that is not active can be deleted too and keeps its status.
- **A suspension never ended.** The step that lifts it looked for the user under a wrong name and failed, after
  the time was up and when an administrator lifted it in the workflow. **Suspensions with a duration now really
  end, and those that are still waiting end at their time.** Look through them before you update
  (`workflow = 'UserSuspension' AND status = 'waiting'`) if somebody should stay suspended. Runs that failed
  before stay failed, and their users stay suspended until somebody lifts it. The check for
  administrators reads the global roles: an organisation's own `ADMIN` can be suspended. The one that keeps the
  last administrator takes a row lock, so the host's database role needs `UPDATE` on `roles`.
- **A run lifts only its own suspension.** The run is noted in the user's metadata (`suspended_by_run`); the last
  suspension counts, also when it is shorter. So a timer no longer ends a permanent suspension that came after
  it, one made by hand outside the workflow, or brings a deleted account back. `UserUnsuspendedEvent` now also
  ends a suspension with a duration. A suspension from an earlier version has no such note: its run lifts it if
  it is the last run that suspended the user and nobody has suspended the user again with this version. If a
  user was suspended again by hand before the update, the older run cannot tell and lifts that one too.
- **The plain-text part of every mail was unreadable.** It held the names of the HTML tags in place of the
  words, so a person whose mail program shows only text saw no code. It now has the words of the mail.
- **Signing up, or a few failed sign-ins or codes, used up a person's password reset.** `POST /forgot-password`
  allows three requests an hour for an address and counted them together with the other public forms: after
  three sign-ups or wrong codes, or in the first quarter of an hour three failed sign-ins, it answered 429.
  It now has a count of its own. The totals are no higher: still three resets an hour for an address, five
  resets and sign-ups together, and ten of all the forms that shared the count; for a client 20, and 30 with
  the sign-ins. Five sign-ups within an hour therefore still leave no reset.

## [0.23.0] - 2026-12-31

**Read this first.** Two answers change without any change in a host's code. In cookie mode a sign-in
now ends the sign-in whose refresh cookie it replaces. A host whose browser apps share one cookie on
one API host should therefore give each app its own (`RefreshCookies`, below) in the same update:
until then, signing in to one app does not only replace the other's cookie but signs the other out.
And `POST /logout` with only an access token now ends sign-ins, where it used to end none. There is
no migration.

**A host with its own limits on a refresh** (an idle or maximum age, for example) must not look for
the cookie itself: a layer that reads `sapiens_refresh` finds nothing once the app's cookie has a
name, and its limits are then skipped without an error. `REFRESH_COOKIE_NAME` and `cookie_value` are
therefore no longer public, so such a layer stops compiling. Implement `RefreshCheck` and pass it to
`PublicAuthState::with_refresh_check`: it is asked before every refresh about the very token that is
about to be spent, and may refuse with an answer of its own.

### Added

- `RefreshCookies` gives every browser app on one API host its own refresh cookie. The host lists the
  apps and their origins; the request's `Origin` header picks the app, and nothing in a request can
  name a cookie, so clients change nothing:

  ```rust
  let cookies = RefreshCookies::new("/auth".into(), vec![])?
      .with_app("console", vec!["https://console.example.org".into()])?
      .with_app("seller", vec!["https://seller.example.org".into()])?;
  state.with_refresh_cookies(cookies)
  ```

  The cookies are then `sapiens_refresh_console` and `sapiens_refresh_seller`. Origins passed to
  `new` keep `sapiens_refresh`, and `with_cookie_mode` works as before. A bad app name, an entry
  that is not one exact origin (`https://host`, no path, no wildcard, no default port), or an origin
  given to two apps, is refused when the host starts. `with_cookie_mode` still takes any text; an
  entry that is not an exact origin matches nothing there. Two apps on the same origin cannot be told
  apart.

  **Sign-ins from before.** Name every app in one update. A cookie called `sapiens_refresh` then goes
  to the first app that refreshes with it, which stays signed in; the other apps sign in once more.
  In rare cases both apps sign in once more: when both send the old cookie at nearly the same moment,
  within the grace for a repeated refresh, they hold tokens of one sign-in, and the next refresh of
  the first ends it for both.
  If some origin keeps the default name, that cookie stays that app's, and every named app signs in
  once. Going back to an older version signs the named apps out.
- `RefreshCheck`, with `RefreshAttempt` and `RefreshRefusal`: a host's own say in every refresh.
  `RefreshRefusal::SignedOut` clears the cookie the token came from; `TryAgain` keeps it.
- `AuthService::logout_by_access_token`, the call behind the sign-out below.

### Changed

- In cookie mode a sign-in that sets the refresh cookie (`/login`, `/login/mfa`,
  `/login/mfa/enrolment/confirm`) ends the sign-in whose cookie came with the request, of whichever
  account, also when that cookie's token was already spent: a stolen cookie that somebody else has
  refreshed is ended too. Nothing ends when the sign-in is refused or still waits for its second
  step, when the request's origin gets no cookie, or when the token is unknown. The rows say
  `signed_out`.
- `POST /logout` without a refresh token uses the access token of the `Authorization: Bearer` header.
  `"scope": "session"` ends the sign-in its `sid` names; `"all"`, or no scope, ends every sign-in
  while that one is live. An access token without `sid` ends nothing and gets 400 with the code
  `SIGN_IN_NOT_NAMED`: send the refresh token instead. One that is invalid or has run out still gets
  200 and ends nothing. A refresh token in the body or the cookie goes first, as before.
- A refresh cookie is also found when the client sends its cookies in several `Cookie` headers, and
  an empty refresh cookie counts as none.
- `SessionRevokedEvent` is documented as what it is: sent for the `revoke` and `expire` transitions
  only. A consumer that must know of every ending reads `revoked_at` and `end_reason`.

### Removed

- **Breaking.** `refresh_cookie::REFRESH_COOKIE_NAME` and `refresh_cookie::cookie_value` are private.
  Limits on a refresh move to `RefreshCheck`; other code that needs the token of the request's app
  asks `RefreshCookies::presented`, and clears it with `RefreshCookies::clear`.
- **Breaking.** `SapiensModule::routes()` no longer serves `/profiles`. The table is keyed by
  `user_id` and the generic routes query a column `id`, so every one of them but the create answered
  400 or 500. A host that used `POST /profiles` mounts
  `create_profile_write_routes(module.profile_service.clone())` itself (only its create works); to
  read a profile, use `ProfileRepository::find_by_user`.

## [0.22.0] - 2026-12-31

`Session`, `Claims` and the session response have new public fields, so this is not a patch release.

**Read this first.** A spent refresh token may now be retried for **30 seconds by default**, so that
a client which lost the answer stays signed in. A thief who holds a token spent less than 30 seconds
ago gets a working session from it, until the person's next refresh ends the sign-in or, if the
person never comes back, until it runs out. A host with accounts of high privilege, or with access
tokens that live for many hours, should set the grace to 0
(`SapiensModuleBuilder::with_refresh_retry_grace`), or to the few seconds its clients need.

**Deploying.** Stop every old instance, run migration `20261230193801_session_end_reason`, then start
the new code. Next to a running old instance, a refresh it has not committed yet can escape an
ending, and its prepared `SELECT *` statements on sessions fail with "cached plan must not change
result type" until its connections are recycled.

To go back, stop every new instance, run the down migration, then start the old code. A host whose
own SQL uses the type `session_end_reason` runs its own down migration first: the module's drops the
type.

**Before deploying,** a host checks two things. `POST /mfa/enrolment` and `/mfa/enrolment/confirm`
believe any access token whose signature holds, also one issued before a password reset, so the host
must refuse access tokens older than the person's last ending in front of them (`sid`, below, says
which sign-in a token belongs to). `POST /sessions/:id/transitions/revoke` and `/expire` work now, so
they must be mounted only behind authentication.

### Added

- `POST /logout` takes an optional `"scope"`. `"session"` ends only the sign-in the presented
  refresh token belongs to (its whole rotation family) and leaves the account's other sign-ins
  alive. `"all"`, or no `scope`, ends every sign-in as before. Any other value, `null` included,
  is answered 400 and ends nothing. Cookie mode sends `{"scope": "session"}` with the cookie.
- `AuthService::logout_session`, the service call behind it.
- `POST /resend-verification` mails a new verification code, which replaces the old one. Every
  address gets the same 200. An address may ask three times an hour, and nothing is sent within two
  minutes of the last code.
- `sapiens.sessions.end_reason` (enum `session_end_reason`) records why a row is no longer live:
  `rotated`, `expired`, `idle_timeout`, `signed_out`, `signed_out_everywhere`,
  `credentials_changed`, `account_disabled`, `replayed` or `ended_by_operator`. Rows ended earlier,
  or by a writer that gives no reason, hold NULL. It is on `Session` and in the session response.
  Run migration `20261230193801_session_end_reason` before the new code starts.
- Access tokens carry `sid`, the `family_id` of their session: the same across refreshes, different
  for every sign-in. `Claims::sid` exposes it. A token without it stays valid; one whose `sid` is no
  UUID is refused. A host that opens session rows itself signs with
  `JwtService::generate_session_access_token`; `generate_access_token` still writes no `sid`.
- `SapiensModuleBuilder::with_refresh_retry_grace` and `AuthService::with_refresh_retry_grace` set
  how long a spent refresh token may be retried: 0 (never) to 60 seconds, 30 by default.
- `SessionRepository::end_family`, `end_all_for_user` and their `_on_tx` forms end sessions with a
  reason, and `UserRepository::lock_for_sessions` takes the lock they share.
  `AuthService::logout_everywhere` ends every sign-in of a token's owner.

### Security

- A refresh that ran at the same time as a sign-out, a password change or reset, or a suspension
  could undo it and leave a live session. Two refreshes with one token could also both succeed and
  leave two live sessions. Refreshes, sign-ins and endings now run one after another under a lock on
  the account row, and a session that has ended stays ended. A host that writes `sapiens.sessions`
  itself must take the same lock first; `schema/hooks/session_refresh.hook.yaml` gives the order.
- A sign-in that checked the old password, or an account still active, opens no session once a
  password reset or a suspension has committed. A password change that checked the old password no
  longer overwrites the password a reset has just set.
- A sign-in held for its second step ends with the account's sessions. Before, a challenge opened
  with the old password could still be completed after a password reset or change, a suspension or a
  sign-out everywhere, and could even confirm a new authenticator. Those endings now close the open
  challenges and delete an authenticator that was not confirmed yet. One that was confirmed stays.
- A refresh for an account that is not active, or is deleted, is refused as an unknown token is.
- A soft-deleted session row refreshes nothing, and signing out with its token ends its sign-in.
- `DELETE /sessions/:id`, `POST /sessions/:id/transitions/revoke` and `/expire` end the whole
  sign-in. Before, the delete left its refresh token working, and the two transitions wrote the
  device type.
- A generic `PUT` or `PATCH` of a session no longer changes `token_hash`, `expires_at`, `revoked_at`,
  `end_reason`, `family_id` or `replaced_by`. Before, a `PATCH` could end a row without ending its
  sign-in, bring an ended one back to life or prolong it. A `PATCH` answers `field_not_writable`;
  `UpdateSessionDto` and `PatchSessionDto` lost `expires_at` and `revoked_at`, so a `PUT` ignores them.
- The same holds for `user_id`. Before, a generic update could move a live session to another account.
- Two password resets sent at once with one code no longer both succeed.
- Every retry of a spent token within the grace is logged as a warning, with the user and the sign-in.

### Changed

- A sign-in, refresh, sign-out, password change or reset waits at most 10 seconds for the account
  lock, unless its transaction has set its own `lock_timeout`; then the request fails.
- A sign-in records `last_login` and clears the failed attempts in the transaction that opens its
  session; when that fails, so does the sign-in. `UserRepository::record_successful_login` is now
  `record_successful_login_on_tx`.
- A refresh token presented again within 30 seconds, when its successor has not been refreshed with, is answered
  with a new token that replaces that successor. Before, it ended the sign-in, so a client that lost
  the answer was signed out. After that time, or once the successor was refreshed with, it still ends the
  sign-in. Whoever stole a token gets the same retry; the person's next refresh then ends the
  sign-in. Set the grace to zero for the earlier behaviour.
- A refresh that fails to end the sign-in of a replayed or run-out token answers 500. Before, it
  logged the failure and answered 400.
- An expired refresh token now marks its session ended, with `revoked_at` and the reason `expired`.
  Before, the row stayed open. A host that reads `revoked_at` as "somebody ended this" must leave out
  the reasons `rotated`, `expired` and `idle_timeout`.
- `POST /logout` without a scope also works with a refresh token that was rotated away, while its
  sign-in is live. Within the retry grace it ends every sign-in, after that only its own, because an
  old token may be anybody's. Before, it answered 200 and ended nothing.
- In cookie mode, `POST /logout` clears the cookie only when it succeeded. Before, a sign-out that
  failed with 500 cleared it too, and the browser could not try again.
- `SessionRepository::revoke_session` ends the sign-in the row belongs to, not only that row.
- `Session`, `SessionResponseDto`, `SessionFilter` and `Claims` have a new public field, so code that
  builds one of them field by field must name it.
- `POST /login` answers an unverified account 403 with the code `EMAIL_NOT_VERIFIED`, and only after
  the right password. Before, it answered 401 "Invalid email or password". A wrong password still
  gets that answer, so the 403 tells whoever sent it that the password is right.
- `POST /register` answers 409 with the code `USERNAME_ALREADY_EXISTS` when the chosen username is
  taken, whether or not the address is known, and 400 when the username breaks the naming rules.
  Before, it answered 202 and created no account. Anybody can now find out which usernames exist; the
  route's throttle is what slows them down.

### Fixed

- A password reset no longer moves `revoked_at` of sessions that had ended before it.
- Registering without a username always leads to an account. It is still derived from the email, but
  a taken one gets a random suffix, and an address that is no valid username (`jo@`, `ayu+shop@`) is
  made into one. Before, the form answered 202 and created no account. Derived usernames are now in
  lower case.
- A verification code that expired or was tried too often is now marked so in the database. The
  update always failed, so the code stayed pending.
- `POST /register` answers 400 to an email with a space in it. Before, it answered 202 and created no
  account.

## [0.21.1] - 2026-12-17

### Fixed

- `AuthService::forgot_password` no longer mails a reset code it could not store. When the
  database refuses the reset token, the failure is logged and no mail is sent; before, the error
  was logged and the mail went out anyway, so the user held a code that could never work. The
  request still answers like one for an unknown address (the route's 200 with its neutral
  message), so a failed store reveals nothing about which accounts exist. The user can ask for a
  new code.

## [0.21.0] - 2026-12-10

Regenerated with metaphor-schema 0.45.1.

### Changed

- **Breaking:** the builders of entities whose fields default to the current time build with
  `build_at(now)` instead of `build()`, so the caller passes the clock: anonymization record,
  analytics event, data export, device trust, direct permission grant, impersonation session,
  organization permission, organization user, resource permission, role assignment, role
  permission, temporary permission, user role and user SAML link.
- The database row mapping (`FromRow` and the enums' `sqlx::Type` impls) moved out of `domain`
  into `infrastructure/persistence/entity_io`. The impls still exist for callers; the domain
  types no longer carry sqlx attributes.
- Generated handlers answer 503 `unavailable` when the database cannot be reached
  (`RepositoryError::Unavailable`), instead of 500.
- The generated write guard refuses a row it cannot serialise with `row_unreadable`, instead of
  letting the write through without checking its rules.
- Requires backbone-core, backbone-orm and backbone-outbox 3.21.0 or later.

## [0.20.0] - 2026-12-09

### Changed

- The refresh-cookie builders no longer panic when the host's cookie path holds a byte a header
  cannot carry. New fallible builders, `try_refresh_cookie_header` and
  `try_clear_refresh_cookie_header`, are used by the auth routes: a bad path answers 500 with a
  logged cause instead of a panic. `refresh_cookie_header` and `clear_refresh_cookie_header` stay,
  deprecated, so existing callers still compile.
- Results that were discarded are now propagated (a grant row that fails to serialise) or logged
  before the existing fallback (event publishing, rollbacks after an earlier error, throttle pruning,
  the job scheduler join, and the auth-context, session, device-trust and signup-policy lookups).
  Fail-closed behaviour and the no-enumeration answers are unchanged.
- The crate forbids unsafe code.

### Removed

- Source files left by the retired backbone-schema generator (application commands and queries,
  projections, per-entity HTTP guards, the subscription registry, the integration stub). No module
  declared them, so they were never compiled; the public API is unchanged.

## [0.19.2] - 2026-12-09

### Security

- `POST /reset-password` could be brute-forced. It had no throttle, and the six-digit code was
  looked up by its hash alone, so while any reset was pending (15 minutes) anyone could try
  codes and take over whichever account the code belonged to. Now:
  - **Breaking: the request must name the address the code was mailed to.** The body is
    `{email, token, new_password, confirm_password}`; a body without `email` answers
    `400 {"error": "email is required: send the address the reset code was mailed to"}`.
    Clients that send only `{token, new_password, confirm_password}` must add `email`.
  - The code is looked up for that account only, by (user, code hash): a code named under
    another address redeems nothing.
  - The route is throttled before any code is looked up: 10 requests an hour per submitted
    address and 30 an hour per client address, in buckets of its own; past either it answers the
    forms' one `429`.
  - Five refused codes for an address within an hour burn that account's pending reset codes,
    so even the right code is refused until a new one is requested.
  - An unknown address and a wrong, expired, used or burned code all answer the same
    `400 {"error": "Invalid or expired reset code"}`; the separate "Reset code has expired"
    sentence is gone.
  - **Breaking (Rust API):** `AuthService::reset_password` takes the address first:
    `reset_password(email, token, new_password, confirm_password)`.
    `PasswordResetTokenRepository::find_valid_by_hash` is replaced by `find_valid_for_user`
    (and `invalidate_unused` is added).
  - Rules `RESET-1` to `RESET-3` in `schema/hooks/password_reset.hook.yaml`, proved by
    `tests/password_reset_bruteforce_live.rs`.

### Added

- `AuthThrottleService::record`: count one event in a limit's window and answer the count,
  without deciding or failing open.

## [0.19.1] - 2026-12-08

### Fixed

- Two-factor enrolment fails closed when `CREDENTIAL_MASTER_KEY` was replaced: `start_enrolment`
  (and `POST /mfa/enrolment`, `POST /login/mfa/enrolment`) first opens the newest confirmed
  sealed seed and, when it does not open, answers 503 `MFA_SECRET_STORE_UNAVAILABLE` without
  writing a device. Before, enrolment sealed new seeds under the wrong key, and those people were
  locked out once the right key was restored. A system with no confirmed seed yet still enrols.
  Rule MFA-12 in `schema/hooks/two_factor.hook.yaml`.

## [0.19.0] - 2026-12-06

### Added

- Two-factor sign-in with an authenticator app (RFC 6238 TOTP: HMAC-SHA1, 6 digits, 30-second
  step, one step of drift either side). See `docs/two-factor.md`.
  - `MfaService` (`SapiensModule::mfa_service`): `start_enrolment` (secret and `otpauth://` URL;
    the device is pending), `confirm_enrolment` (activates the device, sets
    `user_settings.mfa_enabled`, answers 10 backup codes once), `verify_code`,
    `consume_backup_code`, `regenerate_backup_codes` (needs a current code), `disable` (needs a
    current code or a backup code) and `is_enrolled` / `status`.
  - Replay protection: a device accepts a code only for a step later than the last it accepted
    (`mfa_devices.totp_last_used_step`, a compare-and-set). Five refused codes in a row lock the
    device for 15 minutes.
  - The sign-in challenge: a user with a confirmed authenticator gets no tokens from the password.
    `AuthService::login` answers `LoginOutcome::MfaRequired` with a single-use token (5 minutes,
    5 attempts), completed by `complete_mfa_login` or `POST /login/mfa`
    `{mfa_token, code | backup_code}` on the gated public router.
  - The host's policy: `MfaPolicy` (`SapiensModuleBuilder::with_mfa_policy`) answers `Optional` or
    `Required { grace_until }` per user. Past the grace, sign-in answers
    `LoginOutcome::MfaEnrolmentRequired` (`403 MFA_ENROLMENT_REQUIRED` on `/login`) with an
    enrolment challenge, completed by `POST /login/mfa/enrolment` and
    `/login/mfa/enrolment/confirm`. Inside the grace the token answer carries
    `mfa_enrolment_due_at`.
  - `create_mfa_routes`: the signed-in user's own two-factor settings (`GET /mfa`,
    `POST /mfa/enrolment`, `/mfa/enrolment/confirm`, `/mfa/verify`, `/mfa/backup-codes/consume`,
    `/mfa/backup-codes/regenerate`, `/mfa/disable`), for the host to mount behind authentication.
  - `SapiensModuleBuilder::with_mfa_issuer`: the name authenticator apps show.
  - Rules `MFA-1` to `MFA-11` in `schema/hooks/two_factor.hook.yaml`, each with a stable error
    code; `single_active_totp` and `max_devices` are now enforced (the rule ratchet's unenforced
    count goes from 45 to 43).

### Security

- Backup codes were stored in plain text (`mfa_backup_codes.code`) beside an unsalted SHA-256, and
  could not be created at all (24 digits into a 10-character column). They are now 10 codes of 10
  characters from a readable alphabet, stored only as argon2id hashes, each usable once. The
  migration revokes every code stored the old way and drops the `code` column.
- The TOTP seed is sealed with AES-256-GCM under `CREDENTIAL_MASTER_KEY`, bound to its user, in
  `mfa_devices.secret`. The migration clears any `totp_secret` and retires TOTP devices whose
  secret is not a sealed seed (they could never verify a code).
- `MFASetupCompletedEvent`, which would have carried the backup codes in plain text on the outbox,
  is removed with the `MFASetup` workflow.
- `SapiensModule::routes()` no longer mounts the generic CRUD routes of `mfa_backup_codes` and
  `mfa_sessions`. They were guarded only by `mfa_backup_code:*` / `mfa_session:*` or the
  module-wide `sapiens:*` grant, so an administrator could mark a used backup code unused again
  or write a sign-in challenge. Those paths now answer 404 on the default router; only the
  two-factor service writes the tables. `credential_routes()` serves them read-only, on
  `mfa_backup_code:read` and `mfa_session:read` alone (`TWO_FACTOR_BASES` lists the paths).
- The self-service routes that check a code or a backup code (`/mfa/enrolment/confirm`,
  `/mfa/verify`, `/mfa/backup-codes/consume`, `/mfa/backup-codes/regenerate`, `/mfa/disable`) are
  throttled on the module's durable throttle: 10 checks per user and 60 per client address in 15
  minutes, shared across the five routes and counted before any code is checked. Past either
  budget they answer `429 {code: "MFA_TOO_MANY_ATTEMPTS"}` (rule `MFA-11`). A backup code check
  runs up to ten argon2 verifications, and the device lockout does not cover backup codes.

### Removed

- The `MFASetup` engine workflow (`schema/workflows/mfa_setup.workflow.yaml`). Nothing started it
  and its wait step could never finish; enrolment is now plain service code.
  `WorkflowServices::mfa_device` moved to `WorkflowRuntime::mfa_device`.

### Changed

- `AuthService::login` takes a `&ClientInfo` and answers `LoginOutcome` instead of `LoginResult`
  (`LoginOutcome::tokens()` gives the old value when there is no second step). A host that calls
  it must handle the challenge: the compile error is deliberate, so no host signs an enrolled user
  in on the password alone.
- `MfaRoutesState::new` takes the module's `auth_throttle_service` as a second argument, so the
  self-service routes cannot be mounted unthrottled.
- `mfa_sessions.device_id` may be null (an enrolment challenge has no device yet); new columns
  `challenge_purpose` and `remember_me`. `mfa_backup_codes.code_hash` holds up to 255 characters.

### Upgrading

- Set `CREDENTIAL_MASTER_KEY` (32 bytes, raw or base64) wherever the module runs; without it
  enrolment and code checks fail closed.
- Run the migrations `20261013090030_add_declared_checks_882414c4` and
  `20261206120000_mfa_totp_two_factor`.
- Adapt every call of `AuthService::login` to `LoginOutcome`, and mount
  `create_mfa_routes(MfaRoutesState::new(module.mfa_service.clone(), module.auth_throttle_service.clone()))`
  behind authentication.
- A host that served `/mfa_backup_codes` or `/mfa_sessions` through `routes()` mounts
  `credential_routes()` behind its authentication layer for read access, and grants
  `mfa_backup_code:read` / `mfa_session:read` to the roles that need it.

## [0.18.0] - 2026-12-06

### Security

- `SapiensModule::routes()` no longer mounts the generic CRUD routes of the credential tables:
  `/sessions`, `/user_permissions`, `/mfa_devices`, `/o_auth_providers` and `/user_o_auth_links`.
  They were mounted with no authentication and no permission check, so an anonymous caller could
  list every session and write a session row whose refresh token `/auth/refresh` would then honour,
  minting tokens for any user; an OAuth link or MFA device written for someone else took over
  their account. Anonymous requests to those paths now answer 404.
- `create_session_routes`, `create_user_permission_routes`, `create_mfa_device_routes`,
  `create_o_auth_provider_routes` and `create_user_o_auth_link_routes` (and their read and write
  halves) now guard every route with the entity's own permission (`session:read`,
  `mfa_device:create`, ...): no caller answers 401, a caller without the permission 403. The
  module-wide `sapiens:<action>` grant is deliberately not accepted for these tables.

### Added

- `SapiensModule::credential_routes()`: the five credential tables' guarded routes, for a host that
  administers them. Mount it explicitly, behind the authentication layer.
  `presentation::http::credential_routes::CREDENTIAL_BASES` lists their base paths.

### Fixed

- A row whose `metadata` timestamps were written in SQL in Postgres's text form
  (`to_jsonb(now()::text)`, `2026-12-06 17:00:00.17+07`) failed to decode, so restoring a role an
  operator had soft-deleted answered 500 before the database could refuse or allow it. The audit
  timestamps now read both RFC 3339 and the Postgres text forms, and a database refusal of that
  restore (a check violation naming its constraint) answers the typed violation.

### Upgrading

- A host that served any of the five credential tables through `routes()` mounts
  `credential_routes()` behind its authentication layer and grants the per-entity permissions to
  the roles that administer them. A host that hid those paths itself can drop its workaround.

## [0.17.0] - 2026-12-05

### Changed

- Each workflow engine now acts on its own database. The hand halves of the engine workflows
  carry the `WorkflowRuntime` of the engine they were built for instead of reading a
  process-wide binding that the first module build set, so a module built over a tenant's pool
  runs its bespoke steps on that tenant's services and never on the boot database's.
  `SapiensModule::builder().with_database(pool).build()?` gives an engine for any database;
  `build_background_tasks_with_runtime(pool, runtime)` is the lower-level form. The generated
  `build_background_tasks(pool, services)` builds the hand halves with `Default`; their bespoke
  steps now refuse with an error naming the builder to use, instead of acting on whichever
  database was bound first.
- `ProfileRepository::find_by_user` and `delete_by_user` run through the framework's
  tenant-agnostic statement helpers: they ride the caller's write transaction or request scope
  (and its fence) and see that transaction's rows, instead of a bare pool connection.
- `PasswordResetRequestedEvent` carries the user's `email` (nullable). It is staged when a token
  is created through the generated service, read on the write's own transaction, so the
  engine's `PasswordReset` workflow finds the user instead of filtering on a missing address and
  ending silently.
- The `PasswordReset` workflow's `invalidate_tokens` step marks the user's unused tokens used on
  the step's transaction (the statement `reset_password` runs). The generic write it used is
  refused on the state field, and the `use` transition would stage `PasswordResetCompletedEvent`
  and wake the same run's wait as if the password had changed.
- The `AccountDeletion` workflow's export step reads the profile through
  `ProfileRepository::find_by_user`; the generic list it used cannot read the profiles table,
  which has no id column.

### Added

- `build_background_tasks_with_runtime` and `SapiensModule::into_background_tasks`;
  `XActionsImpl::new(runtime)` for each engine workflow's hand half.
- `UserRepository::email_on_tx` and `PasswordResetTokenRepository::invalidate_unused_on_tx`.
- Live tests over databases built per test by `backbone-testing`
  (`tests/engine_per_database.rs`), with a stub of the organization module's `org_units` table.

### Removed

- `bind_workflow_runtime` and `workflows::runtime()`: the process-wide runtime binding.

## [0.16.0] - 2026-10-22

### Changed

- Nine of the module's ten workflows now run on the engine (ADR-0035): `config.executor: engine`
  generates each workflow's spec, its `<Name>Actions` trait and the engine tables, and
  `SapiensModule::background_tasks()` hands the engine to the composing service (relay sink +
  `workflow_timer_sweep` job). What the schema cannot say is implemented in
  `src/application/workflows/<name>_workflow.ext.rs` (54 methods over the module's own services
  and repositories: the role checks read the module's role tables, the session revocation reuses
  `SessionRepository::revoke_all_user_sessions_on_tx`, the state moves run the machines' own
  verbs through `as_transition`, and the recordless deletes are keyed by user_id).
  `UserRegistration` stays documented as `implemented_by: AuthService::register` — its trigger
  event is staged today and an engine twin would double-send the verification e-mail and fight
  the hand verb at activation. Declaration alignments: `MFASetupCompletedEvent` and
  `AccountDeletedEvent` are declared with the payloads they emit, the escalation "ticket" is the
  security-lead notification (no Ticket entity lives here), `archived` ends `expired`, and the
  backup codes are hashed into their own records, never onto the device.
- The User machine gains an `unsuspend` verb (suspended -> active): the suspension flow's own
  paths (timer, appeal, admin) lift a suspension through the machine instead of writing the
  state field; entering `active` fires the state's on_enter list exactly as `reactivate` does.
- `generators: disabled:` no longer names `workflow` (an engine workflow refuses validation
  beside it).

### Added

- `SapiensModule::background_tasks()`, `WorkflowServices`, `WorkflowRuntime` and
  `bind_workflow_runtime`; `ProfileRepository::find_by_user` / `delete_by_user` (the profiles
  table is keyed by user_id, which the generic cursor list cannot read);
  `PasswordResetTokenRepository::create_reset_token_on_tx`.
- Migration `20261013090029_state_transition_check_users` for the `unsuspend` move.

## [Unreleased]

## [0.15.0] - 2026-10-22

### Changed

- The hook triggers the schema declares now run, compiled, in the write's own transaction
  (ADR-0034, generator 0.43.0): `legacy_triggers` is dropped, every `emit:` stages its declared
  event with the row that raised it, `log`/`send_email`/`notify` and the sayable `set:` compile,
  and what only Rust can do became one required hand method per action (263 across 33 generated
  trigger traits, in `src/application/triggers/`), written as documented no-ops except where the
  module's hand code held the real behaviour. Requires backbone-core, backbone-orm and
  backbone-outbox 3.19.0, with backbone-outbox's `write-tx` feature enabled.

- The one real behaviour the declarations promised and nothing performed now runs: a user whose
  password hash changes, is deleted, or enters `inactive`/`suspended` has every live session
  revoked, on the write's transaction, through `SessionRepository::revoke_all_user_sessions_on_tx`
  (the module's own revocation statement). A generic write still cannot change `password_hash`
  (`field_not_writable`); the hand auth flow owns that path and keeps its own revocation.

- The `UserCreated` outbox fact stays where it was: the hand `UserLifecycleOutboxPublisher`
  (its wire shape and duplicate-email suppression) stages it, so the compiled
  `UserCreatedEvent` emit the old declaration carried is dropped rather than published twice
  under two names.

### Fixed

- Three field-change triggers were keyed on `is_active`, a field no model has: MFADevice and
  OAuthProvider rekey on `status`, and UserPermission's revocation trigger on the move into
  `inactive` (`after_update_status_inactive`). The `resource`/`action` split a permission's name
  carries became the hand method `before_create__derive_resource_and_action` (the rule language
  cannot say `name.split(':')`). The shared events of `_module.config.yaml` name their aggregate,
  so the eight a trigger stages (`ProfileCreatedEvent`, `RoleCreatedEvent`, ...) land in the
  outbox under it instead of an empty one.

## [0.14.4] - 2026-10-19
- Register no longer derives a username from the full email address: the declared username pattern admits
  letters, digits, dot, underscore and hyphen only, so every email-derived username was refused by the format
  check and self-registration failed. The username now derives from the email's local part; a local part that
  does not fit or is already taken refuses with the username's own violations.

### Fixed

- A user deactivation through the generic service stages its `UserDeactivated` outbox row on the
  write's own transaction, so a write that rolls back after the hook ran leaves no event behind and
  the row is never visible before the write commits. The hook still emits in a transaction of its
  own when no write transaction is active (a hand-written service outside the generic path).
  Requires backbone-core, backbone-orm and backbone-outbox 3.18.0, with backbone-outbox's
  `write-tx` feature enabled.

## [0.7.9] - 2026-10-12

### Fixed

- A generated state-machine transition is granted by wildcard permissions (`*:*`, `<model>:*`) as
  well as the verb's own, as the rest of the permission model is.

## [0.7.8] - 2026-10-12

### Fixed

- The generated state-machine transitions check their caller's permission whatever the crate's
  features: a call with no authenticated caller is refused (401) instead of passing unchecked when
  the crate is built without `auth`.

## [0.7.7] - 2026-10-11

### Fixed

- The state-transition check triggers on session limits, notification preferences and password
  reset tokens are dropped: their state fields are bools with named states, so the trigger warned
  on every legitimate toggle.

## [0.7.6] - 2026-10-11

### Added

- State fields move only through their verbs: a generic write that moves one is reported in shadow
  (state_field_verbs_only), and a migration adds a trigger warning when a state moves along a
  transition its machine does not declare. Each machine declares who owns its verbs (verbs:
  generated | hand). Requires backbone-core 3.7.

## [0.7.5] - 2026-10-11

### Added

- 2 role checks (data exports and impersonation) and 2 delete guards (a permission or role still
  granted to a role or a user) check writes in shadow. A role check asks the roles source the
  composing service installs; a delete guard counts the rows still referencing the row on the
  request's own connection. Requires backbone-core 3.6.

## [0.7.4] - 2026-10-11

### Added

- 6 more declared rules check every create and update in shadow (a used-token rule, four expiry
  rules and a date-of-birth rule): rules that read the record before the write, the writer or the
  time of the write. A rule about time checks an update only when the update changes a field it
  reads. Requires backbone-core 3.5.

## [0.7.3] - 2026-10-11

### Fixed

- The email and phone row rules check the patterns the schema declares: 0.7.2 was generated
  before the rule lexer kept regex escapes, so its email patterns read `.` for `\.` and the phone
  pattern lost `\+` and `\d`.

## [0.7.2] - 2026-10-11

### Added

- The schema's row rules (61: lengths, patterns, ranges and allowed values over one record's own
  fields) now check every create and update through a generated `<Entity>RowRules` write guard.
  They run in shadow: a break is logged under `backbone::write_guard` with the rule's code and the
  write goes ahead. Requires backbone-core 3.4.

## [0.2.4] - 2026-08-31

### Added
- Publish `UserDomainEvent::Created` on every user-creation path, not just
  self-registration. Both legs are wired: a durable outbox row staged into
  `sapiens.outbox_events` (new migration creates the outbox/inbox tables, with
  the nil-uuid company sentinel because users are platform-level) and an
  in-process publish on the module's typed event bus, translated to the
  cross-module `sapiens.user.created` integration event. Self-registration
  stages inside the registration transaction; the admin/CRUD paths
  (`POST /users`, `/users/bulk`, `/users/upsert`) stage post-commit through the
  generic CRUD event-publisher hook. When no integration bus is wired the
  in-process publish is silently dropped while the outbox row still lands —
  documented in `docs/spec-sapiens.md` §7.
- Re-fire idempotency on the CRUD publish path: a create whose email already
  has a live (non-soft-deleted) user row does not emit a second `UserCreated`.
  This absorbs a schema gap — the users table's soft-delete-aware email unique
  index does not refuse live duplicates because Postgres treats the NULL
  `deleted_at` as distinct; the durable fix is a partial unique index
  (`UNIQUE (email) WHERE metadata->>'deleted_at' IS NULL`), tracked as a
  follow-up.
- Internal-user predicate: `is_internal_user` / `internal_user_ids` (an
  internal user is one with an ACTIVE `organization_users` membership —
  `status = 'active'` and not soft-deleted). Exported for consumers to apply
  at event-consumption time; the event payload intentionally carries no
  `is_internal` flag since membership is point-in-time state. Definition
  recorded in `docs/spec-sapiens.md` §7.
- Database probes (`tests/user_created_publish_probes.rs`) covering: CRUD
  create stages exactly one outbox row; re-fired creates do not double-publish
  and soft-deleted emails re-publish; self-registration publishes exactly once
  (outbox + typed bus) and refuses duplicates; the translator delivers
  `sapiens.user.created`; the internal-user definition holds for none /
  non-active / active membership.

### Changed
- Add the `backbone-outbox` dependency (framework pin `v2.7.11`, tag-equal with
  the existing framework pins) for outbox staging, and bump the package
  version to `0.2.4` — the version manifest now matches the tag it ships in
  (the `v0.2.3` tag carried manifest `0.2.2`).

## [0.2.2] - 2026-08-23

### Fixed
- Stop mounting the `/notifications` and `/notification_templates` CRUD
  routers in `SapiensModule::routes()`. Those route bases are owned by the
  `backbone-notification` module; registering them from both modules
  double-registers the bases and panics the router at boot whenever both are
  composed into one service. The notification and notification_template
  entities, services, and per-entity handler functions remain available for
  hosts that want them; the `/notification_logs` and
  `/notification_preferences` routers are unaffected and stay mounted.

## [0.1.7] - 2026-05-17

### Changed
- Bump `backbone-framework` dependencies to `v2.1.9`.

## [0.1.6] - 2026-05-17

### Changed
- Bump `backbone-framework` dependencies to `v2.1.4`.
- Update documentation for account lockout duration (15 → 5 minutes).

### Fixed
- Reduce account lockout duration from 15 minutes to 5 minutes.

## [0.1.5] - 2026-05-17

### Changed
- Bump `backbone-framework` dependencies to `v2.1.3`.

## [0.1.4] - 2026-05-17

### Changed
- Bump `backbone-framework` dependencies to `v2.1.2`.

## [0.1.3] - 2026-05-17

### Changed
- Bump `backbone-framework` dependencies to `v2.1.1`.

## [0.1.2] - 2026-05-17

### Changed
- Version bump.

## [0.1.1] - 2026-05-17

### Changed
- Pin `backbone-framework` to tag `v2.0.0`.

## [0.1.0] - 2026-05-17

### Added
- Initial release of `backbone-sapiens` user management module.
- Domain, application, infrastructure, and presentation layers.
- HTTP, gRPC, CLI, and GraphQL handlers.
- Database migrations, seed data, and schema definitions.
- Unit, integration, and scenario tests.
