pub trait TemplateQueryExecutor: Send + Sync {
    fn commerce_session(&self) -> Option<bool> {
        None
    }
    fn install_into(self: std::sync::Arc<Self>, env: &mut minijinja::Environment<'_>);
    fn drain_richtext_nonces(
        &self,
        target: &mut super::super::RichTextNonceTable,
    ) -> Result<(), &'static str>;
    fn load_commerce_cart_json(&self) -> Option<serde_json::Value> {
        None
    }
}
