# OpenDash Template Engine & Document Normalization (`opendash-template-sec`)

Domain leaf crate isolating MiniJinja template validation/execution (`template_sec/`, using MiniJinja `AutoEscape::Html` with fuel/recursion caps and AST allowlists) and HTML5 document normalization/sanitization (`document/`) from SQLite, Axum, Tokio, Wasmi, and Reqwest.
