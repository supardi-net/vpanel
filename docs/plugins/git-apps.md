# Git Deploy & App Manager (`git-apps`)

- **Crate**: `crates/vpanel-plugin-git-apps`
- **Plugin ID**: `git-apps`
- **WebUI Route**: `/plugins/git-apps`
- **Layanan OS**: `git`, `systemd`, `nginx` (opsional `node`, `python3`, `go`)

## Kelengkapan Fitur
- **Zero-Dockerfile Git Deploy**: Deploy aplikasi **Node.js / Next.js / SvelteKit**, **Python**, **Go**, atau **Static Site** langsung dari repository GitHub/GitLab/Gitea tanpa perlu menulis Dockerfile.
- **Ed25519 SSH Deploy Key**: Otomatis membuat pasangan SSH key Ed25519 per aplikasi untuk akses clone repository privat secara aman.
- **Secure `.env` Editor**: Mengelola variabel lingkungan aplikasi dengan izin file otomatis `chmod 0600`.
- **Systemd + Nginx TLS 1.3 Reverse Proxy**: Otomatis membuat unit `systemd` untuk proses aplikasi, reverse proxy Nginx dengan HTTPS, serta tombol start/stop/restart & viewer build/runtime log.
- **Auto-Redeploy Webhook**: Endpoint webhook dengan verifikasi tanda tangan **HMAC-SHA256** untuk auto-deploy setiap kali ada `git push` ke branch target.
