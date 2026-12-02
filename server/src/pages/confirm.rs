//! "Is it you?": the password asked again before a high-impact Apply or
//! approval (UI-26), read by GET after the POST that needed it (UI-38),
//! saying why this change is high impact in its own words (A199). Part of
//! the pages (`pages.rs`), whose `act` sends the owner here.

use super::*;

/// This file, for the lifecycle's list of places (`places.rs`).
pub const SOURCE: &str = file!();

/// Why a plan is high impact, as the password page says it (A199): each high
/// step's own reason ("it seals every secret ..."), else the general one.
fn why_high(reasons: &[&str]) -> String {
    if reasons.is_empty() {
        return "it could cut someone off or open the router up".to_string();
    }
    reasons.iter().map(|does| format!("it {does}")).collect::<Vec<_>>().join("; ")
}

/// Post, redirect, get (UI-38): the password asked again is a page read by
/// GET (`/plans/<plan>/confirm`), so a reload never sends the form again;
/// what went wrong rides in fixed words (`said`), never the typed text.
pub(super) fn to_confirm(step: &Step, said: &str) -> HttpResponse {
    let (plan, act) = match step {
        Step::Approve(plan) => (plan.as_str(), "approve"),
        Step::Apply(plan) | Step::Decline(plan) => (plan.as_str(), "apply"),
        Step::Keep | Step::Undo => ("", "apply"),
    };
    let to = format!("/plans/{}/confirm?as={act}{said}", html::query_value(plan));
    HttpResponse::SeeOther().insert_header((header::LOCATION, to)).finish()
}

/// `GET /plans/<plan>/confirm`: "Is it you?" for Apply (`as=apply`) or the
/// owner's approval (`as=approve`), with what went wrong on the last try.
pub(super) async fn confirm(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>) -> HttpResponse {
    let plan = plan.into_inner();
    let step = if asked(&req, "as").as_deref() == Some("approve") { Step::Approve(plan) } else { Step::Apply(plan) };
    let problem = match asked(&req, "said").as_deref() {
        Some("wrong") => Some("That password is not right.".to_string()),
        Some("paused") => {
            let seconds = asked(&req, "seconds").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            Some(format!("Too many wrong passwords. Try again in {seconds} s."))
        }
        _ => None,
    };
    confirm_page(&wick, &req, &step, problem.as_deref()).await
}

/// "Is it you?": the password again before a high-impact change runs. It
/// names the change it confirms (the job, in the title too, and what
/// changes), so a person with two tabs knows which one, and leads back to
/// the plan (UI-26).
async fn confirm_page(wick: &web::Data<Wick>, req: &HttpRequest, step: &Step, problem: Option<&str>) -> HttpResponse {
    let (on_submit, plan) = match step {
        Step::Apply(plan) => (Action::Apply { plan: plan.clone() }, plan.clone()),
        Step::Approve(plan) => (Action::Approve { plan: plan.clone() }, plan.clone()),
        _ => (Action::open(""), String::new()),
    };
    let (shared, asked) = (wick.clone(), plan.clone());
    let (job, changes, reasons) = blocking(move || {
        let life = shared.life();
        let planned = life.plan(&asked);
        let job = planned.map(|p| p.job.clone()).unwrap_or_default();
        // A199: each high step's own reason, once each, in step order.
        let mut reasons: Vec<&'static str> = Vec::new();
        for reason in planned.iter().flat_map(|p| p.proposal.plan().steps.iter().filter_map(wick_core::Step::reason)) {
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        (job, life.setting_changes(&asked), reasons)
    })
    .await
    .unwrap_or_default();
    let title = wick.about(&job).map_or_else(|| "the plan".to_string(), |a| a.title.to_string());
    let field = Field::new(
        "password",
        "Your password",
        "re-authentication: the password again before a high-impact change, once the login is older than the reauth_window_minutes parameter",
        "This change is high impact and your login is not fresh, so the password is asked again.",
        FieldKind::Secret { max_len: 256 },
        "",
    )
    .current_password()
    .without_guide()
    .autofocus();
    let mut field = field;
    field.problem = problem.map(|p| format!("Not applied: {p}"));
    let card = vec![
        Node::heading("Is it you?"),
        Node::body(format!("The change to {title} is high impact: {}. Type your password to apply it.", why_high(&reasons))),
        Node::Form { on_submit, fields: vec![field], submit: "Confirm and apply".into() },
        Node::link("Back to the plan", Action::OpenPlan { plan }),
    ];
    let screen = vec![Node::title(format!("Confirm the change to {title}")), changes_card(&changes, &[]), Node::card(card)];
    show(wick, req, &format!("Confirm: {title}"), None, Node::column(screen)).await
}
