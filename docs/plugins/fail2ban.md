# Fail2Ban Intrusion Shield (`fail2ban-shield`)

- **Crate**: `crates/vpanel-plugin-fail2ban`
- **Plugin ID**: `fail2ban-shield`
- **WebUI Route**: `/plugins/fail2ban-shield`
- **Layanan OS**: `fail2ban` (`fail2ban-client`)

## Kelengkapan Fitur
- **Live Jail Monitor**: Melihat seluruh jail aktif (`sshd`, `postfix-sasl`, `dovecot`, `nginx-*`), total percobaan gagal, dan jumlah IP yang sedang diblokir.
- **Manual Ban & Unban**: Memblokir atau mencabut blokir IP secara real-time langsung melalui `fail2ban-client`.
- **Allowlist (`ignoreip`) Manager**: Menambahkan IP kantor, VPN, atau admin ke daftar putih agar tidak pernah terblokir.

## Keamanan & Guardrails
- **Loopback & Self-Lockout Guard**: Menolak pemblokiran `127.0.0.1`, `::1`, dan IP loopback agar panel/daemon internal tidak pernah mengunci dirinya sendiri.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --fail2ban
```
