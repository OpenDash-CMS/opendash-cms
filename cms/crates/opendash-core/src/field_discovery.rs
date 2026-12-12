//! Public, static authoring metadata. Never hydrate a site's values here.
use crate::{
    block_schema::core_field_set_registry,
    field_schema::{FieldContext, FieldType, FieldType::*},
};
use serde_json::{Value, json};

pub const TYPES: &[FieldType] = &[
    Text,
    Textarea,
    Number,
    Range,
    Email,
    Url,
    Secret,
    Richtext,
    Media,
    Gallery,
    Link,
    Select,
    Checkbox,
    RadioButtons,
    Boolean,
    Color,
    Icon,
    Date,
    Datetime,
    Time,
    Spacing,
    EntryRef,
    TermRef,
    Group,
    Repeater,
    Tab,
    Accordion,
    Message,
];

fn contexts(t: FieldType) -> Vec<FieldContext> {
    use FieldContext::*;
    [Content, Term, Options, OwnerSettings, StudioBlock]
        .into_iter()
        .filter(|c| c.supports_type(t))
        .collect()
}

pub fn types() -> Value {
    let mut items = TYPES.to_vec();
    items.sort_by_key(|t| t.as_str());
    json!({"items":items.into_iter().map(|t|json!({"id":t,"contexts":contexts(t)})).collect::<Vec<_>>()})
}
pub fn sets() -> Value {
    json!({"items":core_field_set_registry().iter().map(|(id,s)|json!({"id":id,"title":s.title,"field_keys":s.fields.iter().map(|f|&f.key).collect::<Vec<_>>()})).collect::<Vec<_>>()})
}
pub fn set_detail(id: &str) -> Option<Value> {
    core_field_set_registry()
        .get(id)
        .map(|s| json!({"id":id,"title":s.title,"fields":s.fields}))
}

fn sample(t: FieldType) -> (Value, Value) {
    let media = json!({"type":"string","pattern":"^[a-f0-9]{64}$"});
    let text = json!({"type":"string"});
    match t {
        Number | Range => (json!({"type":"number"}), json!(4)),
        Boolean => (json!({"type":"boolean"}), json!(true)),
        EntryRef | TermRef => (json!({"type":"integer","minimum":1}), json!(1)),
        Group => (json!({"type":"object"}), json!({"caption":"News"})),
        Repeater => (
            json!({"type":"array","items":{"type":"object"}}),
            json!([{"caption":"News"}]),
        ),
        Link => (
            json!({"type":"object","properties":{"url":text,"label":text,"new_tab":{"type":"boolean"},"nofollow":{"type":"boolean"}}}),
            json!({"url":"/","label":"Home","new_tab":false,"nofollow":false}),
        ),
        Spacing => (
            json!({"type":"object","propertyNames":{"enum":["top","right","bottom","left"]},"additionalProperties":{"type":"number"}}),
            json!({"top":4}),
        ),
        Media => (media, json!("a".repeat(64))),
        Gallery => (
            json!({"type":"array","items":media,"uniqueItems":true}),
            json!(["a".repeat(64)]),
        ),
        Checkbox => (
            json!({"type":"array","items":text,"uniqueItems":true}),
            json!(["post"]),
        ),
        Tab | Accordion | Message => (json!({"type":"null"}), Value::Null),
        Secret => (json!({"type":"string","writeOnly":true}), Value::Null),
        Text | Textarea | Richtext | Email | Url | Select | RadioButtons | Color | Icon | Date
        | Datetime | Time => (
            text,
            json!(match t {
                Email => "author@example.org",
                Url => "/",
                Color => "#334455",
                Icon => "star",
                Date => "2026-01-01",
                Time => "12:00",
                Datetime => "2026-01-01T12:00:00Z",
                _ => "post",
            }),
        ),
    }
}

