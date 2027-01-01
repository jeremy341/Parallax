use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Redirect, Response};
use chrono::{Days, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::api::app::{reply, signed};
use crate::api::recap::{language_runs, stretches};
use crate::api::stats::overlap;
use crate::auth::MaybeSignedIn;
use crate::credit::{day_start, local_day};
use crate::leaderboard::{self, Entry, Figures, Period};
use crate::streak::{self, DAY_SECONDS, MAX_DAYS};
use crate::util::{clean, err, Res};
use crate::St;

const TTL: Duration = Duration::from_secs(60);
const LIMIT: i64 = 100;
/// Language boards read everyone's stored times, so they are kept longer.
const LANGUAGE_TTL: Duration = Duration::from_secs(600);
const FOUND: usize = 20;

#[derive(Clone, Serialize)]
pub struct Line {
    pub rank: u32,
    pub username: String,
    pub name: String,
    pub counted_s: f64,
    /// Null if the person's profile doesn't show it.
    pub streak_days: Option<u32>,
}

/// Everyone ranked in one period, and the streaks of those a board shows.
pub struct Board {
    entries: Vec<Entry>,
    streaks: HashMap<i64, u32>,
}

pub struct Boards {
    today: Board,
    week: Board,
    month: Board,
}

impl Boards {
    fn pick(&self, period: Period) -> &Board {
        match period {
            Period::Today => &self.today,
            Period::Week => &self.week,
            Period::Month => &self.month,
        }
    }
}

/// The people ranked in each language.
type ByLanguage = Arc<HashMap<String, Vec<Entry>>>;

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
    /// The week's, then the month's.
    languages: [Mutex<Option<(Instant, ByLanguage)>>; 2],
}

