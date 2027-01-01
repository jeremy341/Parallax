//! Token counts and what they would cost at API list prices, over a range of the person's local days, with the counted
//! time of the same days. Only the owner reads it. Costs are estimates; a model with no known price has none (never 0).

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::aliases;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::prices::Counts;
use crate::tokens::{self, DayRow, Priced};
use crate::totals;
use crate::util::{err, now, Res};
use crate::web::pages::tool_name;
use crate::St;

const ESTIMATE: &str = "Costs are estimates at public API list prices, not what you paid.";
/// $100,000 a month: far past any plan, and inside the column.
const MAX_PLAN_CENTS: i64 = 10_000_000;

#[derive(Serialize, Default, Clone, Copy)]
struct Tokens {
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
    total: i64,
}

/// A group of rows: its tokens, the cost of those with a price, and how many have none.
#[derive(Default, Clone, Copy)]
struct Group {
    n: Counts,
    cost: f64,
    unpriced: i64,
    self_reported: bool,
}

impl Group {
    fn add(&mut self, r: &DayRow, priced: &Priced) {
        self.n.add(&r.n);
        match priced.cost(&r.model, &r.n) {
            Some(cost) => self.cost += cost,
            None => self.unpriced += r.n.total(),
        }
        self.self_reported |= r.self_reported && r.n.total() > 0;
    }

    fn figures(&self) -> Figures {
        let n = self.n;
        Figures {
            tokens: Tokens { input: n.input, output: n.output, cache_read: n.cache_read, cache_write: n.cache_write, total: n.total() },
            // Nothing priced among tokens that are there: unknown, not free.
            cost_usd: (self.unpriced == 0 || self.unpriced < n.total()).then_some(self.cost),
            unpriced_tokens: self.unpriced,
            self_reported: self.self_reported,
        }
    }
}

#[derive(Serialize)]
struct Figures {
    tokens: Tokens,
    cost_usd: Option<f64>,
    unpriced_tokens: i64,
    self_reported: bool,
}

#[derive(Serialize)]
struct Timed {
    #[serde(flatten)]
    figures: Figures,
    counted_s: f64,
    cost_per_counted_hour_usd: Option<f64>,
}

fn timed(group: &Group, counted_s: f64) -> Timed {
    let figures = group.figures();
    let per_hour = figures.cost_usd.filter(|_| counted_s >= 60.0 && group.n.total() > 0).map(|c| c / (counted_s / 3600.0));
    Timed { figures, counted_s, cost_per_counted_hour_usd: per_hour }
}

#[derive(Deserialize)]
pub struct UsageQ {
    from: Option<String>,
    to: Option<String>,
}

async fn body(st: &St, s: Option<Session>, q: UsageQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let at = now();
    let today = local_day(tz, at);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    if from < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch") || from > today {
        return Err(err(StatusCode::BAD_REQUEST, "Choose days from 1970 through today."));
    }
    let to = to.min(today);

    let days = totals::days_by(st, u.id, tz, from, to, at).await?;
    let c = st.pool.get().await?;
    let rows = tokens::load(&c, u.id, tz, from, to, None).await?;
    let priced = Priced::of(&c, &rows).await?;
    let map = aliases::map(&c, u.id).await?;
    let collecting = tokens::settings(&c, u.id).await?.on;
    let has_data = tokens::any(&c, u.id, None).await?;
    let plan: Option<i32> = c.query_one("SELECT ai_plan_month_cents FROM users WHERE id = $1", &[&u.id]).await?.get(0);
    drop(c);

    let mut total = Group::default();
    let mut by_day: BTreeMap<NaiveDate, Group> = BTreeMap::new();
    let mut by_model: BTreeMap<&str, Group> = BTreeMap::new();
    let mut by_tool: BTreeMap<&str, Group> = BTreeMap::new();
    let mut by_project: BTreeMap<&str, Group> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.n.total() > 0) {
        total.add(r, &priced);
        by_day.entry(r.day).or_default().add(r, &priced);
        by_model.entry(&r.model).or_default().add(r, &priced);
        by_tool.entry(&r.harness).or_default().add(r, &priced);
        by_project.entry(aliases::canonical(&map, &r.project)).or_default().add(r, &priced);
    }

    let mut counted_by_project: BTreeMap<&str, f64> = BTreeMap::new();
    for by in days.values() {
        for ((project, _), secs) in by {
            *counted_by_project.entry(project).or_default() += secs;
        }
    }
    let counted_of = |date: &NaiveDate| days.get(date).map_or(0.0, |by| by.values().sum::<f64>());

    let per_day: Vec<Value> = (0..=(to - from).num_days())
        .filter_map(|i| from.checked_add_days(Days::new(i as u64)))
        .map(|date| {
            let mut row = json!(timed(by_day.get(&date).unwrap_or(&Group::default()), counted_of(&date)));
            row["date"] = json!(date.to_string());
            row
        })
        .collect();

    // Dearest first, then the most tokens, then by name.
    let sorted = |groups: BTreeMap<&str, Group>| {
        let mut list: Vec<(String, Group)> = groups.into_iter().map(|(k, g)| (k.to_string(), g)).collect();
        list.sort_by(|a, b| b.1.cost.total_cmp(&a.1.cost).then(b.1.n.total().cmp(&a.1.n.total())).then(a.0.cmp(&b.0)));
        list
    };
    let named = |key: &str, name: &str, figures: Value| {
        let mut row = figures;
        row[key] = json!(name);
        row
    };
    let models: Vec<Value> = sorted(by_model).iter().map(|(m, g)| named("model", m, json!(g.figures()))).collect();
    let tools: Vec<Value> = sorted(by_tool)
        .iter()
        .map(|(id, g)| {
            let mut row = named("id", id, json!(g.figures()));
            row["name"] = json!(tool_name(id));
            row
        })
        .collect();
    let projects: Vec<Value> = sorted(by_project)
        .iter()
        .map(|(p, g)| named("project", p, json!(timed(g, counted_by_project.get(p.as_str()).copied().unwrap_or(0.0)))))
        .collect();
    let counted_s: f64 = counted_by_project.values().sum();

    Ok(json!({
        "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "collecting": collecting, "has_data": has_data, "estimate": ESTIMATE, "plan_month_cents": plan,
        "totals": timed(&total, counted_s),
        "days": per_day, "models": models, "tools": tools, "projects": projects,
    }))
}

/// `GET /api/app/ai-usage`.
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<UsageQ>) -> Response {
    reply(body(&st, s, q).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRequest {
    /// Null or absent forgets it.
    #[serde(default)]
    month_cents: Option<i64>,
    csrf: String,
}

async fn plan_body(st: &St, s: Option<Session>, req: PlanRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    if req.month_cents.is_some_and(|c| !(0..=MAX_PLAN_CENTS).contains(&c)) {
        return Err(err(StatusCode::BAD_REQUEST, "Enter a monthly amount from $0 to $100,000."));
    }
    let cents = req.month_cents.map(|c| c as i32);
    st.pool.get().await?.execute("UPDATE users SET ai_plan_month_cents = $2 WHERE id = $1", &[&s.user.id, &cents]).await?;
    Ok(json!({ "ok": true, "plan_month_cents": cents }))
}

/// `POST /api/app/ai-usage/plan`.
pub async fn plan(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<PlanRequest>) -> Response {
    reply(plan_body(&st, s, req).await)
}
