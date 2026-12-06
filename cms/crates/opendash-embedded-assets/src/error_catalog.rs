const ERROR_CODES_JSON: &str = include_str!("../../../l10n/error_codes.json");
const OPENDASH_POT: &str = include_str!("../../../l10n/opendash.pot");

/// Returns the embedded error code translation catalog JSON (`cms/l10n/error_codes.json`).
pub const fn error_codes_json() -> &'static str {
    ERROR_CODES_JSON
}

/// Returns the core Gettext POT reference catalog (`cms/l10n/opendash.pot`).
pub const fn opendash_pot() -> &'static str {
    OPENDASH_POT
}
