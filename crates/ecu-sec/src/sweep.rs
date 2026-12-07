//! Bounded-concurrency sweep on tokio.
//!
//! At most `concurrency` probes are in flight; each host gets
//! `1 + retries` attempts of `timeout` each. The range policy is checked
//! before the first packet, so a refused range sends nothing.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::cidr::Ipv4Net;
use crate::error::SecError;
use crate::probe::Prober;
use crate::scope::{RangeClass, ScopePolicy};

/// Limits for a sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweepConfig {
    /// Probes in flight at once (1–256).
    pub concurrency: usize,
    /// Wait per attempt (50 ms – 10 s).
    pub timeout: Duration,
    /// Extra attempts for silent hosts (0–3).
    pub retries: u8,
}

impl Default for SweepConfig {
    fn default() -> Self {
        Self {
            concurrency: 64,
            timeout: Duration::from_millis(1000),
            retries: 1,
        }
    }
}

impl SweepConfig {
    pub const MAX_CONCURRENCY: usize = 256;

    pub fn validate(&self) -> Result<(), SecError> {
        if !(1..=Self::MAX_CONCURRENCY).contains(&self.concurrency) {
            return Err(SecError::InvalidConfig(format!(
                "concurrency must be 1–{} (got {})",
                Self::MAX_CONCURRENCY,
                self.concurrency
            )));
        }
        if !(Duration::from_millis(50)..=Duration::from_secs(10)).contains(&self.timeout) {
            return Err(SecError::InvalidConfig(
                "timeout must be 50–10000 ms".into(),
            ));
        }
        if self.retries > 3 {
            return Err(SecError::InvalidConfig("retries must be 0–3".into()));
        }
        Ok(())
    }
}

/// Outcome for one host.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HostResult {
    pub ip: Ipv4Addr,
    pub up: bool,
    /// Round-trip time of the successful attempt, in milliseconds.
    pub rtt_ms: Option<f64>,
    /// Attempts made (1 + retries used).
    pub attempts: u8,
}

/// Result of a whole sweep.
#[derive(Debug, Clone)]
pub struct SweepReport {
    pub net: Ipv4Net,
    pub class: RangeClass,
    pub method: &'static str,
    /// Every host, sorted by address.
    pub results: Vec<HostResult>,
    /// Hosts whose probe failed locally (not "no reply").
    pub errors: usize,
    pub elapsed: Duration,
}

impl SweepReport {
    pub fn responded(&self) -> impl Iterator<Item = &HostResult> {
        self.results.iter().filter(|r| r.up)
    }
}

/// Sweep `net`. `on_result` is called as each host finishes, with
/// `(result, done, total)`, for progress display.
pub async fn sweep<P: Prober>(
    net: Ipv4Net,
    policy: ScopePolicy,
    prober: Arc<P>,
    config: SweepConfig,
    mut on_result: impl FnMut(&HostResult, u64, u64),
) -> Result<SweepReport, SecError> {
    config.validate()?;
    let class = policy.check(&net)?; // before any packet is sent
    let total = net.host_count();
    let start = Instant::now();
    let limit = Arc::new(Semaphore::new(config.concurrency));
    let mut tasks: JoinSet<(HostResult, bool)> = JoinSet::new();
    let mut results = Vec::with_capacity(total as usize);
    let mut errors = 0usize;
    let mut done = 0u64;

    let mut record = |outcome: Result<(HostResult, bool), tokio::task::JoinError>,
                      results: &mut Vec<HostResult>,
                      errors: &mut usize| {
        done += 1;
        match outcome {
            Ok((r, failed)) => {
                *errors += usize::from(failed);
                on_result(&r, done, total);
                results.push(r);
            }
            Err(_) => *errors += 1, // a probe task panicked; count, keep going
        }
    };

    for ip in net.hosts() {
        // Acquire before spawning: bounds tasks and memory, not just sockets.
        let permit = limit
            .clone()
            .acquire_owned()
            .await
            .expect("semaphore never closed");
        let prober = prober.clone();
        tasks.spawn(async move {
            let _permit = permit;
            probe_host(&*prober, ip, config).await
        });
        while let Some(outcome) = tasks.try_join_next() {
            record(outcome, &mut results, &mut errors);
        }
    }
    while let Some(outcome) = tasks.join_next().await {
        record(outcome, &mut results, &mut errors);
    }

    results.sort_by_key(|r| r.ip);
    Ok(SweepReport {
        net,
        class,
        method: prober.method(),
        results,
        errors,
        elapsed: start.elapsed(),
    })
}

