-- 0080: User email, session metadata, password reset tokens, TOTP 2FA & recovery codes (+11 net sqlite_schema objects)

ALTER TABLE users ADD COLUMN email TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0, 1));
ALTER TABLE users ADD COLUMN totp_secret_ref TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_pending_secret_ref TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_confirmed_at INTEGER DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_last_step INTEGER DEFAULT NULL;

CREATE UNIQUE INDEX idx_users_email_unique
    ON users(lower(email))
    WHERE email IS NOT NULL;

ALTER TABLE sessions ADD COLUMN session_id TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN ip_address TEXT DEFAULT NULL;
ALTER TABLE sessions ADD COLUMN user_agent TEXT DEFAULT NULL;
ALTER TABLE sessions ADD COLUMN last_seen_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN mfa_setup_only INTEGER NOT NULL DEFAULT 0 CHECK (mfa_setup_only IN (0, 1));

UPDATE sessions
   SET session_id = lower(hex(randomblob(16))),
       last_seen_at = created_at
 WHERE session_id = '';

CREATE UNIQUE INDEX idx_sessions_session_id
    ON sessions(session_id)
    WHERE session_id != '';

CREATE TABLE password_reset_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    used_at INTEGER DEFAULT NULL,
    requested_ip TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX idx_password_reset_tokens_user_active
    ON password_reset_tokens(user_id, used_at, expires_at);

CREATE INDEX idx_password_reset_tokens_expires
    ON password_reset_tokens(expires_at);

CREATE TABLE user_totp_recovery_codes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_salt TEXT NOT NULL,
    code_hash TEXT NOT NULL,
    used_at INTEGER DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX idx_user_totp_recovery_codes_user
    ON user_totp_recovery_codes(user_id, used_at);

CREATE TABLE auth_login_challenges (
    challenge_hash TEXT PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_version INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    expires_at INTEGER NOT NULL,
    ip_address TEXT DEFAULT NULL,
    user_agent TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE INDEX idx_auth_login_challenges_expires
    ON auth_login_challenges(expires_at);
