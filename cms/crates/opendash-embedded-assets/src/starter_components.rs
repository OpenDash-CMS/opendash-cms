//! Explicit embedded resource inventory for editable Starter components.
use std::collections::BTreeMap;

pub(crate) fn append(files: &mut BTreeMap<String, Vec<u8>>) {
    macro_rules! block {
        ($name:literal) => {
            files.insert(
                concat!("blocks/", $name, "/block.json").into(),
                include_bytes!(concat!(
                    "../../opendash-server/src/builtin_themes/opendash-starter/blocks/",
                    $name,
                    "/block.json"
                ))
                .to_vec(),
            );
            files.insert(
                concat!("blocks/", $name, "/render.html").into(),
                include_bytes!(concat!(
                    "../../opendash-server/src/builtin_themes/opendash-starter/blocks/",
                    $name,
                    "/render.html"
                ))
                .to_vec(),
            );
        };
    }
    block!("post-card-layout");
    block!("bookmark-action");
    block!("hero-layout");
    block!("option-text");
    block!("option-link");
    block!("option-image");
    block!("featured-story");
    block!("entry-tools");
    block!("toc-list");
    block!("field-list");
    block!("entry-navigation");
}
