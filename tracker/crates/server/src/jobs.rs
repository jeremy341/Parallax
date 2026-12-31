use std::time::Duration;

use crate::St;

const EVERY: Duration = Duration::from_secs(300);
const GITHUB_EVERY: Duration = Duration::from_secs(30);

pub async fn cleanup(st: &St) -> anyhow::Result<()> {
    st.limits.cleanup();
    let c = st.pool.get().await?;
    c.execute("DELETE FROM web_sessions WHERE expires_at < now()", &[]).await?;
    c.execute("DELETE FROM auth_flows WHERE expires_at < now()", &[]).await?;
    c.execute("DELETE FROM device_codes WHERE expires_at < now() - interval '1 hour'", &[]).await?;
    c.execute("DELETE FROM device_grants WHERE expires_at < now()", &[]).await?;
    crate::connections::expire(&st.pool).await?;
    c.execute("DELETE FROM upload_usage WHERE day < (now() AT TIME ZONE 'utc')::date - 1", &[]).await?;
    // A webhook still pending after a week is dropped; finished ones are kept for a week, then removed.
    c.execute("UPDATE webhook_deliveries SET state = 'dropped', leased_until = NULL, finished_at = now()
               WHERE state = 'pending' AND created_at < now() - interval '7 days'", &[]).await?;
    c.execute("DELETE FROM webhook_deliveries WHERE finished_at < now() - interval '7 days'", &[]).await?;
    if let Some(m) = &st.mock {
        m.cleanup();
    }
    Ok(())
}

pub fn spawn(st: St) {
    crate::prices::spawn(st.clone());
    tokio::spawn(crate::webhooks::run(st.clone()));
    tokio::spawn(crate::hackatime::run(st.clone()));
    tokio::spawn(crate::slack::run(st.clone()));
    let github = st.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(GITHUB_EVERY);
        loop {
            tick.tick().await;
            if let Err(e) = crate::submissions::run::github_tick(&github).await {
                tracing::warn!(error = format!("{e:#}"), "submission GitHub checks failed");
            }
        }
    });
    let pool = st.pool.clone();
    tokio::spawn(async move {
        match crate::credit::rebuild_stale(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(users = n, revision = parallax_core::credit::REVISION, "rebuilt stored credit"),
            Err(e) => tracing::warn!(error = format!("{e:#}"), "credit rebuild stopped"),
        }
    });
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(EVERY);
        loop {
            tick.tick().await;
            if let Err(e) = cleanup(&st).await {
                tracing::warn!(error = format!("{e:#}"), "cleanup failed");
            }
            if let Err(e) = crate::proof::tick(&st, crate::util::now()).await {
                tracing::warn!(error = format!("{e:#}"), "proof checks failed");
            }
            if let Err(e) = crate::submissions::run::tick(&st).await {
                tracing::warn!(error = format!("{e:#}"), "submission checks failed");
            }
        }
    });
}
