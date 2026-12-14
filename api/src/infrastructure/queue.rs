use std::sync::Arc;

use apalis::layers::WorkerBuilderExt;
use apalis::layers::retry::RetryPolicy;
use apalis::prelude::*;
use apalis_redis::{Config, RedisStorage};
use redis::AsyncCommands;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use tokio::sync::watch;
use tokio::time::{Duration, sleep};

use crate::application::jobs::{
    FastJob, MediumJob, SlowJob, handle_fast_job, handle_medium_job, handle_slow_job,
};
use crate::shared::app_state::AppState;

pub struct QueueStorages {
    pub fast: RedisStorage<FastJob>,
    pub medium: RedisStorage<MediumJob>,
    pub slow: RedisStorage<SlowJob>,
}

const WORKER_POLL_INTERVAL: Duration = Duration::from_millis(500);

pub async fn create_storages(redis_url: &str, response_timeout: Duration) -> QueueStorages {
    let redis_conn = create_redis_connection_with_retry(redis_url, response_timeout).await;

    QueueStorages {
        fast: RedisStorage::new(redis_conn.clone())
            .with_config(Config::default().queue("autofile-fast")),

        medium: RedisStorage::new(redis_conn.clone())
            .with_config(Config::default().queue("autofile-medium")),

        slow: RedisStorage::new(redis_conn).with_config(Config::default().queue("autofile-slow")),
    }
}

pub async fn run_workers(app_state: Arc<AppState>, shutdown: watch::Receiver<bool>) {
    // A monitor waits for all its workers to exit. Isolate each queue so one
    // failed poller can restart while the other queues keep processing jobs.
    tokio::join!(
        supervise("fast", shutdown.clone(), |fast_worker_name| {
            let app_state = app_state.clone();
            Monitor::new().register(move |_| {
                // One or more workers pulling from Redis
                WorkerBuilder::new(fast_worker_name.clone())
                    .backend(
                        app_state
                            .fast_jobs
                            .as_ref()
                            .clone()
                            .poll_with_interval(WORKER_POLL_INTERVAL),
                    )
                    .concurrency(6) // Adjust concurrency as needed
                    .retry(RetryPolicy::retries(7))
                    .catch_panic()
                    .enable_tracing()
                    .data(app_state.clone())
                    .build(handle_fast_job)
            })
        }),
        supervise("medium", shutdown.clone(), |medium_worker_name| {
            let app_state = app_state.clone();
            Monitor::new().register(move |_| {
                WorkerBuilder::new(medium_worker_name.clone())
                    .backend(
                        app_state
                            .medium_jobs
                            .as_ref()
                            .clone()
                            .poll_with_interval(WORKER_POLL_INTERVAL),
                    )
                    .concurrency(4)
                    .retry(RetryPolicy::retries(7))
                    .catch_panic()
                    .enable_tracing()
                    .data(app_state.clone())
                    .build(handle_medium_job)
            })
        }),
        supervise("slow", shutdown, |slow_worker_name| {
            let app_state = app_state.clone();
            Monitor::new().register(move |_| {
                WorkerBuilder::new(slow_worker_name.clone())
                    .backend(
                        app_state
                            .slow_jobs
                            .as_ref()
                            .clone()
                            .poll_with_interval(WORKER_POLL_INTERVAL),
                    )
                    .concurrency(2)
                    .retry(RetryPolicy::retries(7))
                    .catch_panic()
                    .enable_tracing()
                    .data(app_state.clone())
                    .build(handle_slow_job)
            })
        }),
    );
}

async fn supervise(
    queue: &str,
    mut shutdown: watch::Receiver<bool>,
    build: impl Fn(String) -> Monitor,
) {
    while !*shutdown.borrow() {
        // Redis may still consider the previous registration active.
        let name = format!("{queue}-job-worker-{:08x}", rand::random::<u32>());
        let mut signal = shutdown.clone();
        let result = build(name.clone())
            .on_event(|worker, e| match e {
                Event::HeartBeat => tracing::debug!(worker = %worker.name(), "{e}"),
                Event::Error(_) => tracing::error!(worker = %worker.name(), "{e}"),
                _ => tracing::info!(worker = %worker.name(), "{e}"),
            })
            // In Apalis 1.4, without a terminator run_with_signal waits for
            // the signal even after failure. Race it but allow unlimited drain.
            .with_terminator(std::future::pending())
            .run_with_signal(async move {
                let _ = signal.changed().await;
                Ok(())
            })
            .await;
        if *shutdown.borrow() || shutdown.has_changed().is_err() {
            return;
        }
        tracing::error!(queue, worker = %name, ?result, "Queue worker exited; restarting in 5 seconds");
        tokio::select! {
            _ = shutdown.changed() => return,
            _ = sleep(Duration::from_secs(5)) => {}
        }
    }
}