fn variant(t: FieldType, multi: bool, dynamic: bool, resp: bool) -> Value {
    let (mut schema, mut value) = sample(t);
    let mut spec = json!({"type":t,"key":"example","label":"Example"});
    let mut when = json!({});
    match t {
        Range => {
            spec["min"] = json!(0);
            spec["max"] = json!(10);
        }
        EntryRef => spec["target_types"] = json!(["post"]),
        TermRef => spec["taxonomy"] = json!("category"),
        Group | Repeater => {
            spec["fields"] = json!([{"key":"caption","type":"text","label":"Caption"}]);
            if t == Repeater {
                spec["max_items"] = json!(4);
            }
        }
        Message => spec["body"] = json!("Help"),
        Select if dynamic => spec["options_source"] = json!("content_types"),
        Select | RadioButtons | Checkbox => {
            spec["options"] = json!([{"value":"post","label":"Post"}])
        }
        _ => {}
    }
    if matches!(t, Select | EntryRef | TermRef) {
        when["multiple"] = json!(multi);
        if multi {
            spec["multiple"] = json!(true);
            schema = json!({"type":"array","items":schema,"uniqueItems":true});
            value = json!([value]);
        }
    }
    if t == Select {
        when["has_options_source"] = json!(dynamic);
    }
    if matches!(t, Number | Range | Select | RadioButtons | Spacing) {
        when["responsive"] = json!(resp);
    }
    if resp {
        spec["responsive"] = json!(true);
        let vp = json!({"anyOf":[schema,{"type":"null"}]});
        schema = json!({"anyOf":[schema,{"type":"object","properties":{"desktop":vp,"tablet":vp,"mobile":vp},"additionalProperties":false}]});
        value = json!({"desktop":value});
    }
    let mut out = json!({"when":when,"constraints":{"contexts":contexts(t),"top_level_only":resp,"outside_repeater":dynamic},"input_schema":schema});
    if t == Repeater || t.is_ui_only() {
        out["constraints"]["outside_repeater"] = json!(true);
    }
    if dynamic || resp {
        out["constraints"]["contexts"] = json!(["studio_block"]);
    }
    if t == Secret {
        out["constraints"]["write_only"] = json!(true);
        out["constraints"]["default"] = Value::Null;
        return out;
    }
    if t.is_ui_only() {
        out["constraints"]["stored"] = json!(false);
        out["example"] = json!({"declaration":spec});
        return out;
    }
    out["value_schema"] = schema;
    out["example"] = json!({"declaration":spec,"input":value,"stored":value});
    out
}

pub fn type_detail(id: &str) -> Option<Value> {
    let t = *TYPES.iter().find(|t| t.as_str() == id)?;
    let mut variants = vec![variant(t, false, false, false)];
    if matches!(t, Select | EntryRef | TermRef) {
        variants.push(variant(t, true, false, false));
    }
    if t == Select {
        for multi in [false, true] {
            variants.push(variant(t, multi, true, false));
        }
    }
    if matches!(t, Number | Range | Select | RadioButtons | Spacing) {
        variants.push(variant(t, false, false, true));
    }
    Some(json!({"id":t,"contexts":contexts(t),"variants":variants}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_examples_follow_rust_rules() {
        use crate::field_schema::{FieldSpec, validate_field_specs, validate_field_value};
        for &t in TYPES {
            let detail = type_detail(t.as_str()).unwrap();
            for v in detail["variants"].as_array().unwrap() {
                let Some(example) = v.get("example") else {
                    assert_eq!(t, Secret);
                    continue;
                };
                let spec: FieldSpec =
                    serde_json::from_value(example["declaration"].clone()).unwrap();
                let specs = std::slice::from_ref(&spec);
                validate_field_specs(specs, FieldContext::StudioBlock)
                    .unwrap_or_else(|e| panic!("{t:?}: {e}"));
                if !t.is_ui_only() {
                    validate_field_value(
                        &spec,
                        FieldContext::StudioBlock,
                        &example["input"],
                        true,
                        false,
                        false,
                        None,
                        specs,
                        &Default::default(),
                        None,
                        true,
                    )
                    .unwrap_or_else(|e| panic!("{t:?}: {e}"));
                }
            }
        }
    }
    #[test]
    fn metadata_matches_live_registry() {
        assert_eq!(types()["items"].as_array().unwrap().len(), 28);
        let catalog = sets();
        assert_eq!(catalog["items"].as_array().unwrap().len(), 20);
        for s in catalog["items"].as_array().unwrap() {
            let d = set_detail(s["id"].as_str().unwrap()).unwrap();
            assert_eq!(
                s["field_keys"],
                json!(
                    d["fields"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| &v["key"])
                        .collect::<Vec<_>>()
                )
            );
        }
        let secret = type_detail("secret").unwrap();
        assert_eq!(secret["contexts"], json!(["owner_settings"]));
        assert!(secret["variants"][0].get("example").is_none());
        let select = type_detail("select").unwrap();
        assert_eq!(select["variants"].as_array().unwrap().len(), 5);
        for v in select["variants"].as_array().unwrap() {
            let f = serde_json::from_value(v["example"]["declaration"].clone()).unwrap();
            crate::field_schema::validate_field_specs(&[f], FieldContext::StudioBlock).unwrap();
        }
    }
}
