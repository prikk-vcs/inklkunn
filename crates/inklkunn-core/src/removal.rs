//! **Permanent removal** (RFC 013; handoff 013 RM-T3, RM-T4): the hide acts an operator may remove for good, the plan that
//! says what a removal would do and would not reach, and the rebuild that does it.
//!
//! Everything here is the operator's. Nothing runs from the web, and **no plan, outcome or log says a content, a path or a
//! name**: ids, counts, categories, dates and line numbers only.

pub mod acts;
pub mod build;
pub mod history;
pub mod measure;
pub mod plan;
pub mod rebuilt;
pub mod redact;
pub mod report;
pub mod selection;
pub mod swap;
pub mod types;

#[doc(hidden)]
pub use acts::hide_acts as hide_acts_for_tests;
pub use acts::{ActRow, AppealStanding, HideAct, appeal_standing, hide_acts, list_acts};
pub use plan::{MAX_FILE, PlanError, PlanInputs, plan, plan_selection, sealed_blocks};
pub use report::{NOT_REACHED, digest, digest_of_facts, report};
pub use selection::{SecretName, Selection, report_lists, scrub_report};
pub use types::{AuthorLink, PeoplePlan, Plan, Refusal};
