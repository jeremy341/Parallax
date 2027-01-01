//! Leaderboard periods use UTC day buckets for a consistent public date range.
//! Only public, non-banned profiles are listed. Friend boards (`api/boards.rs`) take their members' figures from here.

use std::collections::HashMap;

use anyhow::Result;
use chrono::{Datelike, Days, NaiveDate};
use deadpool_postgres::GenericClient;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Week,
    /// This calendar month.
    Month,
}

impl Period {
    pub fn parse(s: &str) -> Option<Period> {
        match s {
            "today" | "daily" => Some(Period::Today),
            "week" | "weekly" | "last_7_days" => Some(Period::Week),
            "month" | "monthly" => Some(Period::Month),
            _ => None,
        }
    }

    /// The first day of the period that ends `today`.
    pub fn first(self, today: NaiveDate) -> NaiveDate {
        match self {
            Period::Today => today,
            Period::Week => today.checked_sub_days(Days::new(6)).unwrap_or(today),
            Period::Month => today.with_day(1).unwrap_or(today),
        }
    }
}

/// One person's counted seconds in each period.
#[derive(Debug, Clone, Copy, Default)]
pub struct Figures {
    pub today: f64,
    pub week: f64,
    pub month: f64,
}

/// The figures of these people, by the same days as the leaderboard. Whoever has nothing is left out.
pub async fn figures(c: &impl GenericClient, ids: &[i64]) -> Result<HashMap<i64, Figures>> {
    let today = chrono::Utc::now().date_naive();
    let (week, month) = (Period::Week.first(today), Period::Month.first(today));
    let rows = c
        .query(
            "SELECT user_id,
                    COALESCE(sum(seconds) FILTER (WHERE day = $4), 0)::float8,
                    COALESCE(sum(seconds) FILTER (WHERE day >= $2), 0)::float8,
                    COALESCE(sum(seconds) FILTER (WHERE day >= $3), 0)::float8
             FROM user_days WHERE user_id = ANY($1) AND class <> 'agent' AND day >= LEAST($2::date, $3::date) AND day <= $4
             GROUP BY user_id",
            &[&ids, &week, &month, &today],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), Figures { today: r.get(1), week: r.get(2), month: r.get(3) })).collect())
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub rank: u32,
    pub user_id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub seconds: f64,
}

pub async fn top(c: &impl GenericClient, period: Period, limit: i64) -> Result<Vec<Entry>> {
    let today = chrono::Utc::now().date_naive();
    let rows = c
        .query(
            "SELECT u.id, u.username, u.display_name, u.avatar_url, sum(d.seconds) AS secs
             FROM user_days d JOIN users u ON u.id = d.user_id
             WHERE u.is_public AND u.trust <> 'banned' AND d.class <> 'agent'
               AND d.day >= $1::date AND d.day <= $3::date
             GROUP BY u.id HAVING sum(d.seconds) >= 60
             ORDER BY secs DESC, u.id LIMIT $2",
            &[&period.first(today), &limit, &today],
        )
        .await?;
    Ok(rows
        .iter()
        .enumerate()
        .map(|(i, r)| Entry {
            rank: i as u32 + 1,
            user_id: r.get(0),
            username: r.get(1),
            display_name: r.get(2),
            avatar_url: r.get(3),
            seconds: r.get(4),
        })
        .collect())
}
