use serde_json::{Value, json};

pub(super) fn document(kind: &str) -> Value {
    let mut doc =
        json!({"$schema":"https://json-schema.org/draft/2020-12/schema","$defs":definitions(kind)});
    if kind == "field" {
        doc["$ref"] = json!("#/$defs/field");
    } else {
        doc["oneOf"] = json!([{"$ref":"#/$defs/definition"},{"$ref":"#/$defs/directive"}]);
    }
    doc
}

pub(super) fn definitions(kind: &str) -> Value {
    let mut props = json!({
    "type":{"enum":crate::field_discovery::TYPES},
    "key":{"type":"string","pattern":"^[a-z][a-z0-9_]{0,63}$"},
    "conditions":{"$ref":"#/$defs/conditions"},
    "fields":{"type":"array","items":{"$ref":if kind=="field"{"#/$defs/field"}else{"#/$defs/entry"}}},
    "default":true,
    "options":{"type":"array","items":{"type":"object","required":["label","value"],"properties":{"label":{"type":"string"},"value":{"type":"string"},"icon":{"type":"string"}},"additionalProperties":false}},
    "options_source":{"enum":["menus","menu_slots","contact_forms","content_types","taxonomies","context_fields","template_parts","patterns"]},
    "css_var":{"type":"string","pattern":"^--od-[a-z0-9-]{1,48}$"},
    "target_types":{"$ref":"#/$defs/strings"},
    "property":{"enum":["padding","margin"]},
    "unit":{"enum":["px","rem","em","%","vw","vh"]},
    "media_kind":{"enum":["image","video","file","any"]},
    "acl":{"type":"object"}
    });
    for (ty, keys) in [
        (
            "string",
            "label instructions placeholder prepend append toolbar min_date max_date display on_label off_label taxonomy taxonomy_from_field picker_style layout item_label_field button_label placement tone body declaration_state",
        ),
        (
            "boolean",
            "required show_in_list public translatable responsive multiple allow_null allow_alpha sync_entry_terms open_by_default multi_expand endpoint",
        ),
        (
            "integer",
            "width min_chars max_chars rows max_bytes min_items max_items",
        ),
        ("number", "min max step"),
    ] {
        for key in keys.split_whitespace() {
            props[key] = json!({"type":ty});
        }
    }
    let mut rules = vec![
        json!({"if":{"required":["endpoint"],"properties":{"type":{"const":"accordion"},"endpoint":{"const":true}}},
               "else":{"required":["label"],"properties":{"label":{"minLength":1}}}}),
        json!({"if":{"properties":{"type":{"enum":["range","number"]}}},"then":{"properties":{"default":{"type":["number","null"]},"step":{"exclusiveMinimum":0}}}}),
        json!({"if":{"properties":{"type":{"const":"boolean"}}},"then":{"properties":{"default":{"type":["boolean","null"]}}}}),
        json!({"if":{"properties":{"type":{"const":"message"}}},"then":{"required":["body"]}}),
    ];
    if kind != "field" {
        rules.push(json!({"properties":{"type":{"not":{"const":"secret"}}}}));
    }
    for (types, rule) in [
        (
            vec!["group", "repeater"],
            json!({"required":["fields"],"properties":{"fields":{"minItems":1}}}),
        ),
        (
            vec!["secret"],
            json!({"properties":{"default":{"type":"null"}}}),
        ),
        (vec!["range"], json!({"required":["min","max"]})),
        (
            vec!["select"],
            json!({"oneOf":[{"required":["options"],"properties":{"options":{"minItems":1}}},{"required":["options_source"],"properties":{"options":{"maxItems":0}}}]}),
        ),
        (
            vec!["checkbox", "radio_buttons"],
            json!({"required":["options"],"properties":{"options":{"minItems":1}}}),
        ),
    ] {
        rules.push(json!({"if":{"properties":{"type":{"enum":types}}},"then":rule}));
    }
    rules.push(json!({"if":{"required":["responsive"],"properties":{"responsive":{"const":true}}},"then":{"properties":{"type":{"enum":["select","radio_buttons","number","range","spacing"]},"multiple":{"const":false},"options_source":false}}}));
    rules.push(json!({"if":{"required":["css_var"]},"then":{"properties":{"type":{"enum":["select","radio_buttons","number","range","spacing","media","color"]},"multiple":{"const":false},"options_source":false}}}));
    let field = json!({"type":"object","required":["key","type"],"additionalProperties":false,"properties":props,"allOf":rules});
    let directive = json!({"type":"object","required":["use_field_set"],"additionalProperties":false,"properties":{
    "use_field_set":{"type":"string","pattern":"^[a-z0-9-]+/[a-z0-9_-]+$"},
    "key":{"type":"string"},"label":{"type":"string"},"flatten":{"type":"boolean"},"open_by_default":{"type":"boolean"},
    "pick":{"$ref":"#/$defs/strings"},"omit":{"$ref":"#/$defs/strings"},"defaults":{"type":"object"},
    "conditions":{"$ref":"#/$defs/conditions"},"field_conditions":{"type":"object","additionalProperties":{"$ref":"#/$defs/conditions"}},"field_css_vars":{"type":"object","additionalProperties":{"type":"string"}}
    }});
    let conditions = json!({"type":"array","items":{"type":"array","items":{"type":"object","additionalProperties":false,"required":["field","op"],"properties":{"field":{"type":"string"},"op":{"enum":["eq","neq","empty","not_empty","contains","gt","lt","in"]},"value":true}}}});
    let mut definitions = json!({
    "field":field,"directive":directive,"conditions":conditions,
    "strings":{"type":"array","items":{"type":"string"}},
    "entry":{"oneOf":[{"$ref":"#/$defs/field"},{"$ref":"#/$defs/directive"}]},
    "definition":{"type":"object","required":["title","fields"],"additionalProperties":false,"properties":{"title":{"type":"string"},"description":{"type":"string"},"fields":{"type":"array","items":{"$ref":"#/$defs/entry"}}}},
    "group":{"type":"object","required":["local_key","title","fields"],"properties":{"local_key":{"type":"string"},"title":{"type":"string"},"fields":{"type":"array","items":{"$ref":"#/$defs/content"}}}}
    });
    if kind == "theme" {
        definitions["menuSlot"] = json!({"oneOf":[{"type":"string"},{"type":"object","anyOf":[{"required":["key"]},{"required":["slot_key"]}]}]});
        for (key, context) in [
            ("option", crate::field_schema::FieldContext::Options),
            ("content", crate::field_schema::FieldContext::Content),
        ] {
            let mut specialized = definitions["field"].clone();
            let accepted: Vec<_> = crate::field_discovery::TYPES
                .iter()
                .filter(|t| context.supports_type(**t))
                .collect();
            let props = &mut specialized["properties"];
            props["type"] = json!({"enum":accepted});
            props["fields"]["items"] = json!({"$ref":format!("#/$defs/{key}")});
            props["responsive"] = json!({"const":false});
            props["css_var"] = json!(false);
            props["options_source"] = json!(false);
            definitions[key] = specialized;
        }
    } else {
        definitions.as_object_mut().unwrap().remove("group");
    }
    definitions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block_schema::resolve_theme_field_sets,
        field_schema::{FieldContext, FieldSpec, validate_field_specs},
    };
    #[test]
    fn shared_draft_fixtures_match_rust() {
        let fixtures: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../scripts/fixtures/theme-schemas/expectations.json"
        ))
        .unwrap();
        for f in fixtures {
            let data = f["data"].clone();
            let valid = match f["kind"].as_str().unwrap() {
                "field" => serde_json::from_value::<FieldSpec>(data)
                    .is_ok_and(|s| validate_field_specs(&[s], FieldContext::StudioBlock).is_ok()),
                "field-set" => serde_json::from_value(json!({"sample":data}))
                    .is_ok_and(|sets| resolve_theme_field_sets("demo", &sets).is_ok()),
                "builder" => {
                    serde_json::from_value::<crate::builder::BuilderDocument>(data).is_ok()
                }
                _ => panic!("unrecognized fixture"),
            };
            assert_eq!(json!(valid), f["rust"], "{f}");
        }
    }
}
