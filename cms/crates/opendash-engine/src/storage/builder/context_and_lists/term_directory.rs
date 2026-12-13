use super::*;

#[derive(Debug)]
pub struct DirectoryTerm {
    pub name: String,
    pub href: String,
    pub count: i64,
}

/// Only a resolved route or an authorized preview can supply this identity.
#[derive(Clone, Copy)]
pub(crate) enum ListScope<'a> {
    None,
    Single(i64),
    Archive(&'a str, i64),
}
impl<'a> ListScope<'a> {
    pub(crate) fn from_template(
        data: Option<&'a crate::content_render::TemplateRenderData<'_>>,
    ) -> Self {
        if let Some(term) = data.and_then(|d| d.term) {
            Self::Archive(&term.kind, term.id)
        } else {
            data.and_then(|d| d.entry)
                .map_or(Self::None, |e| Self::Single(e.id))
        }
    }
}

pub(super) async fn directory(
    conn: &mut SqliteConnection,
    props: &BTreeMap<String, Value>,
    locale: &str,
) -> ApiResult<ResolvedList> {
    let kind = props
        .get("taxonomy_key")
        .and_then(Value::as_str)
        .unwrap_or("category");
    let manual = props.get("query_mode").and_then(Value::as_str) == Some("manual");
    let selection: Vec<i64> = props
        .get("include_ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| parse_positive_i64_prop(Some(v)))
        .take(24)
        .collect();
    let limit = if manual {
        24
    } else {
        props
            .get("limit")
            .and_then(Value::as_i64)
            .unwrap_or(6)
            .clamp(1, 48)
    };
    let roots = !manual && props.get("parent_only") == Some(&Value::Bool(true));
    let hide = !manual && props.get("hide_empty") != Some(&Value::Bool(false));
    // Join the canonical public route before LIMIT. Counting only eligible
    // direct assignments prevents private types and disabled providers leaking.
    let rows:Vec<(String,String,i64)>=sqlx::query_as(
        "WITH selected AS (
          SELECT src.translation_group_id AS grp, min(CAST(j.key AS INTEGER)) AS pos
          FROM json_each(?1) j JOIN taxonomy_terms src ON src.id=j.value
          WHERE src.kind=?2 GROUP BY src.translation_group_id
        ), candidates AS (
          SELECT t.id,t.name,c.path,min(s.pos) AS pos
          FROM taxonomy_terms t
          JOIN taxonomy_definitions d ON d.key=t.kind AND d.public=1 AND d.provider_status='active' AND d.declaration_state='declared'
          JOIN site_locales sl ON sl.code=t.locale AND sl.enabled=1 AND sl.deleted_at IS NULL
          JOIN permalink_route_claims c ON c.target_kind='term' AND c.target_id=CAST(t.id AS TEXT) AND c.locale=t.locale
          LEFT JOIN selected s ON s.grp=t.translation_group_id
          WHERE t.kind=?2 AND t.locale=?3 AND (?4=0 OR s.pos IS NOT NULL)
            AND (?5=0 OR t.parent_id IS NULL)
            AND (sl.is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1)
          GROUP BY t.id,t.name,c.path
        ), counts AS (
          SELECT et.term_id,count(DISTINCT e.id) AS n FROM candidates t
          JOIN entry_terms et ON et.term_id=t.id
          JOIN content_entries e ON e.id=et.entry_id AND e.locale=?3
            AND e.trashed_at IS NULL AND e.publication_status='published' AND e.content_type_key!='pattern'
          JOIN content_types ct ON ct.key=e.content_type_key AND ct.provider_status='active'
            AND COALESCE(json_extract(ct.definition_json,'$.settings.public'),1)=1
          LEFT JOIN content_type_taxonomy_overrides o ON o.content_type_key=ct.key
          WHERE (o.content_type_key IS NOT NULL AND EXISTS (SELECT 1 FROM json_each(o.taxonomies_json) v WHERE v.value=?2))
             OR (o.content_type_key IS NULL AND EXISTS (SELECT 1 FROM content_type_taxonomy_eligibility el
                 WHERE el.content_type_key=ct.key AND el.taxonomy_kind=?2 AND el.provider_status='active' AND el.declaration_state='declared'))
          GROUP BY et.term_id
        )
        SELECT t.name,t.path,coalesce(n,0) FROM candidates t LEFT JOIN counts ON counts.term_id=t.id
        WHERE (?6=0 OR n>0)
        ORDER BY CASE WHEN ?4 THEN t.pos END,t.name COLLATE NOCASE,t.id LIMIT ?7")
        .bind(serde_json::to_string(&selection)?).bind(kind).bind(locale).bind(manual).bind(roots).bind(hide).bind(limit)
        .fetch_all(conn).await?;
    Ok(ResolvedList::Terms(
        rows.into_iter()
            .map(|(name, href, count)| DirectoryTerm { name, href, count })
            .collect(),
    ))
}

pub(super) async fn contextual_terms(
    conn: &mut SqliteConnection,
    scope: ListScope<'_>,
    source: &str,
    kind: &str,
    ty: &str,
    locale: &str,
    descendants: bool,
) -> ApiResult<Option<Vec<i64>>> {
    let (term, entry) = match (scope, source) {
        (ListScope::Single(id), "entry_terms") => (None, Some(id)),
        (ListScope::Archive(t, id), "current_term") if t == kind => (Some(id), None),
        _ => return Ok(Some(vec![])),
    };
    let enabled = crate::storage::content::load_effective_taxonomies_in_tx(conn, ty).await?;
    if !enabled.iter().any(|t| t == kind) {
        return Ok(Some(vec![]));
    }
    let roots:Vec<i64>=sqlx::query_scalar(
        "SELECT DISTINCT t.id FROM taxonomy_terms t
           JOIN taxonomy_definitions d ON t.kind=d.key AND d.public=1 AND d.provider_status='active' AND d.declaration_state='declared'
         WHERE t.kind=?1 AND t.locale=?2 AND (?3=0 OR d.hierarchical=1)
           AND (t.id=?4 OR t.id IN (SELECT et.term_id FROM entry_terms et JOIN content_entries e ON e.id=et.entry_id
                 WHERE e.id=?5 AND e.locale=?2 AND e.trashed_at IS NULL))
         ORDER BY t.id LIMIT 25")
        .bind(kind).bind(locale).bind(descendants).bind(term).bind(entry).fetch_all(&mut *conn).await?;
    if roots.len() > 24 {
        return Ok(None);
    }
    if descendants && !roots.is_empty() && !bounded_tree(conn, kind, locale, &roots).await? {
        return Ok(None);
    }
    Ok(Some(roots))
}

// Check a sentinel level and result before handing the verified roots to the
// published list resolver. UNION bounds overlaps. A cycle reaches level 33.
async fn bounded_tree(
    conn: &mut SqliteConnection,
    kind: &str,
    locale: &str,
    roots: &[i64],
) -> ApiResult<bool> {
    let (count, depth): (i64, i64) = sqlx::query_as(
        "WITH RECURSIVE scope(id,depth) AS (
            SELECT value,1 FROM json_each(?1)
            UNION
            SELECT t.id,s.depth+1 FROM scope s JOIN taxonomy_terms t ON t.parent_id=s.id
            WHERE s.depth<=32 AND t.kind=?2 AND t.locale=?3 LIMIT 16897
         ) SELECT count(DISTINCT id),max(depth) FROM scope",
    )
    .bind(serde_json::to_string(roots)?)
    .bind(kind)
    .bind(locale)
    .fetch_one(conn)
    .await?;
    Ok(count <= 512 && depth <= 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn directory_scope_visibility_locale_and_limits() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::storage::migrator().run(&db).await.unwrap();
        crate::storage::page::ensure_embedded_core_blocks(&db)
            .await
            .unwrap();
        let mut tx = db.begin().await.unwrap();
        sqlx::raw_sql("INSERT INTO site_locales(code,bcp47_tag,label,direction,is_default,enabled,position) VALUES('en','en','English','ltr',0,1,1);
            UPDATE site_locales_state SET multilingual_enabled=1 WHERE id=1;
            INSERT INTO taxonomy_terms(id,kind,locale,translation_group_id,name,slug) VALUES
              (9001,'category','vi','a-r09','A','a-r09'),(9002,'category','vi','b-r09','B','b-r09'),
              (9003,'category','en','a-r09','EN','a-r09'),(9004,'category','vi','no-route','X','x-r09');
            INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES
              ('/a-r09','term','9001','vi'),('/b-r09','term','9002','vi'),('/en/a-r09','term','9003','en');
            INSERT INTO content_entries(id,content_type_key, slug,title,values_json,publication_status,locale,translation_group_id) VALUES
              (8101,'post','r09-one','One','{}','draft','vi','p-r09'),
              (8102,'post','r09-two','Two','{}','draft','vi','q-r09'),
              (8103,'post','r09-three','Three','{}','draft','vi','r-r09');
            UPDATE content_entries SET publication_status='published' WHERE id IN (8101,8102);
            INSERT INTO entry_terms(entry_id,term_id) VALUES(8101,9001),(8102,9001),(8103,9002);")
            .execute(&mut *tx).await.unwrap();
        let props = BTreeMap::from([("taxonomy_key".to_owned(), json!("category"))]);
        let ResolvedList::Terms(items) = directory(&mut tx, &props, "vi").await.unwrap() else {
            panic!()
        };
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].href.as_str(), items[0].count), ("/a-r09", 2));
        let mut manual = props.clone();
        manual.insert("query_mode".into(), json!("manual"));
        manual.insert("include_ids".into(), json!([9002, 9003, 9001, 9004]));
        let ResolvedList::Terms(items) = directory(&mut tx, &manual, "vi").await.unwrap() else {
            panic!()
        };
        assert_eq!(
            items.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["B", "A"]
        );
        let ResolvedList::Terms(items) = directory(&mut tx, &manual, "en").await.unwrap() else {
            panic!()
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].href, "/en/a-r09");
        let mut budget = crate::template_sec::RenderBudget::new();
        for (scope, source, exclude, want) in [
            (ListScope::None, "entry_terms", true, 0),
            (ListScope::Single(8101), "entry_terms", true, 1),
            (ListScope::Single(8101), "entry_terms", false, 2),
            (
                ListScope::Archive("category", 9001),
                "current_term",
                true,
                2,
            ),
            (ListScope::Archive("tag", 9001), "current_term", true, 0),
            (
                ListScope::Archive("category", 9002),
                "current_term",
                true,
                0,
            ),
            (
                ListScope::Archive("category", 9003),
                "current_term",
                true,
                0,
            ),
        ] {
            let doc:BuilderDocument=serde_json::from_value(json!({"schema_version":1,"blocks":[{"id":"posts","block_id":"core/list","props":{"type_key":"post","term_source":source,"taxonomy_key":"category","exclude_current":exclude}}]})).unwrap();
            let result = resolve_lists_in_tx_for_locale_inner(
                &mut tx,
                &doc,
                &BTreeMap::new(),
                Some("vi"),
                false,
                if let ListScope::Single(id) = scope {
                    Some(id)
                } else {
                    None
                },
                scope,
                Some(&mut budget),
            )
            .await
            .unwrap();
            let ResolvedList::Page { items, .. } = &result["posts"] else {
                panic!()
            };
            assert_eq!(items.len(), want);
        }
        let doc: BuilderDocument = serde_json::from_value(
            json!({"schema_version":1,"blocks":[{"id":"terms","block_id":"core/term-list"}]}),
        )
        .unwrap();
        for allow in [true, false] {
            assert_eq!(
                resolve_lists_in_tx_for_locale_with_budget(
                    &mut tx,
                    &doc,
                    &BTreeMap::new(),
                    Some("vi"),
                    &mut budget
                )
                .await
                .is_ok(),
                allow
            );
        }
        // One existing assignment plus 23 more is still eligible. The 25th
        // must produce a diagnostic instead of silently selecting 24 roots.
        sqlx::raw_sql("WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n<23)
            INSERT INTO taxonomy_terms(id,kind,locale,translation_group_id,name,slug)
            SELECT 9100+n,'category','vi','root-'||n,'Root '||n,'root-'||n FROM seq;
            INSERT INTO entry_terms(entry_id,term_id) SELECT 8101,id FROM taxonomy_terms WHERE id BETWEEN 9101 AND 9123;")
            .execute(&mut *tx).await.unwrap();
        for expected in [Some(24), None] {
            let roots = contextual_terms(
                &mut tx,
                ListScope::Single(8101),
                "entry_terms",
                "category",
                "post",
                "vi",
                false,
            )
            .await
            .unwrap();
            assert_eq!(roots.map(|ids| ids.len()), expected);
            if expected.is_some() {
                sqlx::query("INSERT INTO entry_terms(entry_id,term_id) VALUES (8101,9002)")
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
        }
    }
    #[tokio::test]
    async fn stop_before_partial_descendants() {
        let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mut conn = db.acquire().await.unwrap();
        sqlx::raw_sql("CREATE TABLE taxonomy_terms(id INTEGER PRIMARY KEY,parent_id INTEGER,kind TEXT,locale TEXT);
            WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n<512)
            INSERT INTO taxonomy_terms SELECT n,n-1,'category','vi' FROM seq;").execute(&mut *conn).await.unwrap();
        for (id, ok) in [(481, true), (480, false)] {
            assert_eq!(
                bounded_tree(&mut conn, "category", "vi", &[id])
                    .await
                    .unwrap(),
                ok
            );
        }
        sqlx::query("UPDATE taxonomy_terms SET parent_id=1 WHERE id>1")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert!(
            bounded_tree(&mut conn, "category", "vi", &[1])
                .await
                .unwrap()
        );
        sqlx::query("INSERT INTO taxonomy_terms VALUES(513,1,'category','vi')")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert!(
            !bounded_tree(&mut conn, "category", "vi", &[1])
                .await
                .unwrap()
        );
        sqlx::query("UPDATE taxonomy_terms SET parent_id=id WHERE id=2")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert!(
            !bounded_tree(&mut conn, "category", "vi", &[2])
                .await
                .unwrap()
        );
    }
}