async fn connect_redis(
    redis_url: &str,
    response_timeout: Duration,
) -> redis::RedisResult<ConnectionManager> {
    let client = redis::Client::open(redis_url)?;
    let config = ConnectionManagerConfig::new().set_response_timeout(Some(response_timeout));
    let mut conn = client.get_connection_manager_with_config(config).await?;
    conn.ping::<String>().await?;
    Ok(conn)
}

async fn create_redis_connection_with_retry(
    redis_url: &str,
    response_timeout: Duration,
) -> ConnectionManager {
    let mut attempt = 1;

    loop {
        match connect_redis(redis_url, response_timeout).await {
            Ok(conn) => {
                tracing::info!(
                    attempts = attempt,
                    ?response_timeout,
                    "Redis connection created"
                );
                return conn;
            }
            Err(err) => {
                tracing::warn!(
                    attempt,
                    error = %err,
                    "Redis not reachable; retrying in 5 seconds"
                );
            }
        }

        sleep(Duration::from_secs(5)).await;
        attempt += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testcontainers::runners::AsyncRunner;
    use testcontainers_modules::valkey::{VALKEY_PORT, Valkey};
    use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
    use tokio::time::timeout;

    #[tokio::test]
    async fn valkey_commands_respect_the_configured_response_timeout() {
        let server = Valkey::default().start().await.unwrap();
        let port = server.get_host_port_ipv4(VALKEY_PORT).await.unwrap();
        let url = format!("redis://127.0.0.1:{port}");
        let mut short = connect_redis(&url, Duration::from_millis(500))
            .await
            .unwrap();
        let mut long = connect_redis(&url, Duration::from_secs(2)).await.unwrap();
        let mut admin = redis::Client::open(url)
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap();

        // Pause this isolated instance, then exercise both deadlines concurrently.
        redis::cmd("CLIENT")
            .arg("PAUSE")
            .arg(1250)
            .arg("ALL")
            .exec_async(&mut admin)
            .await
            .unwrap();
        let (short_result, long_result) =
            tokio::join!(short.ping::<String>(), long.ping::<String>());
        assert!(short_result.unwrap_err().is_timeout());
        assert_eq!(long_result.unwrap(), "PONG");

        redis::cmd("CLIENT")
            .arg("PAUSE")
            .arg(3000)
            .arg("ALL")
            .exec_async(&mut admin)
            .await
            .unwrap();
        assert!(long.ping::<String>().await.unwrap_err().is_timeout());
    }

    #[tokio::test]
    async fn processes_jobs_after_a_redis_poll_error() {
        let server = Valkey::default().start().await.unwrap();
        let port = server.get_host_port_ipv4(VALKEY_PORT).await.unwrap();
        let mut conn = apalis_redis::connect(format!("redis://127.0.0.1:{port}"))
            .await
            .unwrap();
        let config = Config::default().queue("test");
        let mut jobs = RedisStorage::<u32>::new(conn.clone()).with_config(config.clone());
        let backend = jobs.clone();
        let (stop, shutdown) = watch::channel(false);
        let (tx, mut rx) = unbounded_channel::<u32>();
        let worker = tokio::spawn(supervise("test", shutdown, move |name| {
            let backend = backend.clone();
            let tx = tx.clone();
            Monitor::new().register(move |_| {
                WorkerBuilder::new(name.clone())
                    .backend(backend.clone().poll_with_interval(WORKER_POLL_INTERVAL))
                    .data(tx.clone())
                    .build(async |n: u32, tx: Data<UnboundedSender<u32>>| {
                        tx.send(n).unwrap();
                    })
            })
        }));
        let deadline = Duration::from_secs(10);
        jobs.push(1).await.unwrap();
        assert_eq!(timeout(deadline, rx.recv()).await.unwrap(), Some(1));

        // Force WRONGTYPE on the next fetch from this isolated, empty queue.
        conn.set_ex::<_, _, ()>(config.active_jobs_list(), "invalid", 2)
            .await
            .unwrap();
        sleep(Duration::from_secs(3)).await;
        jobs.push(2).await.unwrap();
        assert_eq!(timeout(deadline, rx.recv()).await.unwrap(), Some(2));
        let registrations: usize = conn.zcard(config.workers_set()).await.unwrap();
        assert_eq!(registrations, 2);
        stop.send(true).unwrap();
        timeout(deadline, worker).await.unwrap().unwrap();
    }
}
