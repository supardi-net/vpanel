# Mail Server Suite (`mail-suite`)

- **Crate**: `crates/vpanel-plugin-mail`
- **Plugin ID**: `mail-suite`
- **WebUI Route**: `/plugins/mail-suite` & Standalone Zero-Trust Webmail `/webmail`
- **Layanan OS**: `postfix` (`:25`, `:465`, `:587`), `dovecot` (`:993`, localhost `:143`), `opendkim` (`:8891`), opsional `radicale` (`:5232` CalDAV/CardDAV) & `rspamd` (`:11332`)

## Kelengkapan Fitur
- **Multi-Domain Virtual Mail Hosting**: Mendukung banyak domain dalam 1 VPS dengan direktori Maildir terisolasi (`maildirs/<domain>/<user>/Maildir`), alias, catch-all, kuota per mailbox, dan penangguhan akun.
- **Deliverability Audit 10/10**:
  - Otomatis menghasilkan key **OpenDKIM RSA 2048/4096-bit** per domain + rotasi key.
  - Verifikasi DNS instan (`MX`, `SPF`, `DKIM`, `DMARC`) yang mengecek BIND lokal (`@127.0.0.1`) sebelum fallback ke resolver publik.
  - **Submission Header Privacy (`subcleanup`)**: Menghapus `User-Agent`, `X-Mailer`, `X-Originating-IP` & menganonimkan IP rumah pada header `Received:` untuk mencegah penalti Spamhaus `RCVD_IN_PBL`.
  - **SPF HELO (`mail.<domain> -> v=spf1 a -all`)**, **MTA-STS (RFC 8461)**, dan **TLS-RPT (RFC 8460)**.
- **Auto-Sync DNS & Multi-Domain Client Auto-Discovery**:
  - Terintegrasi 1-klik dengan plugin **DNS (BIND9)** + **Export Cloudflare / BIND (`.txt`)** terpisah jelas antara **Required for 10/10** dan **Optional**.
  - **RFC 6186 SRV** (`_imaps._tcp`, `_submissions._tcp`, `_submission._tcp`) + **Wildcard Mozilla/Hyperbox Autoconfig XML** (`http://autoconfig.<any-domain>/mail/config-v1.1.xml`) yang otomatis mengarahkan klien (Hyperbox, Thunderbird, Apple Mail, K-9) ke Primary Mail Hostname ber-TLS Let's Encrypt tanpa warning sertifikat.
- **Enterprise CalDAV & CardDAV (`--caldav`)**:
  - Server kalender & kontak berbasis **Radicale** (`https://mail.<domain>/dav/`) yang berbagi autentikasi Argon2id langsung ke Dovecot lokal (`127.0.0.1:143`) — nol duplikasi password, lengkap dengan **RFC 6764 SRV & TXT** (`_caldavs._tcp`, `_carddavs._tcp`).
- **Sieve Filters & Out-of-Office**: Aturan filter otomatis dan auto-responder liburan per mailbox.
- **Zero-Trust Standalone Webmail (`/webmail`)**: Akses webmail terpisah dari cookie admin/portal, dilengkapi enkripsi zero-access, lampiran, pencarian, dan TOTP opsional.

## Keamanan & Guardrails
- Dovecot cleartext IMAP (`:143`) dikunci hanya ke `127.0.0.1` (khusus Webmail & Radicale); akses publik wajib IMAPS `:993` TLS.
- Postfix `disable_vrfy_command = yes`, `smtpd_helo_required = yes`, `smtpd_tls_auth_only = yes`, serta auto-jail **Fail2Ban** (`postfix-sasl`, `dovecot`).
- Dukungan penuh **Dovecot 2.3 (Debian 12/Ubuntu)** dan **Dovecot 2.4 (Debian 13)** dengan RAM auth cache (`10M`).

## Instalasi Stack OS
```bash
# Mail Server + Let's Encrypt TLS + Fail2Ban + CalDAV/CardDAV
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --fail2ban --mail --caldav --mail-domain vpanel.dev --email contact@vpanel.dev
```
