use std::collections::VecDeque;
use std::net::UdpSocket;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use chrono::Local;
use sysinfo::{Disks, Networks, Pid, ProcessesToUpdate, System};
use tokio::sync::broadcast;

use crate::types::{LiveMetrics, MetricSample, SystemSummary};

const MAX_HISTORY_SAMPLES: usize = 24;

#[derive(Clone)]
pub struct MetricsCollector {
    inner: Arc<RwLock<CollectorInner>>,
    tx: broadcast::Sender<LiveMetrics>,
    region: String,
    core_version: String,
    binary_mb: f64,
}

struct CollectorInner {
    sys: System,
    disks: Disks,
    networks: Networks,
    last_net_tick: Instant,
    history: VecDeque<MetricSample>,
    latest_metrics: LiveMetrics,
    latest_summary: SystemSummary,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn detect_local_ipv4() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|sock| {
            sock.connect("8.8.8.8:80")?;
            sock.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

fn current_binary_size_mb() -> f64 {
    std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| round1(m.len() as f64 / (1024.0 * 1024.0)))
        .unwrap_or(0.0)
}

impl MetricsCollector {
    pub fn new(region: impl Into<String>, core_version: impl Into<String>) -> Self {
        let region = region.into();
        let core_version = core_version.into();
        let binary_mb = current_binary_size_mb();

        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();

        let (summary, metrics, initial_sample) =
            Self::compute_snapshot(&mut sys, &disks, &networks, 1.0, &region, &core_version, binary_mb);

        let mut history = VecDeque::with_capacity(MAX_HISTORY_SAMPLES);
        history.push_back(initial_sample);

        let mut latest_metrics = metrics;
        latest_metrics.history = history.iter().cloned().collect();

        let (tx, _) = broadcast::channel(32);

        Self {
            inner: Arc::new(RwLock::new(CollectorInner {
                sys,
                disks,
                networks,
                last_net_tick: Instant::now(),
                history,
                latest_metrics,
                latest_summary: summary,
            })),
            tx,
            region,
            core_version,
            binary_mb,
        }
    }

