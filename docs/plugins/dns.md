# Authoritative DNS Server — BIND9 (`powerdns`)

- **Crate**: `crates/vpanel-plugin-dns`
- **Plugin ID**: `powerdns`
- **WebUI Route**: `/plugins/powerdns`
- **Layanan OS**: `named` / `bind9` (port `53/tcp`, `53/udp`)

## Kelengkapan Fitur
- **Authoritative Zone Manager**: Membuat dan mengelola DNS zones lengkap dengan SOA serial auto-increment, NS glue (`ns1`/`ns2`), dan dukungan penuh record `A`, `AAAA`, `CNAME`, `MX`, `TXT`, `SRV`, `CAA`, `NS`, dan `PTR`.
- **Validasi & Live Reload**: Memvalidasi setiap perubahan dengan `named-checkzone` sebelum reload lewat `rndc reload` / `systemctl reload named`.
- **BIND Zone Importer (RFC 1035)**: Mengimpor file `.txt` / `.zone` (dari Cloudflare, cPanel, Route53, dll.) via upload atau paste langsung dengan live preview parser (multi-line TXT, `$TTL`, `$ORIGIN`) dan auto-skip duplikat.
- **DNSSEC & Live `dig`**: Penandatanganan DNSSEC zone dan pengujian resolusi langsung dari panel.
- **Integrasi Mail Server**: Otomatis terdeteksi oleh plugin Mail Server Suite untuk 1-klik **Auto-Sync** record MX, SPF, DKIM, DMARC, SRV, Autoconfig, dan CalDAV/CardDAV.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --dns
```
