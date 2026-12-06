//! Typed API contracts for all government KPI, org chart, scorecard, case, and status views.

pub use crate::db::{
    Agency, AiBatch, AiBatchStatus, ChainDocumentLinkSource, ChainDocumentStage, Department,
    DocumentDocType, DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic, DocumentOutcome,
    DocumentSourceSystem, LegislativeChainCurrentStage, LegislativeChainFrictionRating, Person,
    SyncRun, SyncRunMode, SyncRunStatus, SyncRunTrigger, TenureRoleKind,
};
pub use crate::features::sync::enrichment::AffectedGroup;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Unified neutral friction rating across documents, chains, and AI enrichments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FrictionLevel {
    Approved,
    Remarks,
    Rejected,
    Neutral,
}

impl From<LegislativeChainFrictionRating> for FrictionLevel {
    fn from(v: LegislativeChainFrictionRating) -> Self {
        match v {
            LegislativeChainFrictionRating::Approved => Self::Approved,
            LegislativeChainFrictionRating::Remarks => Self::Remarks,
            LegislativeChainFrictionRating::Rejected => Self::Rejected,
            LegislativeChainFrictionRating::Neutral => Self::Neutral,
        }
    }
}

impl From<DocumentEnrichmentFrictionRating> for FrictionLevel {
    fn from(v: DocumentEnrichmentFrictionRating) -> Self {
        match v {
            DocumentEnrichmentFrictionRating::Approved => Self::Approved,
            DocumentEnrichmentFrictionRating::Remarks => Self::Remarks,
            DocumentEnrichmentFrictionRating::Rejected => Self::Rejected,
            DocumentEnrichmentFrictionRating::Neutral => Self::Neutral,
        }
    }
}

