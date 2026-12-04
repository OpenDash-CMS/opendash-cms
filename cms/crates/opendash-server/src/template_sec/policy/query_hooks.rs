pub trait TemplateQueryExecutor: Send + Sync {
    fn install_into(self: std::sync::Arc<Self>, env: &mut minijinja::Environment<'_>);
    fn drain_richtext_nonces(
        &self,
        target: &mut super::super::RichTextNonceTable,
    ) -> Result<(), &'static str>;
}
