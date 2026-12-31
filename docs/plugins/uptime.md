# Uptime & Endpoint Monitor (`uptime-monitor`)

- **Crate**: `crates/vpanel-plugin-uptime`
- **Plugin ID**: `uptime-monitor`
- **WebUI Route**: `/plugins/uptime-monitor`
- **Layanan OS**: Native Rust (tidak memerlukan daemon OS eksternal)

## Kelengkapan Fitur
- **HTTP/HTTPS & TCP Port Probing**: Memantau endpoint eksternal maupun internal (website, API, database, SMTP/IMAP, game server) secara berkala dengan interval kustom dan pemeriksaan status HTTP / kata kunci respon.
- **Heartbeat Timeline & SLA Metrics**: Menampilkan bar status heartbeat, persentase uptime **24 jam / 7 hari / 30 hari**, dan grafik latensi (ms).
- **Multi-Channel Alerting**: Mengirim notifikasi insiden down/recovery ke **Telegram**, **Discord**, **Slack**, maupun **Custom Webhook**.

## Keunggulan
- Berjalan 100% native di dalam sidecar Rust (`vpanel-plugin-uptime`) dengan jejak RAM sangat kecil — tanpa perlu container Node.js/SQLite tambahan seperti Uptime Kuma.
