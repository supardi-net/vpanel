pub mod auth;
pub mod config;
pub mod cron;
pub mod files;
pub mod firewall;
pub mod metrics;
pub mod plugins;
pub mod router;
pub mod security;
pub mod systemd;
pub mod terminal;
pub mod types;
pub mod updater;

pub use auth::AuthManager;
pub use config::{AgentConfig, ControlPlaneConfig};
pub use files::SafeFs;
pub use metrics::MetricsCollector;
pub use plugins::{
    PermissionDiff, PluginActionResponse, PluginEngine, PluginError, PluginStatusView,
};
pub use router::{build_core_api_router, CoreApiState};
pub use security::{
    HostSecurityConfig, SecurityAuditor, SecurityBaselineResult, UpdateHostSecurityRequest,
};
pub use types::{
    ApiMessage, AuthMeResponse, AuthSessionInfo, CronJob, FileEntry, FileListResponse,
    FirewallRule, FirewallStatusResponse, HealthResponse, LiveMetrics, MetricSample,
    ServiceActionResponse, SystemService, SystemSummary,
};
pub use updater::{
    ApplyCoreUpdateRequest, ApplyCoreUpdateResponse, CoreUpdateStatus,
};
