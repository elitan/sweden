//! Government KPI, constitutional org chart, minister scorecards, legislative cases, and status.

mod db;
pub mod kpi;
mod procedures;
pub mod types;

use crate::AppState;
use northstack::Rpc;

pub fn rpc() -> Rpc<AppState> {
    Rpc::new()
        .query("gov.overview", procedures::overview)
        .query("gov.orgChart", procedures::org_chart)
        .query("gov.ministerDetail", procedures::minister_detail)
        .query("gov.departmentDetail", procedures::department_detail)
        .query("gov.caseDetail", procedures::case_detail)
        .query("gov.cases", procedures::cases)
        .query("gov.status", procedures::status)
}
