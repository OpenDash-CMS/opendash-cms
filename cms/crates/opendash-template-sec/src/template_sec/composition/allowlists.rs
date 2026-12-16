pub(crate) const MAX_FILTER_STRING_BYTES: usize = 128 * 1024;

pub(crate) const MAX_FILTER_SEQ_ITEMS: usize = 500;

pub(crate) const UNARY_ALLOWED_TESTS: &[&str] = &[
    "defined",
    "undefined",
    "even",
    "odd",
    "number",
    "string",
    "sequence",
    "mapping",
    "none",
    "true",
    "false",
];

pub(crate) const BINARY_ALLOWED_TESTS: &[&str] = &[
    "eq",
    "equalto",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "in",
    "startingwith",
    "endingwith",
];