impl From<DocumentOutcome> for FrictionLevel {
    fn from(v: DocumentOutcome) -> Self {
        match v {
            DocumentOutcome::Approved => Self::Approved,
            DocumentOutcome::Remarks => Self::Remarks,
            DocumentOutcome::Rejected => Self::Rejected,
            DocumentOutcome::Neutral => Self::Neutral,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PipelineCounts {
    pub dir: i64,
    pub sou: i64,
    pub remiss: i64,
    pub lagradsremiss: i64,
    pub prop: i64,
    pub bet: i64,
    pub sfs: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CycleTimeMetrics {
    /// Median calendar days from first pipeline document to decision (`bet` / `sfs`).
    /// `None` when fewer than `min_sample_size` completed multi-day chains exist.
    pub median_days: Option<f64>,
    pub sample_size: i64,
    pub min_sample_size: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AnswerSlaMetrics {
    pub total_questions: i64,
    pub answered_count: i64,
    pub unanswered_count: i64,
    /// Mean calendar days between submission and answer across answered questions/interpellations.
    pub avg_response_days: Option<f64>,
    /// Share (0–100) of answered questions/interpellations answered within 14 calendar days.
    pub within_14_days_pct: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FrictionCounts {
    pub approved: i64,
    pub remarks: i64,
    pub rejected: i64,
    pub neutral: i64,
    pub total_rated: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyActivityPoint {
    pub week_start: NaiveDate,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MinisterBadge {
    pub id: Uuid,
    pub slug: String,
    pub full_name: String,
    pub role_title: String,
    pub role_kind: TenureRoleKind,
    pub party: Option<String>,
    pub portrait_url: Option<String>,
    pub valid_from: NaiveDate,
    pub valid_to: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LatestEventSummary {
    pub title: String,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub published_date: NaiveDate,
    pub chain_slug: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentKpiBundle {
    pub pipeline: PipelineCounts,
    pub cycle_time: CycleTimeMetrics,
    pub answer_sla: AnswerSlaMetrics,
    pub friction: FrictionCounts,
    pub sparkline: Vec<WeeklyActivityPoint>,
    pub document_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentOverviewRow {
    pub id: Uuid,
    pub code: String,
    pub slug: String,
    pub name: String,
    pub is_prime_ministers_office: bool,
    pub ministers: Vec<MinisterBadge>,
    pub agency_count: i64,
    pub state_secretary_count: i64,
    pub kpis: DepartmentKpiBundle,
    pub latest_event: Option<LatestEventSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OverviewSummary {
    pub active_departments: i64,
    pub active_ministers: i64,
    pub active_state_secretaries: i64,
    pub total_agencies: i64,
    pub total_chains: i64,
    pub total_documents: i64,
    pub overall_pipeline: PipelineCounts,
    pub overall_cycle_time: CycleTimeMetrics,
    pub overall_answer_sla: AnswerSlaMetrics,
    pub overall_friction: FrictionCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedCaseItem {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub current_stage: LegislativeChainCurrentStage,
    pub department_code: Option<String>,
    pub department_name: Option<String>,
    pub department_slug: Option<String>,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub cycle_time_days: Option<i64>,
    pub document_count: i64,
    pub friction_rating: Option<FrictionLevel>,
    pub primary_code: Option<String>,
    pub ai_headline: Option<String>,
    pub ai_summary: Option<String>,
    pub ai_impacts: Vec<String>,
    /// The department's lead minister (departementschef), for faces next to each case.
    pub lead_minister: Option<MinisterBadge>,
    /// Everyday topic from the summary, or derived from the department when not summarized yet.
    pub topic: Option<DocumentEnrichmentTopic>,
    /// When the rules take effect, if a summarized document in the chain says so.
    pub in_force_date: Option<NaiveDate>,
    /// Annual net effect on the state budget in SEK (<0 cost, >0 saving/revenue, 0 within budget).
    pub budget_impact_sek: Option<i64>,
    /// Short neutral Swedish sentence about the financial effect, if stated.
    pub budget_impact_summary: Option<String>,
    /// Canonical groups mainly affected ("Vem påverkas"), for filtering.
    pub affected_groups: Vec<AffectedGroup>,
    /// Riksdag committee code (e.g. "CU", "FiU") if a committee report is part of the chain.
    pub committee_code: Option<String>,
}

/// "Den senaste veckan" in numbers, for the top of `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WeekDigest {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Days covered (7, widened to 30 when the last week was quiet).
    pub days: i64,
    /// New government steps: directives, inquiries, Lagrådet referrals, bills.
    pub new_proposals: i64,
    /// Riksdag decisions (committee reports voted) and new laws published.
    pub decided: i64,
    /// Proposals whose rules take effect within the next 90 days.
    pub in_force_soon: i64,
}

/// How many proposals there are per everyday topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TopicCount {
    pub topic: DocumentEnrichmentTopic,
    pub active: i64,
    pub total: i64,
}

/// One published government/Riksdag document in the "Senaste händelserna" feed on `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EventItem {
    pub document_id: Uuid,
    pub title: String,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub published_date: NaiveDate,
    pub chain_slug: Option<String>,
    pub source_url: String,
    pub department_code: Option<String>,
    pub department_name: Option<String>,
    /// Plain-Swedish summary headline when the document has been summarized.
    pub headline: Option<String>,
    pub lead_minister: Option<MinisterBadge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OverviewOutput {
    pub summary: OverviewSummary,
    pub latest_successful_sync: Option<SyncRun>,
    pub departments: Vec<DepartmentOverviewRow>,
    pub featured_cases: Vec<FeaturedCaseItem>,
    pub latest_events: Vec<EventItem>,
    pub parties: Vec<String>,
    pub week: WeekDigest,
    /// Proposals whose rules start applying from today on, soonest first.
    pub upcoming: Vec<FeaturedCaseItem>,
    pub topics: Vec<TopicCount>,
}

// --- Lagförslag (/lagforslag) ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentRef {
    pub code: String,
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CasesOutput {
    pub cases: Vec<FeaturedCaseItem>,
    pub departments: Vec<DepartmentRef>,
}

// --- Org Chart ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PoliticalStaffMember {
    pub id: Uuid,
    pub full_name: String,
    pub role_title: String,
    pub party: Option<String>,
    pub reports_to_name: Option<String>,
    pub valid_from: NaiveDate,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrgAgencyItem {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub org_number: Option<String>,
    pub category: String,
    pub source_name: String,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrgDepartmentNode {
    pub id: Uuid,
    pub code: String,
    pub slug: String,
    pub name: String,
    pub is_prime_ministers_office: bool,
    pub source_url: Option<String>,
    pub ministers: Vec<MinisterBadge>,
    pub political_staff: Vec<PoliticalStaffMember>,
    pub agencies: Vec<OrgAgencyItem>,
    pub kpis: DepartmentKpiBundle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrgChartOutput {
    pub prime_minister: Option<MinisterBadge>,
    pub prime_ministers_office: Option<OrgDepartmentNode>,
    pub departments: Vec<OrgDepartmentNode>,
    pub parties: Vec<String>,
    pub constitutional_notice: String,
    pub latest_sync_at: Option<DateTime<Utc>>,
}

// --- Minister Scorecard ---

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MinisterDetailInput {
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TenureHistoryItem {
    pub id: Uuid,
    pub department_code: String,
    pub department_name: String,
    pub role_title: String,
    pub role_kind: TenureRoleKind,
    pub valid_from: NaiveDate,
    pub valid_to: Option<NaiveDate>,
    pub is_current: bool,
}

/// One named review body (e.g. Lagrådet, JK, SKR) and its main remark/stance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRemarkItem {
    pub body: String,
    pub stance: FrictionLevel,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnrichmentSummary {
    pub prompt_version: String,
    pub model: String,
    pub headline: String,
    pub summary: String,
    pub impacts: Vec<String>,
    pub friction_rating: Option<FrictionLevel>,
    pub friction_rationale: Option<String>,
    /// Plain explainer (problem, proposal, effect, example, affected); present from prompt v2.
    pub explainer: Option<PlainExplainer>,
    /// Everyday topic (from prompt v3).
    pub topic: Option<DocumentEnrichmentTopic>,
    /// When the rules take effect, if the document says so (from prompt v3).
    pub in_force_date: Option<NaiveDate>,
    /// Annual net effect on the state budget in SEK (from prompt v4).
    pub budget_impact_sek: Option<i64>,
    /// Short summary of financial consequences (from prompt v4).
    pub budget_impact_summary: Option<String>,
    /// Canonical affected groups (from prompt v4, or derived from `explainer.affected`).
    pub affected_groups: Vec<AffectedGroup>,
    /// Named review bodies (Lagrådet, remissinstanser) and their remarks (from prompt v4).
    pub review_remarks: Vec<ReviewRemarkItem>,
}

/// "Förklarat enkelt" – the same five answers for every summarized document.
/// Stored snake_case in `document_enrichments.explainer_json`, served camelCase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlainExplainer {
    pub problem: String,
    pub proposal: String,
    pub expected_effect: String,
    pub example: String,
    pub affected: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PipelineChainItem {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub document_count: i64,
    pub friction_rating: Option<FrictionLevel>,
    pub primary_code: Option<String>,
    pub ai_headline: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogEntry {
    pub document_id: Uuid,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub status_text: Option<String>,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
    pub chain_slug: Option<String>,
    pub enrichment: Option<EnrichmentSummary>,
    pub outcome: Option<FrictionLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ParliamentQuestionItem {
    pub document_id: Uuid,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
    /// Calendar days between submission and answer (or days waiting so far if unanswered).
    pub wait_days: Option<i64>,
    pub source_url: String,
    pub addressed_minister_name: Option<String>,
    pub addressed_minister_slug: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MentionedAgencyRef {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub department_slug: Option<String>,
    pub department_name: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MinisterDetailOutput {
    pub person: Person,
    pub current_tenure: Option<TenureHistoryItem>,
    pub tenure_history: Vec<TenureHistoryItem>,
    pub department: Option<Department>,
    pub department_ministers: Vec<MinisterBadge>,
    pub political_staff: Vec<PoliticalStaffMember>,
    pub agency_count: i64,
    pub department_kpis: DepartmentKpiBundle,
    pub personal_answer_sla: AnswerSlaMetrics,
    pub active_chains: Vec<PipelineChainItem>,
    pub changelog: Vec<ChangelogEntry>,
    pub questions: Vec<ParliamentQuestionItem>,
}

// --- Department Detail (/departement/[slug]) ---

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentDetailInput {
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentDetailOutput {
    pub department: Department,
    pub ministers: Vec<MinisterBadge>,
    pub political_staff: Vec<PoliticalStaffMember>,
    pub agencies: Vec<OrgAgencyItem>,
    pub kpis: DepartmentKpiBundle,
    pub active_chains: Vec<PipelineChainItem>,
    pub recent_questions: Vec<ParliamentQuestionItem>,
    pub changelog: Vec<ChangelogEntry>,
}

// --- Case Detail (/arende/[slug]) ---

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CaseDetailInput {
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CaseTimelineDocument {
    pub document_id: Uuid,
    pub external_id: String,
    pub doc_type: DocumentDocType,
    pub stage: ChainDocumentStage,
    pub link_source: ChainDocumentLinkSource,
    pub matched_citation: Option<String>,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub committee_code: Option<String>,
    pub status_text: Option<String>,
    pub outcome: Option<FrictionLevel>,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
    pub summary_excerpt: Option<String>,
    pub enrichment: Option<EnrichmentSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartyVoteRow {
    pub party: String,
    pub yes: i64,
    pub no: i64,
    pub abstain: i64,
    pub absent: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VotePoint {
    pub point: String,
    pub title: String,
    pub decision_type: String,
    pub caption: Option<String>,
    pub parties: Vec<PartyVoteRow>,
    pub total_yes: i64,
    pub total_no: i64,
    pub total_abstain: i64,
    pub total_absent: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpMotion {
    pub dok_id: String,
    pub code: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub party: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CaseDetailOutput {
    pub id: Uuid,
    pub slug: String,
    pub chain_key: String,
    pub title: String,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub cycle_time_days: Option<i64>,
    pub friction_rating: Option<FrictionLevel>,
    pub department: Option<Department>,
    pub department_ministers: Vec<MinisterBadge>,
    pub lead_enrichment: Option<EnrichmentSummary>,
    pub timeline: Vec<CaseTimelineDocument>,
    pub topic: Option<DocumentEnrichmentTopic>,
    pub in_force_date: Option<NaiveDate>,
    pub budget_impact_sek: Option<i64>,
    pub budget_impact_summary: Option<String>,
    pub affected_groups: Vec<AffectedGroup>,
    pub review_remarks: Vec<ReviewRemarkItem>,
    pub committee_code: Option<String>,
    pub mentioned_agencies: Vec<MentionedAgencyRef>,
    pub related_questions: Vec<ParliamentQuestionItem>,
    pub related_cases: Vec<FeaturedCaseItem>,
    pub votes: Vec<VotePoint>,
    pub motions: Vec<FollowUpMotion>,
}

// --- Status Page (/status) ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceCard {
    pub id: String,
    pub tier: String,
    pub name: String,
    pub url: String,
    pub status: String,
    pub description: String,
    pub record_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SystemCounts {
    pub departments: i64,
    pub active_ministers: i64,
    pub active_state_secretaries: i64,
    pub agencies: i64,
    pub documents: i64,
    pub chains: i64,
    pub enrichments: i64,
    pub enrichable_documents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MethodologyNote {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StatusOutput {
    pub latest_run: Option<SyncRun>,
    pub recent_runs: Vec<SyncRun>,
    pub ai_batches: Vec<AiBatch>,
    pub ai_mode: String,
    pub counts: SystemCounts,
    pub data_sources: Vec<DataSourceCard>,
    pub opper_configured: bool,
    pub prompt_version: String,
    pub cron_schedule: String,
    pub methodology: Vec<MethodologyNote>,
}
