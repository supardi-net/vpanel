# Docker & Compose Engine (`docker-engine`)

- **Crate**: `crates/vpanel-plugin-docker`
- **Plugin ID**: `docker-engine`
- **WebUI Route**: `/plugins/docker-engine`
- **Layanan OS**: `dockerd` (`/var/run/docker.sock`)

## Kelengkapan Fitur
- **Container Lifecycle**: Daftar container real-time, start, stop, restart, remove, statistik CPU/RAM, dan live log streaming langsung via Unix Domain Socket `/var/run/docker.sock`.
- **Image & Volume Management**: Pull/remove image, inspeksi ukuran layer, manajemen volume & network Docker.
- **Docker Compose Stacks**: Editor YAML Compose langsung di WebUI dengan validasi dan deploy (`docker compose up -d`), restart, dan teardown stack.
- **CIS Docker Security Audit**: Pemeriksaan keamanan container (privileged mode, root user, exposed socket, capability berbahaya).

## Keamanan & Guardrails
- **Self-Protection Guard**: Mencegah penghentian atau penghapusan container yang menjalankan komponen kontrol vPanel sendiri.
- Tidak memerlukan expose Docker TCP port (`:2375`); seluruh komunikasi memakai Unix Domain Socket lokal.