/// Returns the host result and whether a local error occurred.
async fn probe_host<P: Prober>(
    prober: &P,
    ip: Ipv4Addr,
    config: SweepConfig,
) -> (HostResult, bool) {
    let mut failed = false;
    for attempt in 1..=config.retries + 1 {
        match prober.probe(ip, config.timeout).await {
            Ok(Some(rtt)) => {
                return (
                    HostResult {
                        ip,
                        up: true,
                        rtt_ms: Some(rtt.as_secs_f64() * 1000.0),
                        attempts: attempt,
                    },
                    false,
                );
            }
            Ok(None) => {}
            Err(e) => {
                log::debug!(target: "ecu_sec", "probe error kind={:?}", e.kind());
                failed = true;
            }
        }
    }
    (
        HostResult {
            ip,
            up: false,
            rtt_ms: None,
            attempts: config.retries + 1,
        },
        failed,
    )
}

/// Run a sweep on a private multi-threaded runtime (for synchronous callers
/// such as the CLI, which has no runtime of its own).
pub fn sweep_blocking<P: Prober>(
    net: Ipv4Net,
    policy: ScopePolicy,
    prober: Arc<P>,
    config: SweepConfig,
    on_result: impl FnMut(&HostResult, u64, u64),
) -> Result<SweepReport, SecError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .thread_name("ecu-sec")
        .build()
        .map_err(SecError::Runtime)?;
    rt.block_on(sweep(net, policy, prober, config, on_result))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// What a scripted host does on each attempt.
    #[derive(Clone, Copy)]
    enum Step {
        Reply(u64), // after N ms
        Silent,
        Fail,
    }

    /// Deterministic prober: no packets, scripted per host and attempt.
    #[derive(Default)]
    struct Scripted {
        script: HashMap<Ipv4Addr, Vec<Step>>,
        attempts: Mutex<HashMap<Ipv4Addr, usize>>,
        in_flight: Arc<AtomicUsize>,
        max_in_flight: Arc<AtomicUsize>,
        delay_ms: u64,
    }

    impl Scripted {
        fn with(mut self, ip: [u8; 4], steps: &[Step]) -> Self {
            self.script.insert(Ipv4Addr::from(ip), steps.to_vec());
            self
        }
    }

    impl Prober for Scripted {
        fn method(&self) -> &'static str {
            "scripted"
        }

        fn probe(
            &self,
            ip: Ipv4Addr,
            _timeout: Duration,
        ) -> impl Future<Output = io::Result<Option<Duration>>> + Send {
            let n = {
                let mut a = self.attempts.lock().unwrap();
                let e = a.entry(ip).or_default();
                *e += 1;
                *e - 1
            };
            let step = self
                .script
                .get(&ip)
                .and_then(|s| s.get(n).copied())
                .unwrap_or(Step::Silent);
            let (in_flight, max) = (self.in_flight.clone(), self.max_in_flight.clone());
            let delay = self.delay_ms;
            async move {
                // Count while the probe is actually running.
                let now = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                max.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(delay)).await;
                in_flight.fetch_sub(1, Ordering::SeqCst);
                match step {
                    Step::Reply(ms) => Ok(Some(Duration::from_millis(ms))),
                    Step::Silent => Ok(None),
                    Step::Fail => Err(io::Error::other("scripted failure")),
                }
            }
        }
    }

    fn net(s: &str) -> Ipv4Net {
        s.parse().unwrap()
    }

    fn cfg(concurrency: usize, retries: u8) -> SweepConfig {
        SweepConfig {
            concurrency,
            timeout: Duration::from_millis(100),
            retries,
        }
    }

    #[tokio::test]
    async fn finds_responding_hosts_sorted() {
        let p = Arc::new(
            Scripted::default()
                .with([192, 168, 1, 20], &[Step::Reply(3)])
                .with([192, 168, 1, 1], &[Step::Reply(1)]),
        );
        let r = sweep(
            net("192.168.1.0/24"),
            ScopePolicy::default(),
            p,
            cfg(32, 0),
            |_, _, _| {},
        )
        .await
        .unwrap();
        assert_eq!(r.results.len(), 254);
        let up: Vec<_> = r.responded().map(|h| h.ip.to_string()).collect();
        assert_eq!(up, vec!["192.168.1.1", "192.168.1.20"]);
        assert_eq!(r.responded().next().unwrap().rtt_ms, Some(1.0));
        assert!(
            r.results.windows(2).all(|w| w[0].ip < w[1].ip),
            "sorted by address"
        );
        assert_eq!(
            (r.class, r.method, r.errors),
            (RangeClass::Private, "scripted", 0)
        );
    }

    #[tokio::test]
    async fn retries_rescue_a_flaky_host() {
        let flaky = [10, 0, 0, 2];
        let steps = [Step::Silent, Step::Reply(5)];
        let p = Arc::new(Scripted::default().with(flaky, &steps));
        let r = sweep(
            net("10.0.0.0/30"),
            ScopePolicy::default(),
            p,
            cfg(4, 1),
            |_, _, _| {},
        )
        .await
        .unwrap();
        let host = r
            .results
            .iter()
            .find(|h| h.ip == Ipv4Addr::from(flaky))
            .unwrap();
        assert!(host.up);
        assert_eq!(host.attempts, 2);

        let p = Arc::new(Scripted::default().with(flaky, &steps));
        let r = sweep(
            net("10.0.0.0/30"),
            ScopePolicy::default(),
            p,
            cfg(4, 0),
            |_, _, _| {},
        )
        .await
        .unwrap();
        assert!(
            !r.results
                .iter()
                .find(|h| h.ip == Ipv4Addr::from(flaky))
                .unwrap()
                .up,
            "no retry, no reply"
        );
    }

    #[tokio::test]
    async fn local_failures_are_counted_not_fatal() {
        let p = Arc::new(Scripted::default().with([10, 0, 0, 1], &[Step::Fail, Step::Fail]));
        let r = sweep(
            net("10.0.0.0/30"),
            ScopePolicy::default(),
            p,
            cfg(4, 1),
            |_, _, _| {},
        )
        .await
        .unwrap();
        assert_eq!(r.errors, 1);
        assert_eq!(r.responded().count(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrency_is_bounded() {
        let p = Arc::new(Scripted {
            delay_ms: 20,
            ..Default::default()
        });
        let probe_count = Arc::new(AtomicUsize::new(0));
        let pc = probe_count.clone();
        let r = sweep(
            net("10.0.0.0/26"),
            ScopePolicy::default(),
            p.clone(),
            cfg(8, 0),
            move |_, _, _| {
                pc.fetch_add(1, Ordering::SeqCst);
            },
        )
        .await
        .unwrap();
        assert_eq!(r.results.len(), 62);
        assert_eq!(
            probe_count.load(Ordering::SeqCst),
            62,
            "progress called once per host"
        );
        let max = p.max_in_flight.load(Ordering::SeqCst);
        assert!(max <= 8, "{max} probes ran at once; the limit is 8");
        assert!(max >= 2, "probes should run in parallel (max seen {max})");
        assert_eq!(p.in_flight.load(Ordering::SeqCst), 0, "all probes finished");
    }

    #[tokio::test]
    async fn policy_is_checked_before_any_probe() {
        let p = Arc::new(Scripted::default());
        let err = sweep(
            net("8.8.8.0/30"),
            ScopePolicy::default(),
            p.clone(),
            cfg(4, 0),
            |_, _, _| {},
        )
        .await;
        assert!(matches!(err, Err(SecError::PublicRange { .. })));
        assert!(
            p.attempts.lock().unwrap().is_empty(),
            "no probe was sent for a refused range"
        );

        let err = sweep(
            net("10.0.0.0/8"),
            ScopePolicy::default(),
            p.clone(),
            cfg(4, 0),
            |_, _, _| {},
        )
        .await;
        assert!(matches!(err, Err(SecError::TooLarge { .. })));
        assert!(p.attempts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn invalid_config_is_rejected() {
        let p = Arc::new(Scripted::default());
        for bad in [
            cfg(0, 0),
            cfg(257, 0),
            cfg(4, 4),
            SweepConfig {
                timeout: Duration::from_millis(10),
                ..cfg(4, 0)
            },
        ] {
            let err = sweep(
                net("10.0.0.0/30"),
                ScopePolicy::default(),
                p.clone(),
                bad,
                |_, _, _| {},
            )
            .await;
            assert!(matches!(err, Err(SecError::InvalidConfig(_))));
        }
    }

    #[test]
    fn blocking_wrapper_runs_without_an_outer_runtime() {
        let p = Arc::new(Scripted::default().with([127, 0, 0, 1], &[Step::Reply(0)]));
        let r = sweep_blocking(
            net("127.0.0.1/32"),
            ScopePolicy::default(),
            p,
            cfg(1, 0),
            |_, _, _| {},
        )
        .unwrap();
        assert_eq!(r.responded().count(), 1);
    }
}
