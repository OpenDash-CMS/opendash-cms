use super::{cache_types::BuilderDiagnostic,loop_list_renderer::empty_state_options,render::escape_html};
use crate::{content_render::{core_l10n,CoreL10n},storage::builder::{ListResults,ResolvedList}};
use opendash_core::builder::BlockNode;
use serde_json::Value;
use std::{collections::BTreeMap,fmt::Write};

fn fallback(props:&BTreeMap<String,Value>,l10n:&CoreL10n)->Option<String>{
    let (hide,message)=empty_state_options(props,l10n);
    (!hide).then(||format!("<p class=\"builder-list-empty\">{}</p>",escape_html(&message)))
}

pub(super) fn empty(node:&BlockNode,props:&BTreeMap<String,Value>,l10n:&CoreL10n,preview:bool,diagnostics:&mut Vec<BuilderDiagnostic>)->Option<String>{
    if preview {diagnostics.push(BuilderDiagnostic::basic(node.id.clone(),"list_scope_limit"))}
    fallback(props,l10n)
}

pub(super) fn render(node:&BlockNode,lists:&ListResults,locale:&str)->Option<String>{
    let Some(ResolvedList::Terms(terms))=lists.get(&node.id) else {return None};
    if terms.is_empty(){return fallback(&node.props,&core_l10n(locale))}
    let count=node.props.get("show_count")==Some(&Value::Bool(true));
    let mut html=String::from("<ul class=\"builder-term-list\">");
    for term in terms{
        write!(&mut html,"<li><a href=\"{}\">{}</a>",escape_html(&term.href),escape_html(&term.name)).unwrap();
        if count{write!(&mut html," <span class=\"builder-term-count\">({})</span>",term.count).unwrap();}
        html.push_str("</li>");
    }
    html.push_str("</ul>");
    Some(html)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::storage::builder::DirectoryTerm;
    #[test]
    fn directory_escapes_terms_and_honors_empty_settings(){
        let mut node:BlockNode=serde_json::from_value(serde_json::json!({"id":"terms","block_id":"core/term-list","props":{"show_count":true}})).unwrap();
        let mut lists=ListResults::new();
        lists.insert(node.id.clone(),ResolvedList::Terms(vec![DirectoryTerm{name:"Tea & <B>".into(),href:"/tea/".into(),count:2}]));
        let html=render(&node,&lists,"en").unwrap();
        assert!(html.contains("Tea &amp; &lt;B&gt;") && html.contains("(2)"));
        lists.insert(node.id.clone(),ResolvedList::Terms(vec![]));
        node.props.insert("empty_state".into(),serde_json::json!({"hide_if_empty":true}));
        assert!(render(&node,&lists,"en").is_none());
    }
}
