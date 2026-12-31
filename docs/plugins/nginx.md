# Nginx Reverse Proxy & SSL (`nginx-proxy`)

- **Crate**: `crates/vpanel-plugin-nginx`
- **Plugin ID**: `nginx-proxy`
- **WebUI Route**: `/plugins/nginx-proxy`
- **Layanan OS**: `nginx`, `certbot`

## Kelengkapan Fitur
- **Virtual Host Manager**: Membuat, mengedit, menonaktifkan, dan menghapus vhost reverse proxy, static site, maupun FastCGI dengan validasi `nginx -t` otomatis sebelum reload.
- **Auto-Discovery Vhost Sistem**: Mendeteksi vhost sistem read-only (`panel.*`, `portal.*`) beserta sertifikat Let's Encrypt-nya tanpa risiko tertimpa atau terhapus.
- **SSL / TLS & ACME Engine**:
  - Inspeksi X.509 real-time (RFC 6125 SAN matching, issuer, tanggal kadaluarsa).
  - Penerbitan sertifikat Let's Encrypt via **HTTP-01 Webroot** (`/var/www/vpanel-acme`) maupun **Cloudflare DNS-01** (token tersimpan `chmod 0600`).
  - Scheduler auto-renew latar belakang + opsi reload Postfix & Dovecot pasca-pembaruan.
- **Security & Performance**: Enforced TLS 1.3, HSTS, header keamanan, Basic Auth (`htpasswd`), Custom Redirects (301/302), dan WAF rules dasar.
- **Guard Debian 13**: Otomatis menghindari duplikasi direktif global (`server_tokens`, `client_max_body_size`) yang sudah didefinisikan di `/etc/nginx/nginx.conf`.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --nginx
```
