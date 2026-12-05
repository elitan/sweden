//! Government KPI, constitutional org chart, minister scorecards, legislative cases, and status.

mod db;
mod jobs;
pub mod kpi;
mod procedures;
pub mod types;

use crate::AppState;
use northstack::{Cron, Jobs, Rpc};

pub fn rpc() -> Rpc<AppState> {
    Rpc::new()
        .query("gov.overview", procedures::overview)
        .query("gov.orgChart", procedures::org_chart)
        .query("gov.ministerDetail", procedures::minister_detail)
        .query("gov.caseDetail", procedures::case_detail)
        .query("gov.status", procedures::status)
}

pub fn jobs() -> Jobs<AppState> {
    Jobs::new()
}

pub fn cron() -> Cron {
    Cron::new()
}