    pub fn spawn_background_ticker(&self, interval_secs: u64) {
        let collector = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs.max(1)));
            // First tick fires immediately; skip it since `new()` already sampled.
            ticker.tick().await;
            loop {
                ticker.tick().await;
                collector.refresh();
            }
        });
    }

    pub fn refresh(&self) -> LiveMetrics {
        let mut guard = self.inner.write().expect("metrics lock poisoned");
        let elapsed = guard.last_net_tick.elapsed().as_secs_f64().max(0.2);
        guard.last_net_tick = Instant::now();

        guard.sys.refresh_cpu_usage();
        guard.sys.refresh_memory();
        let pid = Pid::from_u32(std::process::id());
        guard.sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        guard.disks.refresh(false);
        guard.networks.refresh(false);

        let CollectorInner {
            sys,
            disks,
            networks,
            history,
            latest_metrics,
            latest_summary,
            ..
        } = &mut *guard;

        let (summary, mut metrics, sample) = Self::compute_snapshot(
            sys,
            disks,
            networks,
            elapsed,
            &self.region,
            &self.core_version,
            self.binary_mb,
        );

        if history.len() >= MAX_HISTORY_SAMPLES {
            history.pop_front();
        }
        history.push_back(sample);
        metrics.history = history.iter().cloned().collect();

        *latest_summary = summary;
        *latest_metrics = metrics.clone();
        drop(guard);

        let _ = self.tx.send(metrics.clone());
        metrics
    }

    pub fn summary(&self) -> SystemSummary {
        self.inner.read().expect("metrics lock poisoned").latest_summary.clone()
    }

    pub fn metrics(&self) -> LiveMetrics {
        self.inner.read().expect("metrics lock poisoned").latest_metrics.clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LiveMetrics> {
        self.tx.subscribe()
    }

    fn compute_snapshot(
        sys: &mut System,
        disks: &Disks,
        networks: &Networks,
        elapsed_secs: f64,
        region: &str,
        core_version: &str,
        binary_mb: f64,
    ) -> (SystemSummary, LiveMetrics, MetricSample) {
        let cpu_f = sys.global_cpu_usage().clamp(0.0, 100.0);
        let cpu_percent = cpu_f.round() as u8;

        let total_mem_bytes = sys.total_memory().max(1);
        let used_mem_bytes = sys.used_memory();
        let total_memory_gb = round2(total_mem_bytes as f64 / 1_073_741_824.0);
        let ram_used_gb = round2(used_mem_bytes as f64 / 1_073_741_824.0);
        let ram_percent = ((used_mem_bytes as f64 / total_mem_bytes as f64) * 100.0)
            .clamp(0.0, 100.0)
            .round() as u8;

        // Pick primary root mount ("/") if available, otherwise sum unique physical disks
        let (total_disk_bytes, avail_disk_bytes) = disks
            .list()
            .iter()
            .find(|d| d.mount_point() == std::path::Path::new("/"))
            .map(|d| (d.total_space(), d.available_space()))
            .unwrap_or_else(|| {
                disks.list().iter().fold((0u64, 0u64), |(tot, av), d| {
                    (tot.saturating_add(d.total_space()), av.saturating_add(d.available_space()))
                })
            });

        let used_disk_bytes = total_disk_bytes.saturating_sub(avail_disk_bytes);
        let total_disk_gb = round1(total_disk_bytes as f64 / 1_073_741_824.0);
        let used_disk_gb = round1(used_disk_bytes as f64 / 1_073_741_824.0);
        let disk_percent = if total_disk_bytes > 0 {
            round1((used_disk_bytes as f64 / total_disk_bytes as f64) * 100.0)
        } else {
            0.0
        };

        let (rx_bytes, tx_bytes) = networks.list().iter().fold((0u64, 0u64), |(rx, tx), (name, data)| {
            if name == "lo" {
                (rx, tx)
            } else {
                (rx.saturating_add(data.received()), tx.saturating_add(data.transmitted()))
            }
        });

        let net_in_mbps = round2((rx_bytes as f64 * 8.0) / (elapsed_secs * 1_000_000.0));
        let net_out_mbps = round2((tx_bytes as f64 * 8.0) / (elapsed_secs * 1_000_000.0));

        let load = System::load_average();
        let load_avg = [round2(load.one), round2(load.five), round2(load.fifteen)];

        let pid = Pid::from_u32(std::process::id());
        let core_memory_mb = sys
            .process(pid)
            .map(|p| round1(p.memory() as f64 / (1024.0 * 1024.0)))
            .unwrap_or(10.0);

        let cpu_model = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Linux CPU".to_string());

        let summary = SystemSummary {
            hostname: System::host_name().unwrap_or_else(|| "vpanel-node".to_string()),
            os: System::long_os_version().unwrap_or_else(|| "Linux".to_string()),
            kernel: System::kernel_version().unwrap_or_else(|| "unknown".to_string()),
            arch: std::env::consts::ARCH.to_string(),
            ipv4: detect_local_ipv4(),
            ipv6: "::1".to_string(),
            region: region.to_string(),
            uptime_seconds: System::uptime(),
            core_version: core_version.to_string(),
            core_binary_mb: binary_mb,
            core_memory_mb,
            cpu_model,
            cpu_cores: sys.cpus().len().max(1),
            total_memory_gb,
            total_disk_gb,
            used_disk_gb,
        };

        let sample = MetricSample {
            time: Local::now().format("%H:%M").to_string(),
            cpu: cpu_percent,
            ram: ram_percent,
            net_in_mbps,
            net_out_mbps,
        };

        let metrics = LiveMetrics {
            cpu_percent,
            ram_percent,
            ram_used_gb,
            disk_percent,
            disk_used_gb: used_disk_gb,
            net_in_mbps,
            net_out_mbps,
            load_avg,
            history: Vec::new(),
        };

        (summary, metrics, sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_real_host_metrics_and_appends_history() {
        let collector = MetricsCollector::new("Test Region", "0.2.0-test");
        let summary = collector.summary();
        assert!(!summary.hostname.is_empty());
        assert!(summary.cpu_cores >= 1);
        assert!(summary.total_memory_gb > 0.0);

        let before = collector.metrics().history.len();
        let updated = collector.refresh();
        assert_eq!(updated.history.len(), before + 1);
        assert!(updated.cpu_percent <= 100);
        assert!(updated.ram_percent <= 100);
    }
}
