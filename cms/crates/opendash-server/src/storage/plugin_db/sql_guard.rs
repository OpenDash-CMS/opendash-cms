#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbSqlAccess {
    QueryOnly,
    ExecDml,
    MigrateDdl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbSqlCategory {
    ReadQuery,
    WriteDml,
    MigrateDdl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    QuotedIdent(String),
    StringLit,
    Number(String),
    LParen,
    RParen,
    Comma,
    Semicolon,
    Other,
}

const MAX_RANDOMBLOB_BYTES: i64 = 1_048_576;

fn tokenize_sql(sql: &str) -> Result<Vec<Token>, &'static str> {
    let bytes = sql.as_bytes();
    let mut i = 0usize;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Line comment -- ...
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment /* ... */
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i + 1 < bytes.len() {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated SQL block comment.");
            }
            continue;
        }
        // Single-quoted string literal
        if b == b'\'' {
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated SQL string literal.");
            }
            tokens.push(Token::StringLit);
            continue;
        }
        // Double-quoted or backtick identifier
        if b == b'"' || b == b'`' {
            let quote = b;
            i += 1;
            let start = i;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == quote {
                    if i + 1 < bytes.len() && bytes[i + 1] == quote {
                        i += 2;
                        continue;
                    }
                    let ident = &sql[start..i];
                    i += 1;
                    closed = true;
                    tokens.push(Token::QuotedIdent(ident.to_owned()));
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated SQL quoted identifier.");
            }
            continue;
        }
        // Bracketed identifier [name]
        if b == b'[' {
            i += 1;
            let start = i;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b']' {
                    let ident = &sql[start..i];
                    i += 1;
                    closed = true;
                    tokens.push(Token::QuotedIdent(ident.to_owned()));
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated bracketed SQL identifier.");
            }
            continue;
        }
        match b {
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
                continue;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
                continue;
            }
            b',' => {
                tokens.push(Token::Comma);
                i += 1;
                continue;
            }
            b';' => {
                tokens.push(Token::Semicolon);
                i += 1;
                continue;
            }
            _ => {}
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            tokens.push(Token::Number(sql[start..i].to_owned()));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' || b == b'$' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            tokens.push(Token::Word(sql[start..i].to_ascii_uppercase()));
            continue;
        }
        // Handle char-boundary advance cleanly on non-ASCII bytes
        let ch_len = sql[i..].chars().next().map_or(1, char::len_utf8);
        tokens.push(Token::Other);
        i += ch_len;
    }

    Ok(tokens)
}

fn token_upper_ident(tok: &Token) -> Option<String> {
    match tok {
        Token::Word(w) => Some(w.clone()),
        Token::QuotedIdent(id) => Some(id.to_ascii_uppercase()),
        _ => None,
    }
}

fn is_trigger_statement(tokens: &[Token]) -> bool {
    let words: Vec<&str> = tokens
        .iter()
        .filter_map(|t| match t {
            Token::Word(w) => Some(w.as_str()),
            _ => None,
        })
        .collect();
    if words.first().copied() != Some("CREATE") {
        return false;
    }
    match words.get(1).copied() {
        Some("TRIGGER") => true,
        Some("TEMP") | Some("TEMPORARY") => words.get(2).copied() == Some("TRIGGER"),
        _ => false,
    }
}

