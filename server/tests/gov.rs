//! Integration tests for all `gov.*` RPC endpoints through the real HTTP router,
//! including cabinet reshuffle continuity (Invariant 2) and 404 error handling.

use std::time::Duration;

use chrono::NaiveDate;
use northstack::ErrorCode;
use northstack::testing::{Client, TestDb};
use serde_json::json;
use server::db::{
    ChainDocumentLinkSource, ChainDocumentStage, DocumentDocType, DocumentEnrichmentFrictionRating,
    DocumentEnrichmentTopic, DocumentOutcome, DocumentSourceSystem, LegislativeChainCurrentStage,
    LegislativeChainFrictionRating, TenureRoleKind,
};
use server::features::gov::types::{
    AffectedGroup, CaseDetailOutput, CasesOutput, FrictionLevel, MinisterDetailOutput,
    OrgChartOutput, OverviewOutput, StatusOutput,
};
use server::features::sync::db::{self as sync_db, UpsertDocumentParams};
use server::features::sync::enrichment::CURRENT_PROMPT_VERSION;
use server::{AppState, MIGRATOR};

async fn setup() -> (TestDb, Client) {
    let db = northstack::testing::db(&MIGRATOR).await;
    let router =
        server::build().router(AppState::new(db.pool()), db.pool(), Duration::from_secs(30));
    (db, Client::new(router))
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[tokio::test]
async fn gov_views_serve_real_data_and_preserve_history_across_minister_reshuffle() {
    let (db, client) = setup().await;
    let pool = db.pool();

    let mut tx = northstack::db::begin(&pool).await.unwrap();
    let sb_id = sync_db::upsert_department(
        &mut *tx,
        "SB",
        "statsradsberedningen",
        "Statsrådsberedningen",
        true,
        true,
        Some("https://www.regeringen.se/sveriges-regering/statsradsberedningen/"),
    )
    .await
    .unwrap();
    let ju_id = sync_db::upsert_department(
        &mut *tx,
        "Ju",
        "justitiedepartementet",
        "Justitiedepartementet",
        false,
        true,
        Some("https://www.regeringen.se/sveriges-regering/justitiedepartementet/"),
    )
    .await
    .unwrap();

    // Prime Minister
    let pm_id = sync_db::upsert_person(
        &mut *tx,
        "pm-1",
        Some("0222691314314"),
        "ulf-kristersson",
        "Ulf Kristersson",
        "Ulf",
        "Kristersson",
        Some("M"),
        None,
        None,
    )
    .await
    .unwrap();
    sync_db::upsert_tenure(
        &mut *tx,
        pm_id,
        sb_id,
        None,
        "Statsminister",
        TenureRoleKind::PrimeMinister,
        d(2026, 12, 4),
        None,
        true,
        "riksdagen",
        None,
    )
    .await
    .unwrap();

    // Historical minister who served before reshuffle + current minister after reshuffle (Invariant 2)
    let old_min_id = sync_db::upsert_person(
        &mut *tx,
        "min-old",
        Some("1111111"),
        "tidigare-minister",
        "Tidigare Minister",
        "Tidigare",
        "Minister",
        Some("M"),
        None,
        None,
    )
    .await
    .unwrap();
    sync_db::upsert_tenure(
        &mut *tx,
        old_min_id,
        ju_id,
        None,
        "Justitieminister",
        TenureRoleKind::Minister,
        d(2022, 10, 18),
        Some(d(2026, 12, 3)),
        false,
        "riksdagen",
        None,
    )
    .await
    .unwrap();

    let cur_min_id = sync_db::upsert_person(
        &mut *tx,
        "min-new",
        Some("2222222"),
        "gunnar-strommer",
        "Gunnar Strömmer",
        "Gunnar",
        "Strömmer",
        Some("M"),
        None,
        None,
    )
    .await
    .unwrap();
    sync_db::upsert_tenure(
        &mut *tx,
        cur_min_id,
        ju_id,
        None,
        "Justitieminister",
        TenureRoleKind::Minister,
        d(2026, 12, 4),
        None,
        true,
        "riksdagen",
        None,
    )
    .await
    .unwrap();

    // State secretary reporting to current minister
    let ss_id = sync_db::upsert_person(
        &mut *tx,
        "ss:karin-svanborg-sjovall",
        None,
        "karin-svanborg-sjovall",
        "Karin Svanborg-Sjövall",
        "Karin",
        "Svanborg-Sjövall",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    sync_db::upsert_tenure(
        &mut *tx,
        ss_id,
        ju_id,
        Some(cur_min_id),
        "Statssekreterare",
        TenureRoleKind::StateSecretary,
        d(2026, 12, 4),
        None,
        true,
        "regeringen",
        None,
    )
    .await
    .unwrap();

    // Independent agency under Ju
    sync_db::upsert_agency(
        &mut *tx,
        ju_id,
        "polismyndigheten",
        "Polismyndigheten",
        Some("Polisen"),
        Some("202100-0076"),
        "Statlig förvaltningsmyndighet",
        "SCB",
        "https://www.regeringen.se/myndigheter-med-flera/",
    )
    .await
    .unwrap();

    // Two completed legislative chains spanning pre-reshuffle & post-reshuffle (bound to department!)
    let prop1 = sync_db::upsert_document(
        &mut *tx,
        UpsertDocumentParams {
            external_id: "HD03313",
            doc_type: DocumentDocType::Prop,
            canonical_code: Some("Prop. 2025/26:313"),
            parliament_session: Some("2025/26"),
            designation: Some("313"),
            title: "Ett nytt brott mot människohandel",
            department_id: Some(ju_id),
            addressed_person_id: Some(old_min_id),
            committee_code: None,
            published_date: d(2026, 9, 24),
            submitted_date: Some(d(2026, 9, 24)),
            answered_date: None,
            decided_date: None,
            status_text: Some("Klar"),
            outcome: None,
            source_system: DocumentSourceSystem::Riksdagen,
            source_url: "https://data.riksdagen.se/dokument/HD03313",
            summary_excerpt: None,
            party_votes_json: None,
            motions_json: None,
        },
    )
    .await
    .unwrap();
    let bet1 = sync_db::upsert_document(
        &mut *tx,
        UpsertDocumentParams {
            external_id: "HE01JuU9",
            doc_type: DocumentDocType::Bet,
            canonical_code: Some("Bet. 2026/27:JuU9"),
            parliament_session: Some("2026/27"),
            designation: Some("JuU9"),
            title: "Ett nytt brott mot människohandel",
            department_id: Some(ju_id),
            addressed_person_id: None,
            committee_code: Some("JuU"),
            published_date: d(2026, 11, 20),
            submitted_date: Some(d(2026, 11, 20)),
            answered_date: None,
            decided_date: Some(d(2026, 11, 24)), // 61 days
            status_text: Some("Beslutat"),
            outcome: Some(DocumentOutcome::Approved),
            source_system: DocumentSourceSystem::Riksdagen,
            source_url: "https://data.riksdagen.se/dokument/HE01JuU9",
            summary_excerpt: None,
            party_votes_json: None,
            motions_json: None,
        },
    )
    .await
    .unwrap();

    sync_db::upsert_document_enrichment(
        &mut *tx,
        prop1,
        CURRENT_PROMPT_VERSION,
        "mock/opper",
        "Skärpt straffansvar för människohandel",
        "Propositionen inför en ny brottsrubricering. Polis, åklagare och domstolar får nya verktyg.",
        &json!(["Ny straffskala", "Utökade utredningsbefogenheter"]),
        Some(DocumentEnrichmentFrictionRating::Approved),
        Some("Justitieutskottet tillstyrkte lagförslaget."),
        Some(&json!({
            "problem": "Enligt regeringen är straffen för människohandel för låga.",
            "proposal": "Ett nytt brott införs.",
            "expected_effect": "Fler ska kunna dömas.",
            "example": "Den som utnyttjar någon i tvångsarbete kan dömas till fängelse.",
            "affected": "Brottsoffer, polis, domstolar"
        })),
        Some(DocumentEnrichmentTopic::Brott),
        Some(d(2099, 7, 1)),
        Some(-120_000_000),
        Some("Beräknas kosta rättsväsendet 120 miljoner kronor per år."),
        Some(&json!(["medborgare", "myndigheter"])),
        Some(&json!([
            {
                "body": "Lagrådet",
                "stance": "remarks",
                "summary": "Lagrådet efterfrågade en tydligare avgränsning av straffansvaret."
            },
            {
                "body": "Polismyndigheten",
                "stance": "approved",
                "summary": "Polismyndigheten tillstyrkte skärpningen."
            }
        ])),
    )
    .await
    .unwrap();

    let chain1 = sync_db::upsert_legislative_chain(
        &mut *tx,
        "code:prop-2025-26-313",
        "prop-2025-26-313-ett-nytt-brott-mot-manniskohandel",
        "Ett nytt brott mot människohandel",
        Some(ju_id),
        LegislativeChainCurrentStage::Bet,
        d(2026, 9, 24),
        d(2026, 11, 24),
        Some(d(2026, 11, 24)),
        Some(LegislativeChainFrictionRating::Approved),
    )
    .await
    .unwrap();
    sync_db::upsert_chain_document(
        &mut *tx,
        chain1,
        prop1,
        ChainDocumentStage::Prop,
        ChainDocumentLinkSource::Anchor,
        Some("Prop. 2025/26:313"),
    )
    .await
    .unwrap();
    sync_db::upsert_chain_document(
        &mut *tx,
        chain1,
        bet1,
        ChainDocumentStage::Bet,
        ChainDocumentLinkSource::RiksdagenRef,
        Some("Prop. 2025/26:313"),
    )
    .await
    .unwrap();

    // Second completed chain (41 days) so median cycle time = (41 + 61)/2 = 51.0
    sync_db::upsert_legislative_chain(
        &mut *tx,
        "code:prop-2025-26-297",
        "prop-2025-26-297-pafoljdssystem",
        "Ett nytt straffrättsligt påföljdssystem",
        Some(ju_id),
        LegislativeChainCurrentStage::Bet,
        d(2026, 7, 3),
        d(2026, 8, 13),
        Some(d(2026, 8, 13)),
        Some(LegislativeChainFrictionRating::Remarks),
    )
    .await
    .unwrap();

    // Answered parliamentary question addressed to old minister (department keeps SLA continuity!)
    sync_db::upsert_document(
        &mut *tx,
        UpsertDocumentParams {
            external_id: "HD11100",
            doc_type: DocumentDocType::Fr,
            canonical_code: Some("Fr 2025/26:100"),
            parliament_session: Some("2025/26"),
            designation: Some("100"),
            title: "Polisens resurser",
            department_id: Some(ju_id),
            addressed_person_id: Some(old_min_id),
            committee_code: None,
            published_date: d(2026, 10, 1),
            submitted_date: Some(d(2026, 10, 1)),
            answered_date: Some(d(2026, 10, 10)), // 9 days
            decided_date: None,
            status_text: Some("Besvarad"),
            outcome: None,
            source_system: DocumentSourceSystem::Riksdagen,
            source_url: "https://data.riksdagen.se/dokument/HD11100",
            summary_excerpt: None,
            party_votes_json: None,
            motions_json: None,
        },
    )
    .await
    .unwrap();

    tx.commit().await.unwrap();

    // 1. Overview
    let ov: OverviewOutput = client.call("gov.overview", &()).await.unwrap();
    assert_eq!(ov.summary.active_departments, 2);
    assert_eq!(ov.summary.active_ministers, 2);
    assert_eq!(ov.summary.active_state_secretaries, 1);
    assert_eq!(ov.summary.total_agencies, 1);
    let ju = ov.departments.iter().find(|r| r.code == "Ju").unwrap();
    assert_eq!(ju.kpis.cycle_time.median_days, Some(51.0));
    assert_eq!(ju.kpis.answer_sla.avg_response_days, Some(9.0));
    assert_eq!(ju.kpis.answer_sla.within_14_days_pct, Some(100.0));
    // News feed: legislative documents only (no questions), each with the department's face.
    assert!(!ov.latest_events.is_empty());
    assert!(
        ov.latest_events
            .iter()
            .all(|e| !matches!(e.doc_type, DocumentDocType::Fr | DocumentDocType::Ip))
    );
    let ju_event = ov
        .latest_events
        .iter()
        .find(|e| e.department_code.as_deref() == Some("Ju"))
        .unwrap();
    assert_eq!(
        ju_event.lead_minister.as_ref().map(|m| m.slug.as_str()),
        Some("gunnar-strommer")
    );

    // Topics: the summarized chain says "brott"; the other Ju chain falls back to the department.
    let brott = ov
        .topics
        .iter()
        .find(|t| t.topic == DocumentEnrichmentTopic::Brott)
        .unwrap();
    assert_eq!(brott.total, 2);
    // "Snart börjar det gälla": the chain whose summary states a future in-force date.
    assert_eq!(ov.upcoming.len(), 1);
    assert_eq!(ov.upcoming[0].in_force_date, Some(d(2099, 7, 1)));
    assert_eq!(
        ov.week.in_force_soon, 0,
        "2099 is beyond the 90-day horizon"
    );
    assert!(ov.week.days == 7 || ov.week.days == 30);

    // Lagförslag list: every chain, with the responsible department's lead minister.
    let cases: CasesOutput = client.call("gov.cases", &()).await.unwrap();
    assert_eq!(cases.cases.len(), 2);
    assert_eq!(cases.departments.len(), 2);
    assert!(
        cases.cases.iter().all(|c| {
            c.lead_minister.as_ref().map(|m| m.slug.as_str()) == Some("gunnar-strommer")
        })
    );

    // 2. Org Chart
    let org: OrgChartOutput = client.call("gov.orgChart", &()).await.unwrap();
    assert_eq!(
        org.prime_minister.as_ref().map(|m| m.slug.as_str()),
        Some("ulf-kristersson")
    );
    assert_eq!(org.departments.len(), 1);
    assert_eq!(org.departments[0].political_staff.len(), 1);
    assert_eq!(org.departments[0].agencies.len(), 1);
    assert!(org.constitutional_notice.contains("ministerstyre"));

    // 3. Minister Detail (new minister inherits full department KPI history!)
    let min: MinisterDetailOutput = client
        .call("gov.ministerDetail", &json!({ "slug": "gunnar-strommer" }))
        .await
        .unwrap();
    assert_eq!(min.person.full_name, "Gunnar Strömmer");
    assert_eq!(min.department_kpis.cycle_time.median_days, Some(51.0));
    assert_eq!(min.active_chains.len(), 2);
    assert_eq!(min.changelog.len(), 3);
    assert!(min.changelog.iter().any(|c| c.enrichment.is_some()));

    // 4. Case Detail
    let case_out: CaseDetailOutput = client
        .call(
            "gov.caseDetail",
            &json!({ "slug": "prop-2025-26-313-ett-nytt-brott-mot-manniskohandel" }),
        )
        .await
        .unwrap();
    assert_eq!(case_out.timeline.len(), 2);
    assert_eq!(case_out.cycle_time_days, Some(61));
    assert_eq!(case_out.friction_rating, Some(FrictionLevel::Approved));
    assert!(case_out.lead_enrichment.is_some());
    assert_eq!(case_out.topic, Some(DocumentEnrichmentTopic::Brott));
    assert_eq!(case_out.in_force_date, Some(d(2099, 7, 1)));
    assert_eq!(case_out.budget_impact_sek, Some(-120_000_000));
    assert!(
        case_out
            .budget_impact_summary
            .as_deref()
            .is_some_and(|s| s.contains("120 miljoner"))
    );
    assert_eq!(
        case_out.affected_groups,
        vec![AffectedGroup::Medborgare, AffectedGroup::Myndigheter]
    );
    assert_eq!(case_out.review_remarks.len(), 2);
    assert_eq!(case_out.review_remarks[0].body, "Lagrådet");
    assert_eq!(case_out.review_remarks[0].stance, FrictionLevel::Remarks);

    // 5. Status
    let st: StatusOutput = client.call("gov.status", &()).await.unwrap();
    assert_eq!(st.counts.departments, 2);
    assert_eq!(st.counts.enrichments, 1);
    assert_eq!(st.data_sources.len(), 4);

    // 6. Unknown slugs return NOT_FOUND
    let err = client
        .call::<_, MinisterDetailOutput>("gov.ministerDetail", &json!({ "slug": "finns-inte" }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);

    let err2 = client
        .call::<_, CaseDetailOutput>("gov.caseDetail", &json!({ "slug": "finns-inte" }))
        .await
        .unwrap_err();
    assert_eq!(err2.code, ErrorCode::NotFound);
}
