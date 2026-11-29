use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct EntryAuthorView {
    pub id: i64,
    pub username: String,
}

pub fn build_entry_author_view(
    author_user_id: Option<i64>,
    author_username: Option<&str>,
) -> Option<EntryAuthorView> {
    let id = author_user_id?;
    let username = author_username?.trim();
    if username.is_empty() {
        return None;
    }
    Some(EntryAuthorView {
        id,
        username: username.to_owned(),
    })
}