fn check_global_safety(tokens: &[Token], allow_schema_reads: bool) -> Result<(), &'static str> {
    let trigger = is_trigger_statement(tokens);
    let mut trigger_begin_seen = false;
    for (idx, tok) in tokens.iter().enumerate() {
        if let Token::Word(w) = tok {
            if matches!(
                w.as_str(),
                "ATTACH" | "DETACH" | "PRAGMA" | "VACUUM" | "REINDEX" | "ANALYZE"
            ) {
                return Err(
                    "SQL statement contains forbidden administrative keyword (ATTACH/DETACH/PRAGMA/VACUUM).",
                );
            }
            if matches!(w.as_str(), "COMMIT" | "ROLLBACK" | "SAVEPOINT" | "RELEASE") {
                return Err(
                    "Manual transaction control statements are not allowed; use od.db.batch().",
                );
            }
            if w == "BEGIN" {
                if trigger && !trigger_begin_seen {
                    trigger_begin_seen = true;
                } else {
                    return Err(
                        "Manual BEGIN/COMMIT transactions are not allowed; use od.db.batch().",
                    );
                }
            }
            if matches!(w.as_str(), "LOAD_EXTENSION" | "FTS3_TOKENIZER")
                && matches!(tokens.get(idx + 1), Some(Token::LParen))
            {
                return Err("Forbidden SQLite extension function.");
            }
            if matches!(w.as_str(), "RANDOMBLOB" | "ZEROBLOB")
                && matches!(tokens.get(idx + 1), Some(Token::LParen))
            {
                match (tokens.get(idx + 2), tokens.get(idx + 3)) {
                    (Some(Token::Number(n)), Some(Token::RParen)) => {
                        let Ok(val) = n.parse::<i64>() else {
                            return Err(
                                "randomblob/zeroblob argument must be a small integer literal.",
                            );
                        };
                        if !(0..=MAX_RANDOMBLOB_BYTES).contains(&val) {
                            return Err("randomblob/zeroblob allocation exceeds 1 MiB limit.");
                        }
                    }
                    _ => {
                        return Err("randomblob/zeroblob argument must be a constant <= 1048576.");
                    }
                }
            }
        }
        if !allow_schema_reads
            && let Some(ident) = token_upper_ident(tok)
            && matches!(
                ident.as_str(),
                "SQLITE_MASTER" | "SQLITE_SCHEMA" | "SQLITE_TEMP_MASTER" | "SQLITE_TEMP_SCHEMA"
            )
        {
            return Err("Direct access to sqlite_schema/sqlite_master during writes is forbidden.");
        }
    }
    Ok(())
}

fn validate_single_statement_semicolons(tokens: &[Token]) -> Result<&[Token], &'static str> {
    if is_trigger_statement(tokens) {
        // Inside CREATE TRIGGER, internal DML statements before trailing END may use ';',
        // only disallow another statement AFTER the closing END [;].
        let mut trimmed = tokens;
        while matches!(trimmed.last(), Some(Token::Semicolon)) {
            trimmed = &trimmed[..trimmed.len() - 1];
        }
        let end_idx = trimmed
            .iter()
            .rposition(|t| matches!(t, Token::Word(w) if w == "END"))
            .ok_or("CREATE TRIGGER statement must terminate with END.")?;
        if end_idx + 1 < trimmed.len() {
            return Err("Multiple statements after CREATE TRIGGER END are not allowed.");
        }
        return Ok(trimmed);
    }

    let mut trimmed = tokens;
    if matches!(trimmed.last(), Some(Token::Semicolon)) {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    if trimmed.iter().any(|t| matches!(t, Token::Semicolon)) {
        return Err("Multiple SQL statements are not allowed in a single call.");
    }
    Ok(trimmed)
}

