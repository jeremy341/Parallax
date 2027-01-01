use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::{Redirect, Response};
use chrono::{Days, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::api::app::{reply, signed};
use crate::auth::MaybeSignedIn;
use crate::credit::local_day;
use crate::leaderboard::{self, Entry, Figures, Period};
use crate::streak::{self, DAY_SECONDS, MAX_DAYS};
use crate::util::Res;
use crate::St;

const TTL: Duration = Duration::from_secs(60);
const LIMIT: i64 = 100;

#[derive(Clone, Serialize)]
pub struct Line {
    pub rank: u32,
    pub username: String,
    pub name: String,
    pub counted_s: f64,
    pub streak_days: u32,
}

pub struct Boards {
    today: Vec<Line>,
    week: Vec<Line>,
}

impl Boards {
    pub fn pick(&self, week: bool) -> &[Line] {
        if week {
            &self.week
        } else {
            &self.today
        }
    }
}

/// A member's line on a friend board.
#[derive(Clone, Copy, Default)]
pub struct Standing {
    pub figures: Figures,
    pub streak_days: u32,
}

type Standings = Arc<HashMap<i64, Standing>>;

/// Kept for a minute so a crowd refreshing costs one set of queries.
#[derive(Default)]
pub struct Cache {
    global: Mutex<Option<(Instant, Arc<Boards>)>>,
    /// By friend board.
    friends: Mutex<HashMap<i64, (Instant, Standings)>>,
}

impl Cache {
    pub async fn invalidate(&self) {
        *self.global.lock().await = None;
        self.friends.lock().await.clear();
    }

    /// Everyone in `ids` has a standing. Worked out again after a minute, or when someone has joined since.
    pub async fn standings(&self, st: &St, board: i64, ids: &[i64]) -> Res<Standings> {
        if let Some((at, known)) = self.friends.lock().await.get(&board) {
            if at.elapsed() < TTL && ids.iter().all(|id| known.contains_key(id)) {
                return Ok(known.clone());
            }
        }
        let c = st.pool.get().await?;
        let figures = leaderboard::figures(&c, ids).await?;
        let streaks = streaks(&c, ids).await?;
        let fresh: Standings = Arc::new(
            ids.iter()
                .map(|id| {
                    let standing = Standing { figures: figures.get(id).copied().unwrap_or_default(), streak_days: streaks.get(id).copied().unwrap_or(0) };
                    (*id, standing)
                })
                .collect(),
        );
        let mut all = self.friends.lock().await;
        all.retain(|_, (at, _)| at.elapsed() < TTL);
        all.insert(board, (Instant::now(), fresh.clone()));
        Ok(fresh)
    }

    pub async fn get(&self, st: &St) -> Res<Arc<Boards>> {
        let mut slot = self.global.lock().await;
        if let Some((at, boards)) = &*slot {
            if at.elapsed() < TTL {
                return Ok(boards.clone());
            }
        }
        let boards = Arc::new(compute(st).await?);
        *slot = Some((Instant::now(), boards.clone()));
        Ok(boards)
    }
}

async fn compute(st: &St) -> Res<Boards> {
    let c = st.pool.get().await?;
    let today = leaderboard::top(&c, Period::Today, LIMIT).await?;
    let week = leaderboard::top(&c, Period::Week, LIMIT).await?;
    let ids: Vec<i64> = today.iter().chain(&week).map(|e| e.user_id).collect::<HashSet<_>>().into_iter().collect();
    let streaks = streaks(&c, &ids).await?;

    let lines = |list: Vec<Entry>| {
        list.into_iter()
            .map(|e| Line {
                rank: e.rank,
                name: e.display_name.clone().unwrap_or_else(|| e.username.clone()),
                counted_s: e.seconds,
                streak_days: streaks.get(&e.user_id).copied().unwrap_or(0),
                username: e.username,
            })
            .collect()
    };
    Ok(Boards { today: lines(today), week: lines(week) })
}

/// Each person's streak as of now, in their own timezone.
async fn streaks(c: &deadpool_postgres::Client, ids: &[i64]) -> Res<HashMap<i64, u32>> {
    let zones: HashMap<i64, chrono_tz::Tz> = c
        .query("SELECT id, timezone FROM users WHERE id = ANY($1)", &[&ids])
        .await?
        .iter()
        .map(|r| (r.get(0), r.get::<_, String>(1).parse().unwrap_or(chrono_tz::UTC)))
        .collect();
    // Two days of slack cover every timezone.
    let from = Utc::now().date_naive().checked_sub_days(Days::new(MAX_DAYS + 2)).unwrap_or(chrono::NaiveDate::MIN);
    let mut qualifying: HashMap<i64, HashSet<chrono::NaiveDate>> = HashMap::new();
    for r in c
        .query(
            "SELECT user_id, day FROM user_days WHERE user_id = ANY($1) AND day >= $2 AND class <> 'agent'
             GROUP BY user_id, day HAVING sum(seconds) >= $3",
            &[&ids, &from, &DAY_SECONDS],
        )
        .await?
    {
        qualifying.entry(r.get(0)).or_default().insert(r.get(1));
    }
    let t = crate::util::now();
    Ok(ids
        .iter()
        .map(|id| {
            let tz = zones.get(id).copied().unwrap_or(chrono_tz::UTC);
            (*id, qualifying.get(id).map_or(0, |days| streak::count(days, local_day(tz, t))))
        })
        .collect())
}

#[derive(Deserialize)]
pub struct PeriodQ {
    period: Option<String>,
}

pub async fn redirect(Query(q): Query<PeriodQ>) -> Redirect {
    if q.period.as_deref().and_then(Period::parse) == Some(Period::Week) {
        Redirect::permanent("/app/leaderboard/?period=week")
    } else {
        Redirect::permanent("/app/leaderboard/")
    }
}

pub async fn data(State(st): State<St>, MaybeSignedIn(session): MaybeSignedIn, Query(q): Query<PeriodQ>) -> Response {
    reply(async {
        signed(session)?;
        let week = q.period.as_deref().and_then(Period::parse) == Some(Period::Week);
        let boards = st.boards.get(&st).await?;
        Ok(boards.pick(week).to_vec())
    }.await)
}
