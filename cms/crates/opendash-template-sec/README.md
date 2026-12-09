# OpenDash Template Engine & Document Normalization (`opendash-template-sec`)

Domain leaf crate isolating MiniJinja template validation/execution (`template_sec/`, defaulting to `TemplateTrustMode::Trusted` for Theme & Plugin templates/blocks with `AutoEscape::Html`, fuel/recursion caps, and strict `Untrusted` opt-out policy) and HTML5 document normalization/sanitization (`document/`) from SQLite, Axum, Tokio, Wasmi, and Reqwest.