pub fn validate_plugin_sql(sql: &str, access: DbSqlAccess) -> Result<DbSqlCategory, &'static str> {
    let trimmed = sql.trim();
    if trimmed.is_empty() || trimmed.len() > 64 * 1024 {
        return Err("SQL statement must be non-empty and <= 64 KiB.");
    }
    let tokens = tokenize_sql(trimmed)?;
    if tokens.is_empty() {
        return Err("SQL statement is empty after removing comments.");
    }

    let stmt = validate_single_statement_semicolons(&tokens)?;
    if stmt.is_empty() {
        return Err("SQL statement is empty.");
    }

    let first = match &stmt[0] {
        Token::Word(w) => w.as_str(),
        _ => return Err("SQL statement must start with an allowed keyword."),
    };

    let category = match first {
        "SELECT" | "VALUES" => {
            check_global_safety(stmt, true)?;
            DbSqlCategory::ReadQuery
        }
        "WITH" => {
            check_global_safety(stmt, true)?;
            let has_write_kw = stmt.iter().any(|t| {
                matches!(
                    t,
                    Token::Word(w)
                        if matches!(
                            w.as_str(),
                            "INSERT" | "UPDATE" | "DELETE" | "REPLACE" | "CREATE" | "ALTER" | "DROP"
                        )
                )
            });
            if has_write_kw {
                if access == DbSqlAccess::QueryOnly {
                    return Err("Write CTE statements are not allowed in read-only query mode.");
                }
                if stmt.iter().any(|t| {
                    matches!(t, Token::Word(w) if matches!(w.as_str(), "CREATE" | "ALTER" | "DROP"))
                }) {
                    return Err("DDL statements inside WITH CTEs are not allowed.");
                }
                DbSqlCategory::WriteDml
            } else {
                DbSqlCategory::ReadQuery
            }
        }
        "EXPLAIN" => {
            check_global_safety(stmt, true)?;
            let mut next_idx = 1usize;
            if matches!(
                (stmt.get(1), stmt.get(2)),
                (Some(Token::Word(a)), Some(Token::Word(b))) if a == "QUERY" && b == "PLAN"
            ) {
                next_idx = 3;
            }
            let Some(Token::Word(inner)) = stmt.get(next_idx) else {
                return Err("EXPLAIN is only allowed for SELECT or WITH read queries.");
            };
            if !matches!(inner.as_str(), "SELECT" | "WITH") {
                return Err("EXPLAIN only permits SELECT or WITH queries.");
            }
            DbSqlCategory::ReadQuery
        }
        "INSERT" | "UPDATE" | "DELETE" | "REPLACE" => {
            check_global_safety(stmt, false)?;
            DbSqlCategory::WriteDml
        }
        "CREATE" => {
            check_global_safety(stmt, false)?;
            let mut idx = 1usize;
            while let Some(Token::Word(w)) = stmt.get(idx) {
                if matches!(w.as_str(), "TEMP" | "TEMPORARY" | "UNIQUE") {
                    idx += 1;
                } else {
                    break;
                }
            }
            let Some(Token::Word(target)) = stmt.get(idx) else {
                return Err("CREATE target must be TABLE, INDEX, VIEW, or TRIGGER.");
            };
            if !matches!(target.as_str(), "TABLE" | "INDEX" | "VIEW" | "TRIGGER") {
                return Err("Only CREATE TABLE, INDEX, VIEW, or TRIGGER are permitted.");
            }
            DbSqlCategory::MigrateDdl
        }
        "ALTER" => {
            check_global_safety(stmt, false)?;
            let Some(Token::Word(target)) = stmt.get(1) else {
                return Err("Only ALTER TABLE is permitted.");
            };
            if target != "TABLE" {
                return Err("Only ALTER TABLE is permitted.");
            }
            DbSqlCategory::MigrateDdl
        }
        "DROP" => {
            check_global_safety(stmt, false)?;
            let Some(Token::Word(target)) = stmt.get(1) else {
                return Err("DROP target must be TABLE, INDEX, VIEW, or TRIGGER.");
            };
            if !matches!(target.as_str(), "TABLE" | "INDEX" | "VIEW" | "TRIGGER") {
                return Err("Only DROP TABLE, INDEX, VIEW, or TRIGGER are permitted.");
            }
            DbSqlCategory::MigrateDdl
        }
        _ => return Err("SQL statement keyword is not in the allowlist."),
    };

    match (access, category) {
        (DbSqlAccess::QueryOnly, DbSqlCategory::ReadQuery) => Ok(category),
        (DbSqlAccess::QueryOnly, _) => {
            Err("permission_denied: Only read-only SELECT queries are permitted here.")
        }
        (DbSqlAccess::ExecDml, DbSqlCategory::ReadQuery | DbSqlCategory::WriteDml) => Ok(category),
        (DbSqlAccess::ExecDml, DbSqlCategory::MigrateDdl) => {
            Err("permission_denied: DDL statements require db_migrate or db permission.")
        }
        (DbSqlAccess::MigrateDdl, _) => Ok(category),
    }
}
