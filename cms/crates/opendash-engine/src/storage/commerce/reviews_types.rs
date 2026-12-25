use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicProductReviewView {
    pub id: i64,
    pub entry_id: i64,
    pub rating: i64,
    pub author_name: String,
    pub title: String,
    pub body: String,
    pub verified_purchase: bool,
    pub admin_reply: Option<String>,
    pub admin_replied_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductReviewSummary {
    pub approved_count: i64,
    pub average_rating: f64,
    /// Counts ordered [1-star, 2-star, 3-star, 4-star, 5-star].
    pub counts_by_star: [i64; 5],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PublicProductReviewsPage {
    pub items: Vec<PublicProductReviewView>,
    pub summary: ProductReviewSummary,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewSubmissionHookPayloads {
    pub submitted: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitProductReviewResponse {
    pub review: PublicProductReviewView,
    pub status: String,
    #[serde(skip_serializing)]
    pub hook_payloads: Option<ReviewSubmissionHookPayloads>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitProductReviewInput {
    pub rating: i64,
    pub author_name: String,
    #[serde(default)]
    pub author_email: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    pub body: String,
    #[serde(default)]
    pub order_number: Option<String>,
    #[serde(default)]
    pub lookup_token: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ReviewCustomerAuth<'a> {
    pub id: i64,
    pub email: &'a str,
    pub email_verified: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ReviewOrderProof<'a> {
    pub order_number: &'a str,
    pub lookup_token: &'a str,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ReviewPurchaseAuth<'a> {
    pub customer: Option<ReviewCustomerAuth<'a>>,
    pub receipt: Option<ReviewOrderProof<'a>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminReviewQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub entry_id: Option<i64>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminProductReviewDto {
    pub id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub customer_id: Option<i64>,
    pub order_id: Option<i64>,
    pub rating: i64,
    pub author_name: String,
    pub author_email: Option<String>,
    pub title: String,
    pub body: String,
    pub verified_purchase: bool,
    pub status: String,
    pub admin_reply: Option<String>,
    pub admin_replied_at: Option<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminReviewsListResponse {
    pub items: Vec<AdminProductReviewDto>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

/// Public/REST-v1/MCP moderation representation with PII (`author_email`, `customer_id`) stripped.
#[derive(Debug, Clone, Serialize)]
pub struct SafeProductReviewDto {
    pub id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub order_id: Option<i64>,
    pub rating: i64,
    pub author_name: String,
    pub title: String,
    pub body: String,
    pub verified_purchase: bool,
    pub status: String,
    pub admin_reply: Option<String>,
    pub admin_replied_at: Option<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SafeReviewsListResponse {
    pub items: Vec<SafeProductReviewDto>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

impl From<AdminProductReviewDto> for SafeProductReviewDto {
    fn from(r: AdminProductReviewDto) -> Self {
        Self {
            id: r.id,
            entry_id: r.entry_id,
            product_title: r.product_title,
            product_slug: r.product_slug,
            order_id: r.order_id,
            rating: r.rating,
            author_name: r.author_name,
            title: r.title,
            body: r.body,
            verified_purchase: r.verified_purchase,
            status: r.status,
            admin_reply: r.admin_reply,
            admin_replied_at: r.admin_replied_at,
            version: r.version,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

impl From<AdminReviewsListResponse> for SafeReviewsListResponse {
    fn from(resp: AdminReviewsListResponse) -> Self {
        Self {
            items: resp.items.into_iter().map(Into::into).collect(),
            total: resp.total,
            page: resp.page,
            limit: resp.limit,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModerateReviewInput {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub admin_reply: Option<String>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}