impl Cache {
    pub async fn invalidate(&self) {
        *self.global.lock().await = None;
        self.friends.lock().await.clear();
        for slot in &self.languages {
            *slot.lock().await = None;
        }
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

    async fn languages(&self, st: &St, period: Period) -> Res<ByLanguage> {
        // Held while it is worked out, so a crowd costs one pass.
        let mut slot = self.languages[usize::from(period == Period::Month)].lock().await;
        if let Some((at, boards)) = &*slot {
            if at.elapsed() < LANGUAGE_TTL {
                return Ok(boards.clone());
            }
        }
        let boards = Arc::new(by_language(st, period).await?);
        *slot = Some((Instant::now(), boards.clone()));
        Ok(boards)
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
    let mut boards = Vec::with_capacity(3);
    for period in [Period::Today, Period::Week, Period::Month] {
        boards.push(leaderboard::top(&c, period, i64::MAX).await?);
    }
    let ids: Vec<i64> = boards.iter().flat_map(|b| b.iter().take(LIMIT as usize)).map(|e| e.user_id).collect::<HashSet<_>>().into_iter().collect();
    let streaks = streaks(&c, &ids).await?;
    let mut boards = boards.into_iter().map(|entries| Board { entries, streaks: streaks.clone() });
    let mut next = || boards.next().expect("one board for each period");
    Ok(Boards { today: next(), week: next(), month: next() })
}

/// Each public person's time in each language over the period's days, worked out as their own language totals are.
/// Whoever shows no languages on their profile is on none of these.
async fn by_language(st: &St, period: Period) -> Res<HashMap<String, Vec<Entry>>> {
    let at = crate::util::now();
    let today = Utc::now().date_naive();
    let first = period.first(today);
    // Anyone's local day is within a day of the UTC one.
    let since = (first.and_time(chrono::NaiveTime::MIN).and_utc().timestamp() - 86_400) as f64;
    let people = st
        .pool
        .get()
        .await?
        .query(
            "SELECT u.id, u.username, u.display_name, u.avatar_url, u.timezone FROM users u
             WHERE u.is_public AND u.trust <> 'banned' AND u.profile_languages
               AND EXISTS (SELECT 1 FROM heartbeats h WHERE h.user_id = u.id AND h.time >= $1 AND h.language IS NOT NULL)
             ORDER BY u.id",
            &[&since],
        )
        .await?;
    let mut boards: HashMap<String, Vec<Entry>> = HashMap::new();
    for person in people {
        let user_id: i64 = person.get(0);
        let tz: chrono_tz::Tz = person.get::<_, String>(4).parse().unwrap_or(chrono_tz::UTC);
        let lo = day_start(tz, first);
        let hi = (at + 60.0).min(today.succ_opt().map_or(at + 60.0, |next| day_start(tz, next)));
        let (credited, reports) = tokio::try_join!(stretches(st, user_id, lo, hi), language_runs(st, user_id, lo, hi))?;
        let mut seconds: HashMap<String, f64> = HashMap::new();
        for ((from, to), language) in reports {
            let secs = overlap(&credited, from, to);
            if secs > 0.0 {
                *seconds.entry(language).or_default() += secs;
            }
        }
        for (language, seconds) in seconds.into_iter().filter(|l| l.1 >= 60.0) {
            boards.entry(language).or_default().push(Entry {
                rank: 0,
                user_id,
                username: person.get(1),
                display_name: person.get(2),
                avatar_url: person.get(3),
                seconds,
            });
        }
    }
    for list in boards.values_mut() {
        list.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(a.user_id.cmp(&b.user_id)));
        for (i, entry) in list.iter_mut().enumerate() {
            entry.rank = i as u32 + 1;
        }
    }
    Ok(boards)
}

/// The first hundred, or whoever matches `find`, at their own ranks.
async fn lines(st: &St, entries: &[Entry], known: &HashMap<i64, u32>, find: Option<&str>) -> Res<Vec<Line>> {
    let shown: Vec<&Entry> = match find {
        None => entries.iter().take(LIMIT as usize).collect(),
        Some(wanted) => entries
            .iter()
            .filter(|e| e.username.contains(wanted) || e.display_name.as_ref().is_some_and(|n| n.to_lowercase().contains(wanted)))
            .take(FOUND)
            .collect(),
    };
    let missing: Vec<i64> = shown.iter().map(|e| e.user_id).filter(|id| !known.contains_key(id)).collect();
    let c = st.pool.get().await?;
    let more = if missing.is_empty() { HashMap::new() } else { streaks(&c, &missing).await? };
    let ids: Vec<i64> = shown.iter().map(|e| e.user_id).collect();
    let unshown: HashSet<i64> = c
        .query("SELECT id FROM users WHERE id = ANY($1) AND NOT profile_streak", &[&ids])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    Ok(shown
        .into_iter()
        .map(|e| Line {
            rank: e.rank,
            name: e.display_name.clone().unwrap_or_else(|| e.username.clone()),
            counted_s: e.seconds,
            streak_days: (!unshown.contains(&e.user_id))
                .then(|| known.get(&e.user_id).or_else(|| more.get(&e.user_id)).copied().unwrap_or(0)),
            username: e.username.clone(),
        })
        .collect())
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
    /// One language's board, for the week or the month.
    language: Option<String>,
    /// Part of a username or display name.
    find: Option<String>,
}

impl PeriodQ {
    fn period(&self) -> Period {
        self.period.as_deref().and_then(Period::parse).unwrap_or(Period::Today)
    }
}

pub async fn redirect(Query(q): Query<PeriodQ>) -> Redirect {
    match q.period() {
        Period::Week => Redirect::permanent("/app/leaderboard/?period=week"),
        Period::Month => Redirect::permanent("/app/leaderboard/?period=month"),
        Period::Today => Redirect::permanent("/app/leaderboard/"),
    }
}

async fn data_body(st: &St, q: &PeriodQ) -> Res<Vec<Line>> {
    let period = q.period();
    let find = q.find.as_deref().map(|f| clean(f, 64).to_lowercase()).filter(|f| !f.is_empty());
    match q.language.as_deref().filter(|l| !l.is_empty()) {
        None => {
            let boards = st.boards.get(st).await?;
            let board = boards.pick(period);
            lines(st, &board.entries, &board.streaks, find.as_deref()).await
        }
        Some(_) if period == Period::Today => Err(err(StatusCode::BAD_REQUEST, "Language boards are for the week or the month.")),
        Some(language) => {
            let boards = st.boards.languages(st, period).await?;
            let entries = boards.get(language).map(Vec::as_slice).unwrap_or_default();
            lines(st, entries, &HashMap::new(), find.as_deref()).await
        }
    }
}

pub async fn data(State(st): State<St>, MaybeSignedIn(session): MaybeSignedIn, Query(q): Query<PeriodQ>) -> Response {
    reply(async {
        signed(session)?;
        data_body(&st, &q).await
    }.await)
}

/// The languages that have a board, those with the most people first.
pub async fn languages(State(st): State<St>, MaybeSignedIn(session): MaybeSignedIn, Query(q): Query<PeriodQ>) -> Response {
    reply(async {
        signed(session)?;
        let period = if q.period() == Period::Month { Period::Month } else { Period::Week };
        let boards = st.boards.languages(&st, period).await?;
        let mut list: Vec<(&String, usize)> = boards.iter().map(|(language, people)| (language, people.len())).collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        Ok(list.into_iter().map(|l| l.0.clone()).collect::<Vec<_>>())
    }.await)
}
