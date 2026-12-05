use super::*;
use serde_json::json;

#[test]
fn creates_canonical_hook_envelope() {
    let env = HookEnvelope::new(
        HookEvent::PageAfterSave,
        123,
        "evt_001",
        json!({ "block_type": "sample-theme/hero-banner" }),
    );
    assert_eq!(env.event.as_str(), "page/after_save");
    assert_eq!(env.correlation_id, "evt_001");
    let json = serde_json::to_value(&env).unwrap();
    assert_eq!(json["event"], "page/after_save");
    assert_eq!(json["occurred_at_ms"], 123);
    assert_eq!(serde_json::from_value::<HookEnvelope>(json).unwrap(), env);
}

#[test]
fn spec2_events_helpers_and_envelope_v2_roundtrip() {
    let cases = [
        (HookEvent::PageAfterSave, "page/after_save", false, false),
        (
            HookEvent::ContentBeforeSave,
            "content/before_save",
            false,
            false,
        ),
        (
            HookEvent::ContentAfterSave,
            "content/after_save",
            false,
            false,
        ),
        (
            HookEvent::PluginManualRun,
            "plugin/manual_run",
            false,
            false,
        ),
        (
            HookEvent::ContentAfterDelete,
            "content/after_delete",
            false,
            true,
        ),
        (
            HookEvent::ContentAfterPublish,
            "content/after_publish",
            false,
            true,
        ),
        (
            HookEvent::ContentAfterUnpublish,
            "content/after_unpublish",
            false,
            true,
        ),
        (
            HookEvent::ContactAfterSubmit,
            "contact/after_submit",
            false,
            true,
        ),
        (
            HookEvent::PluginAfterEnable,
            "plugin/after_enable",
            false,
            true,
        ),
        (
            HookEvent::PluginAfterDisable,
            "plugin/after_disable",
            false,
            true,
        ),
        (
            HookEvent::SettingsAfterSave,
            "settings/after_save",
            false,
            true,
        ),
        (
            HookEvent::ThemeAfterActivate,
            "theme/after_activate",
            false,
            true,
        ),
        (
            HookEvent::FilterContentPrepareSave,
            "filter:content/prepare_save",
            true,
            false,
        ),
        (
            HookEvent::FilterContactBeforeSubmit,
            "filter:contact/before_submit",
            true,
            false,
        ),
        (HookEvent::FilterSeoHead, "filter:seo/head", true, false),
        (HookEvent::FilterEntryView, "filter:entry/view", true, false),
        (
            HookEvent::FilterRenderHead,
            "filter:render/head",
            true,
            false,
        ),
        (
            HookEvent::FilterRenderFooter,
            "filter:render/footer",
            true,
            false,
        ),
        (
            HookEvent::FilterRenderSlot,
            "filter:render/slot",
            true,
            false,
        ),
    ];
    for (ev, s, is_filter, is_async) in cases {
        assert_eq!(ev.as_str(), s);
        assert_eq!(ev.is_filter(), is_filter);
        assert_eq!(ev.is_async_hook(), is_async);
        let serialized = serde_json::to_value(ev).unwrap();
        assert_eq!(serialized, Value::String(s.to_string()));
        assert_eq!(serde_json::from_value::<HookEvent>(serialized).unwrap(), ev);
    }

    let env2 = PluginEnvelopeV2::new(
        EnvelopeKind::Hook,
        "content/after_publish",
        999,
        "corr_123",
        Some("vi".into()),
        ExecutionPrincipal::Editor,
        1,
        json!({ "entry_id": 42 }),
    );
    assert_eq!(env2.envelope_version, 2);
    let raw = serde_json::to_value(&env2).unwrap();
    assert_eq!(raw["envelope_version"], 2);
    assert_eq!(raw["principal"], "editor");
    assert_eq!(raw["kind"], "hook");
    assert_eq!(
        serde_json::from_value::<PluginEnvelopeV2>(raw).unwrap(),
        env2
    );
}
