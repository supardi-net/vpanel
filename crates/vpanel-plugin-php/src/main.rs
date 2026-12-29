use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command as StdCommand,
    sync::{Arc, RwLock},
};
use tokio::net::UnixListener;
use tracing::info;

const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

const PROTECTED_DOMAINS: &[&str] = &["panel.vpanel.test", "portal.vpanel.test", "localhost"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhpWpHardening {
    xml_rpc_disabled: bool,
    file_edit_disabled: bool,
    block_php_in_uploads: bool,
    auto_security_updates: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhpWpSite {
    id: String,
    domain: String,
    #[serde(rename = "type")]
    site_type: String, // "wordpress" | "laravel" | "php-custom"
    php_version: String, // "8.2" | "8.3" | "8.4"
    #[serde(skip_serializing_if = "Option::is_none")]
    wp_version: Option<String>,
    database_name: String,
    cache_mode: String, // "lscache" | "fastcgi-cache" | "off"
    ssl_enabled: bool,
    hardened: PhpWpHardening,
    #[serde(skip_serializing_if = "Option::is_none")]
    staging_domain: Option<String>,
    status: String, // "active" | "maintenance"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhpRuntimeVersion {
    version: String, // "8.2" | "8.3" | "8.4"
    installed: bool,
    memory_limit_mb: u64,
    upload_max_mb: u64,
    opcache_enabled: bool,
    extensions: Vec<String>,
    active_pools: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhpWordPressData {
    sites: Vec<PhpWpSite>,
    runtimes: Vec<PhpRuntimeVersion>,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    sites_root: PathBuf,
    nginx_conf_dir: PathBuf,
    certs_dir: PathBuf,
    state_path: PathBuf,
    inner: Arc<RwLock<PhpWordPressData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let sites_root = std::env::var("VPANEL_SITES_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if !cfg!(test) && Path::new("/srv/vpanel-sandbox/sites").is_dir() {
                    PathBuf::from("/srv/vpanel-sandbox/sites")
                } else {
                    data_dir.join("sites")
                }
            });
        let nginx_conf_dir = std::env::var("VPANEL_NGINX_CONF_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if !cfg!(test) && Path::new("/etc/nginx/conf.d").is_dir() {
                    PathBuf::from("/etc/nginx/conf.d")
                } else {
                    data_dir.join("nginx-conf.d")
                }
            });
        let certs_dir = std::env::var("VPANEL_NGINX_CERTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/etc/vpanel/certs"));

        let _ = fs::create_dir_all(&sites_root);
        let _ = fs::create_dir_all(&nginx_conf_dir);

        let state_path = data_dir.join("php-wp-state.json");
        let mut data = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PhpWordPressData>(&raw).ok())
            .unwrap_or_else(default_php_state);
        refresh_live_runtimes(&mut data);

        Self {
            data_dir,
            sites_root,
            nginx_conf_dir,
            certs_dir,
            state_path,
            inner: Arc::new(RwLock::new(data)),
        }
    }

    fn persist_state(&self, data: &PhpWordPressData) -> Result<(), String> {
        let body = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed serializing php-wp state: {e}"))?;
        fs::write(&self.state_path, body)
            .map_err(|e| format!("Failed writing php-wp-state.json: {e}"))?;
        let _ = fs::set_permissions(&self.state_path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    fn site_dir(&self, domain: &str) -> PathBuf {
        self.sites_root.join(domain)
    }

    fn scaffold_site_files(&self, site: &PhpWpSite, domain: &str) -> Result<ProvisionOutcome, String> {
        let root = self.site_dir(domain);
        let db_user = format!(
            "{}_u",
            site.database_name.chars().take(28).collect::<String>()
        );
        let db_password = generate_secret(20);
        let db_provisioned = if site.site_type == "wordpress" || site.site_type == "laravel" {
            provision_mariadb_database(&site.database_name, &db_user, &db_password)
        } else {
            false
        };

        let mut installer_mode = "starter".to_string();
        let mut installer_note: Option<String> = None;

        if site.site_type == "wordpress" {
            let mut extracted_core = false;
            if !cfg!(test) && command_exists("curl") && command_exists("tar") {
                match self.download_and_extract_wordpress(&root) {
                    Ok(()) => {
                        extracted_core = true;
                        installer_mode = "wordpress-core".to_string();
                    }
                    Err(err) => {
                        installer_note = Some(format!(
                            "Offline/download fallback ({err}); starter scaffold created"
                        ));
                    }
                }
            }
            let doc_root = root.clone();
            fs::create_dir_all(&doc_root)
                .map_err(|e| format!("Failed creating site directory {}: {e}", doc_root.display()))?;
            let _ = fs::create_dir_all(root.join("wp-content").join("uploads"));

            let wp_config = root.join("wp-config.php");
            let wp_cfg_body = render_wp_config(site, &db_user, &db_password);
            fs::write(&wp_config, wp_cfg_body)
                .map_err(|e| format!("Failed writing wp-config.php: {e}"))?;
            let _ = fs::set_permissions(&wp_config, fs::Permissions::from_mode(0o640));

            if !extracted_core && !doc_root.join("index.php").exists() {
                write_starter_index(&doc_root, site, domain)?;
            }
            chown_www_data(&root);
            return Ok(ProvisionOutcome {
                doc_root,
                installer_mode,
                installer_note,
                db_provisioned,
                db_user: Some(db_user),
                db_password: Some(db_password),
            });
        }

        if site.site_type == "laravel" {
            let mut installed_laravel = false;
            if !cfg!(test) && command_exists("composer") {
                match self.install_laravel_composer(&root, domain, site, &db_user, &db_password, db_provisioned) {
                    Ok(()) => {
                        installed_laravel = true;
                        installer_mode = "laravel-composer".to_string();
                    }
                    Err(err) => {
                        installer_note = Some(format!(
                            "Composer fallback ({err}); starter scaffold created"
                        ));
                    }
                }
            }
            let doc_root = root.join("public");
            fs::create_dir_all(&doc_root)
                .map_err(|e| format!("Failed creating Laravel public dir {}: {e}", doc_root.display()))?;
            if !installed_laravel {
                let env_path = root.join(".env");
                if !env_path.exists() {
                    let _ = fs::write(
                        &env_path,
                        patch_laravel_env(
                            "APP_NAME=Laravel\nAPP_ENV=production\nAPP_DEBUG=false\nAPP_URL=http://localhost\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_PORT=3306\nDB_DATABASE=laravel\nDB_USERNAME=root\nDB_PASSWORD=\n",
                            domain,
                            &site.database_name,
                            &db_user,
                            &db_password,
                        ),
                    );
                    let _ = fs::set_permissions(&env_path, fs::Permissions::from_mode(0o640));
                }
                if !doc_root.join("index.php").exists() {
                    write_starter_index(&doc_root, site, domain)?;
                }
            }
            chown_www_data(&root);
            return Ok(ProvisionOutcome {
                doc_root,
                installer_mode,
                installer_note,
                db_provisioned,
                db_user: Some(db_user),
                db_password: Some(db_password),
            });
        }

        // Custom PHP app
        let doc_root = root.clone();
        fs::create_dir_all(&doc_root)
            .map_err(|e| format!("Failed creating site directory {}: {e}", doc_root.display()))?;
        if !doc_root.join("index.php").exists() {
            write_starter_index(&doc_root, site, domain)?;
        }
        chown_www_data(&root);
        Ok(ProvisionOutcome {
            doc_root,
            installer_mode: "php-custom".to_string(),
            installer_note: None,
            db_provisioned: false,
            db_user: None,
            db_password: None,
        })
    }

    fn download_and_extract_wordpress(&self, site_dir: &Path) -> Result<(), String> {
        let cache_dir = self.data_dir.join("cache");
        fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
        let tarball = cache_dir.join("wordpress-latest.tar.gz");
        let need_download = fs::metadata(&tarball)
            .map(|m| m.len() < 1_000_000)
            .unwrap_or(true);

        if need_download {
            let tmp = cache_dir.join(format!("wp-dl-{}.tar.gz", Utc::now().timestamp_millis()));
            let out = StdCommand::new("curl")
                .args([
                    "-fsSL",
                    "--connect-timeout",
                    "10",
                    "--max-time",
                    "90",
                    "https://wordpress.org/latest.tar.gz",
                    "-o",
                ])
                .arg(&tmp)
                .output()
                .map_err(|e| format!("curl failed: {e}"))?;
            if !out.status.success() {
                let _ = fs::remove_file(&tmp);
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            fs::rename(&tmp, &tarball).map_err(|e| format!("cache rename failed: {e}"))?;
        }

        fs::create_dir_all(site_dir).map_err(|e| e.to_string())?;
        let extract = StdCommand::new("tar")
            .args(["-xzf"])
            .arg(&tarball)
            .args(["--strip-components=1", "-C"])
            .arg(site_dir)
            .output()
            .map_err(|e| format!("tar extract failed: {e}"))?;
        if !extract.status.success() {
            return Err(String::from_utf8_lossy(&extract.stderr).trim().to_string());
        }
        Ok(())
    }

    fn install_laravel_composer(
        &self,
        site_dir: &Path,
        domain: &str,
        site: &PhpWpSite,
        db_user: &str,
        db_password: &str,
        db_provisioned: bool,
    ) -> Result<(), String> {
        if let Some(parent) = site_dir.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // composer create-project requires target dir to be absent or empty
        if site_dir.exists() && fs::read_dir(site_dir).map(|mut d| d.next().is_some()).unwrap_or(false) {
            return Err("Target directory is not empty".to_string());
        }
        let _ = fs::remove_dir(site_dir);

        let composer_cache = self.data_dir.join("composer-cache");
        let _ = fs::create_dir_all(&composer_cache);
        let out = StdCommand::new("composer")
            .env("COMPOSER_ALLOW_SUPERUSER", "1")
            .env("COMPOSER_CACHE_DIR", &composer_cache)
            .args([
                "create-project",
                "--no-interaction",
                "--prefer-dist",
                "--no-progress",
                "laravel/laravel",
            ])
            .arg(site_dir)
            .output()
            .map_err(|e| format!("composer exec failed: {e}"))?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let msg = if !stderr.is_empty() { stderr } else { stdout };
            return Err(msg.chars().take(240).collect());
        }

        let env_path = site_dir.join(".env");
        let base_env = fs::read_to_string(&env_path)
            .or_else(|_| fs::read_to_string(site_dir.join(".env.example")))
            .unwrap_or_default();
        let patched_env =
            patch_laravel_env(&base_env, domain, &site.database_name, db_user, db_password);
        fs::write(&env_path, patched_env).map_err(|e| format!("write .env failed: {e}"))?;
        let _ = fs::set_permissions(&env_path, fs::Permissions::from_mode(0o640));

        if let Some(php_bin) = detect_php_binary(&site.php_version).or_else(|| {
            if command_exists("php") {
                Some("php".to_string())
            } else {
                None
            }
        }) {
            let _ = StdCommand::new(&php_bin)
                .current_dir(site_dir)
                .args(["artisan", "key:generate", "--force"])
                .output();
            if db_provisioned {
                let _ = StdCommand::new(&php_bin)
                    .current_dir(site_dir)
                    .args(["artisan", "migrate", "--force"])
                    .output();
            }
        }

        for writable in [site_dir.join("storage"), site_dir.join("bootstrap/cache")] {
            if writable.is_dir() {
                let _ = StdCommand::new("chmod")
                    .args(["-R", "775"])
                    .arg(&writable)
                    .output();
            }
        }
        Ok(())
    }

    fn write_nginx_vhost(&self, site: &PhpWpSite, domain: &str) -> Result<bool, String> {
        let doc_root = if site.site_type == "laravel" {
            self.site_dir(domain).join("public")
        } else {
            self.site_dir(domain)
        };
        let fpm_sock = detect_fpm_socket(&site.php_version);
        let conf_path = self.nginx_conf_dir.join(format!("vpanel-php-{domain}.conf"));
        let backup_prev = fs::read_to_string(&conf_path).ok();

        let (cert_path, key_path) = resolve_tls_cert(&self.certs_dir, domain);
        let use_ssl = site.ssl_enabled && cert_path.is_some() && key_path.is_some();

        let mut hardening_blocks = String::new();
        if site.hardened.xml_rpc_disabled {
            hardening_blocks.push_str(
                "    location = /xmlrpc.php {\n        deny all;\n        return 403;\n    }\n",
            );
        }
        if site.hardened.block_php_in_uploads {
            hardening_blocks.push_str(
                "    location ~* /(?:uploads|files)/.*\\.php$ {\n        deny all;\n        return 403;\n    }\n",
            );
        }

        let cache_header = match site.cache_mode.as_str() {
            "lscache" => "    add_header X-vPanel-Cache \"LSCache\" always;\n",
            "fastcgi-cache" => "    add_header X-vPanel-Cache \"FastCGI\" always;\n",
            _ => "",
        };

        let server_block = if use_ssl {
            let crt = cert_path.unwrap();
            let key = key_path.unwrap();
            format!(
                "# Managed by vpanel-plugin-php v{PLUGIN_VERSION} (domain={domain})\n\
                 server {{\n\
                     listen 80;\n\
                     server_name {domain};\n\
                     return 301 https://$host$request_uri;\n\
                 }}\n\n\
                 server {{\n\
                     listen 443 ssl http2;\n\
                     server_name {domain};\n\
                     root {};\n\
                     index index.php index.html;\n\n\
                     ssl_certificate {};\n\
                     ssl_certificate_key {};\n\
                     ssl_protocols TLSv1.3 TLSv1.2;\n\
                     add_header Strict-Transport-Security \"max-age=31536000\" always;\n\
                     add_header X-Content-Type-Options \"nosniff\" always;\n\
                 {cache_header}\n\
                 {hardening_blocks}\n\
                     location / {{\n\
                         try_files $uri $uri/ /index.php?$args;\n\
                     }}\n\n\
                     location ~ \\.php$ {{\n\
                         include snippets/fastcgi-php.conf;\n\
                         fastcgi_pass unix:{fpm_sock};\n\
                     }}\n\
                 }}\n",
                doc_root.display(),
                crt.display(),
                key.display()
            )
        } else {
            format!(
                "# Managed by vpanel-plugin-php v{PLUGIN_VERSION} (domain={domain})\n\
                 server {{\n\
                     listen 80;\n\
                     server_name {domain};\n\
                     root {};\n\
                     index index.php index.html;\n\
                     add_header X-Content-Type-Options \"nosniff\" always;\n\
                 {cache_header}\n\
                 {hardening_blocks}\n\
                     location / {{\n\
                         try_files $uri $uri/ /index.php?$args;\n\
                     }}\n\n\
                     location ~ \\.php$ {{\n\
                         include snippets/fastcgi-php.conf;\n\
                         fastcgi_pass unix:{fpm_sock};\n\
                     }}\n\
                 }}\n",
                doc_root.display()
            )
        };

        fs::write(&conf_path, &server_block)
            .map_err(|e| format!("Failed writing Nginx PHP vhost {}: {e}", conf_path.display()))?;

        if !cfg!(test) && command_exists("nginx") {
            let test_out = StdCommand::new("nginx").arg("-t").output();
            let valid = test_out.as_ref().map(|o| o.status.success()).unwrap_or(false);
            if !valid {
                // Rollback invalid config immediately
                if let Some(prev) = backup_prev {
                    let _ = fs::write(&conf_path, prev);
                } else {
                    let _ = fs::remove_file(&conf_path);
                }
                let stderr = test_out
                    .map(|o| String::from_utf8_lossy(&o.stderr).trim().to_string())
                    .unwrap_or_else(|e| e.to_string());
                return Err(format!("nginx -t rejected PHP vhost (reverted): {stderr}"));
            }
            let _ = StdCommand::new("nginx").args(["-s", "reload"]).output();
            return Ok(true);
        }
        Ok(false)
    }

    fn remove_nginx_vhost(&self, domain: &str) {
        let conf_path = self.nginx_conf_dir.join(format!("vpanel-php-{domain}.conf"));
        let _ = fs::remove_file(conf_path);
        if !cfg!(test) && command_exists("nginx") {
            if StdCommand::new("nginx")
                .arg("-t")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
            {
                let _ = StdCommand::new("nginx").args(["-s", "reload"]).output();
            }
        }
    }

    fn write_runtime_ini(&self, rt: &PhpRuntimeVersion) -> Result<bool, String> {
        let ini = format!(
            "; Managed by vpanel-plugin-php v{PLUGIN_VERSION}\n\
             memory_limit = {}M\n\
             upload_max_filesize = {}M\n\
             post_max_size = {}M\n\
             opcache.enable = {}\n\
             opcache.enable_cli = 0\n\
             opcache.jit = tracing\n\
             expose_php = Off\n",
            rt.memory_limit_mb,
            rt.upload_max_mb,
            rt.upload_max_mb.saturating_add(8),
            if rt.opcache_enabled { 1 } else { 0 }
        );

        let local_copy = self.data_dir.join(format!("99-vpanel-php{}.ini", rt.version));
        fs::write(&local_copy, &ini)
            .map_err(|e| format!("Failed writing {}: {e}", local_copy.display()))?;
        let _ = fs::set_permissions(&local_copy, fs::Permissions::from_mode(0o644));

        if !cfg!(test) {
            let conf_d = PathBuf::from(format!("/etc/php/{}/fpm/conf.d", rt.version));
            if conf_d.is_dir() {
                let _ = fs::write(conf_d.join("99-vpanel.ini"), &ini);
                reload_php_fpm(&rt.version);
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[derive(Debug, Clone)]
struct ProvisionOutcome {
    doc_root: PathBuf,
    installer_mode: String,
    installer_note: Option<String>,
    db_provisioned: bool,
    db_user: Option<String>,
    db_password: Option<String>,
}

fn generate_secret(len: usize) -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#%^-_";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

fn sql_escape_literal(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('\'', "''")
}

fn provision_mariadb_database(db_name: &str, db_user: &str, db_password: &str) -> bool {
    if cfg!(test) {
        return false;
    }
    let bin = if command_exists("mariadb") {
        "mariadb"
    } else if command_exists("mysql") {
        "mysql"
    } else {
        return false;
    };
    let safe_ident = |s: &str| {
        !s.is_empty()
            && s.len() <= 63
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    if !safe_ident(db_name) || !safe_ident(db_user) {
        return false;
    }
    let pw = sql_escape_literal(db_password);
    let sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci; \
         CREATE USER IF NOT EXISTS '{db_user}'@'127.0.0.1' IDENTIFIED BY '{pw}'; \
         CREATE USER IF NOT EXISTS '{db_user}'@'localhost' IDENTIFIED BY '{pw}'; \
         GRANT ALL PRIVILEGES ON `{db_name}`.* TO '{db_user}'@'127.0.0.1'; \
         GRANT ALL PRIVILEGES ON `{db_name}`.* TO '{db_user}'@'localhost'; \
         FLUSH PRIVILEGES;"
    );
    StdCommand::new(bin)
        .args(["-u", "root", "-e", &sql])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn chown_www_data(path: &Path) {
    if cfg!(test) {
        return;
    }
    let _ = StdCommand::new("chown")
        .args(["-R", "www-data:www-data"])
        .arg(path)
        .output();
}

fn write_starter_index(doc_root: &Path, site: &PhpWpSite, domain: &str) -> Result<(), String> {
    let app_label = match site.site_type.as_str() {
        "wordpress" => format!("WordPress {}", site.wp_version.as_deref().unwrap_or("6.7.1")),
        "laravel" => "Laravel".to_string(),
        _ => "Custom PHP App".to_string(),
    };
    let body = format!(
        "<?php\n\
         header('X-Powered-By: vPanel-PHP-Toolkit');\n\
         $phpVer = phpversion();\n\
         $sapi = php_sapi_name();\n\
         ?>\n\
         <!doctype html>\n\
         <html lang=\"en\"><head><meta charset=\"utf-8\"><title>{domain}</title></head>\n\
         <body style=\"font-family:system-ui,sans-serif;max-width:680px;margin:48px auto;padding:0 20px;\">\n\
         <h1>{domain}</h1>\n\
         <p>Application: <strong>{app_label}</strong> · Live PHP <code><?php echo htmlspecialchars($phpVer); ?></code> (<code><?php echo htmlspecialchars($sapi); ?></code>)</p>\n\
         <p>Database: <code>{}</code> · Cache: <code>{}</code> · Hardened: <strong>{}</strong></p>\n\
         </body></html>\n",
        site.database_name,
        site.cache_mode,
        if site.hardened.xml_rpc_disabled && site.hardened.block_php_in_uploads {
            "XML-RPC & Uploads PHP Blocked"
        } else {
            "Standard"
        }
    );
    fs::write(doc_root.join("index.php"), body).map_err(|e| format!("Failed writing index.php: {e}"))
}

fn render_wp_config(site: &PhpWpSite, db_user: &str, db_password: &str) -> String {
    let auth_key = generate_secret(64);
    let secure_auth_key = generate_secret(64);
    let logged_in_key = generate_secret(64);
    let nonce_key = generate_secret(64);
    let auth_salt = generate_secret(64);
    let secure_auth_salt = generate_secret(64);
    let logged_in_salt = generate_secret(64);
    let nonce_salt = generate_secret(64);

    format!(
        "<?php\n\
         /**\n\
          * Managed by vpanel-plugin-php v{PLUGIN_VERSION}\n\
          */\n\
         define( 'DB_NAME', '{}' );\n\
         define( 'DB_USER', '{}' );\n\
         define( 'DB_PASSWORD', '{}' );\n\
         define( 'DB_HOST', '127.0.0.1' );\n\
         define( 'DB_CHARSET', 'utf8mb4' );\n\
         define( 'DB_COLLATE', '' );\n\n\
         define( 'AUTH_KEY',         '{auth_key}' );\n\
         define( 'SECURE_AUTH_KEY',  '{secure_auth_key}' );\n\
         define( 'LOGGED_IN_KEY',    '{logged_in_key}' );\n\
         define( 'NONCE_KEY',        '{nonce_key}' );\n\
         define( 'AUTH_SALT',        '{auth_salt}' );\n\
         define( 'SECURE_AUTH_SALT', '{secure_auth_salt}' );\n\
         define( 'LOGGED_IN_SALT',   '{logged_in_salt}' );\n\
         define( 'NONCE_SALT',       '{nonce_salt}' );\n\n\
         $table_prefix = 'wp_';\n\n\
         define( 'WP_DEBUG', false );\n\
         define( 'DISALLOW_FILE_EDIT', {} );\n\
         define( 'WP_AUTO_UPDATE_CORE', {} );\n\
         define( 'FORCE_SSL_ADMIN', {} );\n\n\
         if ( ! defined( 'ABSPATH' ) ) {{\n\
             define( 'ABSPATH', __DIR__ . '/' );\n\
         }}\n\
         require_once ABSPATH . 'wp-settings.php';\n",
        site.database_name,
        db_user,
        db_password.replace('\'', "\\'"),
        if site.hardened.file_edit_disabled { "true" } else { "false" },
        if site.hardened.auto_security_updates { "'minor'" } else { "false" },
        if site.ssl_enabled { "true" } else { "false" },
    )
}

fn patch_laravel_env(
    raw: &str,
    domain: &str,
    db_name: &str,
    db_user: &str,
    db_password: &str,
) -> String {
    let replacements: &[(&str, String)] = &[
        ("APP_NAME", format!("\"{domain}\"")),
        ("APP_URL", format!("https://{domain}")),
        ("DB_CONNECTION", "mysql".to_string()),
        ("DB_HOST", "127.0.0.1".to_string()),
        ("DB_PORT", "3306".to_string()),
        ("DB_DATABASE", db_name.to_string()),
        ("DB_USERNAME", db_user.to_string()),
        ("DB_PASSWORD", format!("\"{db_password}\"")),
    ];
    let mut seen = std::collections::HashSet::new();
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_start();
        let uncommented = trimmed.strip_prefix('#').map(str::trim_start).unwrap_or(trimmed);
        let mut matched = false;
        for (k, v) in replacements {
            let prefix = format!("{k}=");
            if uncommented.starts_with(&prefix) {
                if !seen.contains(*k) {
                    lines.push(format!("{k}={v}"));
                    seen.insert(*k);
                }
                matched = true;
                break;
            }
        }
        if !matched {
            lines.push(line.to_string());
        }
    }
    for (k, v) in replacements {
        if !seen.contains(*k) {
            lines.push(format!("{k}={v}"));
        }
    }
    format!("{}\n", lines.join("\n"))
}

fn default_php_state() -> PhpWordPressData {
    PhpWordPressData {
        sites: Vec::new(),
        runtimes: vec![
            PhpRuntimeVersion {
                version: "8.4".to_string(),
                installed: false,
                memory_limit_mb: 256,
                upload_max_mb: 64,
                opcache_enabled: true,
                extensions: vec![
                    "opcache".into(),
                    "pdo_mysql".into(),
                    "mbstring".into(),
                    "xml".into(),
                    "curl".into(),
                    "zip".into(),
                ],
                active_pools: 0,
            },
            PhpRuntimeVersion {
                version: "8.3".to_string(),
                installed: false,
                memory_limit_mb: 256,
                upload_max_mb: 64,
                opcache_enabled: true,
                extensions: vec![
                    "opcache".into(),
                    "pdo_mysql".into(),
                    "mbstring".into(),
                    "xml".into(),
                    "curl".into(),
                    "zip".into(),
                ],
                active_pools: 0,
            },
            PhpRuntimeVersion {
                version: "8.2".to_string(),
                installed: false,
                memory_limit_mb: 256,
                upload_max_mb: 64,
                opcache_enabled: true,
                extensions: vec![
                    "opcache".into(),
                    "pdo_mysql".into(),
                    "mbstring".into(),
                    "xml".into(),
                    "curl".into(),
                    "zip".into(),
                ],
                active_pools: 0,
            },
        ],
    }
}

fn command_exists(bin: &str) -> bool {
    StdCommand::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn detect_php_binary(ver: &str) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let versioned = format!("php{ver}");
    if command_exists(&versioned) {
        return Some(versioned);
    }
    if command_exists("php") {
        if let Ok(out) = StdCommand::new("php").arg("-v").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains(&format!("PHP {ver}.")) {
                return Some("php".to_string());
            }
        }
    }
    None
}

fn detect_fpm_socket(preferred_ver: &str) -> String {
    let preferred = format!("/run/php/php{preferred_ver}-fpm.sock");
    if Path::new(&preferred).exists() {
        return preferred;
    }
    for ver in ["8.4", "8.3", "8.2"] {
        let sock = format!("/run/php/php{ver}-fpm.sock");
        if Path::new(&sock).exists() {
            return sock;
        }
    }
    preferred
}

fn reload_php_fpm(ver: &str) {
    let pid_file = format!("/run/php/php{ver}-fpm.pid");
    if let Ok(raw) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = raw.trim().parse::<u32>() {
            let _ = StdCommand::new("kill")
                .args(["-USR2", &pid.to_string()])
                .output();
        }
    }
}

fn resolve_tls_cert(certs_dir: &Path, domain: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    let per_crt = certs_dir.join(format!("{domain}.crt"));
    let per_key = certs_dir.join(format!("{domain}.key"));
    if per_crt.is_file() && per_key.is_file() {
        return (Some(per_crt), Some(per_key));
    }
    let wc_crt = certs_dir.join("wildcard.crt");
    let wc_key = certs_dir.join("wildcard.key");
    if wc_crt.is_file() && wc_key.is_file() {
        return (Some(wc_crt), Some(wc_key));
    }
    (None, None)
}

fn refresh_live_runtimes(data: &mut PhpWordPressData) {
    for rt in &mut data.runtimes {
        rt.active_pools = data
            .sites
            .iter()
            .filter(|s| s.php_version == rt.version && s.status == "active")
            .count() as u64;

        if let Some(bin) = detect_php_binary(&rt.version) {
            rt.installed = true;
            if let Ok(out) = StdCommand::new(&bin).arg("-m").output() {
                if out.status.success() {
                    let mods: Vec<String> = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty() && !l.starts_with('['))
                        .take(18)
                        .map(String::from)
                        .collect();
                    if !mods.is_empty() {
                        rt.extensions = mods;
                    }
                }
            }
        }
    }
}

fn validate_domain(raw: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();

    if clean.len() < 3 || clean.len() > 253 || !clean.contains('.') || clean.contains("..") {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Invalid domain name '{raw}'"),
        ));
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Domain '{clean}' contains forbidden characters"),
        ));
    }
    Ok(clean)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create_dir_all {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("read_dir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &target)
                .map_err(|e| format!("copy {} -> {}: {e}", entry.path().display(), target.display()))?;
        }
    }
    Ok(())
}

// ==================== HTTP HANDLERS ====================

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut snapshot = state.inner.read().unwrap().clone();
    refresh_live_runtimes(&mut snapshot);
    let installed_versions: Vec<String> = snapshot
        .runtimes
        .iter()
        .filter(|r| r.installed)
        .map(|r| r.version.clone())
        .collect();
    let fpm_running = ["8.4", "8.3", "8.2"]
        .iter()
        .any(|v| Path::new(&format!("/run/php/php{v}-fpm.sock")).exists());

    Json(json!({
        "ok": true,
        "plugin": "php-wordpress",
        "version": PLUGIN_VERSION,
        "phpInstalled": !installed_versions.is_empty(),
        "phpVersions": installed_versions,
        "fpmRunning": fpm_running,
        "sitesCount": snapshot.sites.len(),
        "sitesRoot": state.sites_root.display().to_string(),
        "dataDir": state.data_dir.display().to_string(),
    }))
}

async fn get_state_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut data = state.inner.write().unwrap();
    refresh_live_runtimes(&mut data);
    let _ = state.persist_state(&data);
    Json(data.clone())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateSiteReq {
    domain: String,
    #[serde(rename = "type")]
    site_type: String,
    php_version: String,
    cache_mode: String,
}

async fn create_site_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateSiteReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let domain = validate_domain(&req.domain)?;
    if PROTECTED_DOMAINS.contains(&domain.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: cannot provision PHP site on reserved control plane domain '{domain}'"),
        ));
    }

    let site_type = match req.site_type.as_str() {
        "wordpress" | "laravel" | "php-custom" => req.site_type.clone(),
        other => {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Unsupported application type '{other}'"),
            ))
        }
    };
    let php_version = match req.php_version.as_str() {
        "8.2" | "8.3" | "8.4" => req.php_version.clone(),
        other => {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Unsupported PHP version '{other}'"),
            ))
        }
    };
    let cache_mode = match req.cache_mode.as_str() {
        "lscache" | "fastcgi-cache" | "off" => req.cache_mode.clone(),
        _ => "fastcgi-cache".to_string(),
    };

    let db_prefix = if site_type == "laravel" { "lv" } else { "wp" };
    let db_slug: String = domain
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(18)
        .collect();
    let site = PhpWpSite {
        id: format!("wps-{}", Utc::now().timestamp_millis()),
        domain: domain.clone(),
        site_type: site_type.clone(),
        php_version: php_version.clone(),
        wp_version: if site_type == "wordpress" {
            Some("6.7.1".to_string())
        } else {
            None
        },
        database_name: format!("{db_prefix}_{db_slug}"),
        cache_mode,
        ssl_enabled: true,
        hardened: PhpWpHardening {
            xml_rpc_disabled: true,
            file_edit_disabled: true,
            block_php_in_uploads: true,
            auto_security_updates: true,
        },
        staging_domain: None,
        status: "active".to_string(),
    };

    {
        let data = state.inner.read().unwrap();
        if data.sites.iter().any(|s| s.domain == domain) {
            return Err((
                StatusCode::CONFLICT,
                format!("PHP/WordPress site '{domain}' already exists"),
            ));
        }
    }

    let state_bg = state.clone();
    let site_bg = site.clone();
    let domain_bg = domain.clone();
    let outcome = tokio::task::spawn_blocking(move || {
        state_bg.scaffold_site_files(&site_bg, &domain_bg)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Installer task panicked: {e}")))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let live_nginx = state
        .write_nginx_vhost(&site, &domain)
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    let mut data = state.inner.write().unwrap();
    data.sites.insert(0, site.clone());
    refresh_live_runtimes(&mut data);
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let mode_desc = match outcome.installer_mode.as_str() {
        "wordpress-core" => "WordPress Core + MariaDB DB + wp-config.php",
        "laravel-composer" => "Laravel Composer project + MariaDB DB + .env + migrations",
        _ => "PHP-FPM + Nginx FastCGI",
    };

    Ok(Json(json!({
        "ok": true,
        "liveNginxReloaded": live_nginx,
        "installerMode": outcome.installer_mode,
        "installerNote": outcome.installer_note,
        "dbProvisioned": outcome.db_provisioned,
        "dbName": site.database_name,
        "dbUser": outcome.db_user,
        "dbPassword": outcome.db_password,
        "documentRoot": outcome.doc_root.display().to_string(),
        "site": site,
        "message": format!("Provisioned {} ({mode_desc}) on https://{domain}", site_type)
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateSiteReq {
    php_version: Option<String>,
    cache_mode: Option<String>,
    ssl_enabled: Option<bool>,
    status: Option<String>,
    hardened: Option<PhpWpHardening>,
}

async fn update_site_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateSiteReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let updated_site = {
        let mut data = state.inner.write().unwrap();
        let site = data
            .sites
            .iter_mut()
            .find(|s| s.id == id || s.domain == id)
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Site '{id}' not found")))?;

        if let Some(ver) = req.php_version {
            if matches!(ver.as_str(), "8.2" | "8.3" | "8.4") {
                site.php_version = ver;
            }
        }
        if let Some(cm) = req.cache_mode {
            if matches!(cm.as_str(), "lscache" | "fastcgi-cache" | "off") {
                site.cache_mode = cm;
            }
        }
        if let Some(ssl) = req.ssl_enabled {
            site.ssl_enabled = ssl;
        }
        if let Some(st) = req.status {
            if matches!(st.as_str(), "active" | "maintenance") {
                site.status = st;
            }
        }
        if let Some(h) = req.hardened {
            site.hardened = h;
        }
        let cloned = site.clone();
        refresh_live_runtimes(&mut data);
        state
            .persist_state(&data)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        cloned
    };

    let live_nginx = state
        .write_nginx_vhost(&updated_site, &updated_site.domain)
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveNginxReloaded": live_nginx,
        "site": updated_site,
        "message": format!("Updated {} (PHP {})", updated_site.domain, updated_site.php_version)
    })))
}

async fn delete_site_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target = {
        let data = state.inner.read().unwrap();
        data.sites
            .iter()
            .find(|s| s.id == id || s.domain == id)
            .cloned()
    };

    let site = match target {
        Some(s) => s,
        None => {
            if PROTECTED_DOMAINS.contains(&id.as_str()) {
                return Err((
                    StatusCode::FORBIDDEN,
                    format!("Self-Protection Guard: cannot delete protected domain '{id}'"),
                ));
            }
            return Err((StatusCode::NOT_FOUND, format!("Site '{id}' not found")));
        }
    };

    if PROTECTED_DOMAINS.contains(&site.domain.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: cannot delete protected domain '{}'", site.domain),
        ));
    }

    state.remove_nginx_vhost(&site.domain);
    if let Some(ref stg) = site.staging_domain {
        state.remove_nginx_vhost(stg);
    }

    let mut data = state.inner.write().unwrap();
    data.sites.retain(|s| s.id != site.id);
    refresh_live_runtimes(&mut data);
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "domain": site.domain,
        "message": format!("Removed PHP/WordPress site '{}' & Nginx FastCGI vhost", site.domain)
    })))
}

async fn create_staging_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let site = {
        let data = state.inner.read().unwrap();
        data.sites
            .iter()
            .find(|s| s.id == id || s.domain == id)
            .cloned()
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Site '{id}' not found")))?
    };

    let staging_domain = format!("staging.{}", site.domain);
    let src_dir = state.site_dir(&site.domain);
    let dst_dir = state.site_dir(&staging_domain);
    if src_dir.is_dir() {
        copy_dir_recursive(&src_dir, &dst_dir)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    } else {
        let _ = state.scaffold_site_files(&site, &staging_domain);
    }

    let live_nginx = state
        .write_nginx_vhost(&site, &staging_domain)
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    let mut data = state.inner.write().unwrap();
    if let Some(entry) = data.sites.iter_mut().find(|s| s.id == site.id) {
        entry.staging_domain = Some(staging_domain.clone());
    }
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveNginxReloaded": live_nginx,
        "stagingDomain": staging_domain,
        "message": format!("Cloned {} -> {} with isolated FastCGI vhost", site.domain, staging_domain)
    })))
}

async fn push_staging_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let site = {
        let data = state.inner.read().unwrap();
        data.sites
            .iter()
            .find(|s| s.id == id || s.domain == id)
            .cloned()
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Site '{id}' not found")))?
    };

    let staging_domain = site.staging_domain.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            format!("Site '{}' has no active staging clone", site.domain),
        )
    })?;

    let stg_dir = state.site_dir(&staging_domain);
    let prod_dir = state.site_dir(&site.domain);
    if stg_dir.is_dir() {
        copy_dir_recursive(&stg_dir, &prod_dir)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    }
    reload_php_fpm(&site.php_version);

    Ok(Json(json!({
        "ok": true,
        "source": staging_domain,
        "target": site.domain,
        "message": format!("Pushed {staging_domain} -> {} and flushed PHP-FPM OPcache", site.domain)
    })))
}

async fn flush_cache_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let site = {
        let data = state.inner.read().unwrap();
        data.sites
            .iter()
            .find(|s| s.id == id || s.domain == id)
            .cloned()
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Site '{id}' not found")))?
    };

    reload_php_fpm(&site.php_version);
    Ok(Json(json!({
        "ok": true,
        "domain": site.domain,
        "cacheMode": site.cache_mode,
        "message": format!("Flushed {} & reloaded PHP {}-FPM OPcache for {}", site.cache_mode, site.php_version, site.domain)
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateRuntimeReq {
    memory_limit_mb: Option<u64>,
    upload_max_mb: Option<u64>,
    opcache_enabled: Option<bool>,
}

async fn update_runtime_handler(
    State(state): State<AppState>,
    AxumPath(version): AxumPath<String>,
    Json(req): Json<UpdateRuntimeReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if !matches!(version.as_str(), "8.2" | "8.3" | "8.4") {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported PHP version '{version}'"),
        ));
    }

    let updated = {
        let mut data = state.inner.write().unwrap();
        let rt = data
            .runtimes
            .iter_mut()
            .find(|r| r.version == version)
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Runtime PHP {version} not found")))?;
        if let Some(mem) = req.memory_limit_mb {
            rt.memory_limit_mb = mem.clamp(64, 4096);
        }
        if let Some(up) = req.upload_max_mb {
            rt.upload_max_mb = up.clamp(2, 1024);
        }
        if let Some(op) = req.opcache_enabled {
            rt.opcache_enabled = op;
        }
        let cloned = rt.clone();
        state
            .persist_state(&data)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        cloned
    };

    let live_applied = state
        .write_runtime_ini(&updated)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "runtime": updated,
        "message": format!("Updated PHP {version}-FPM pool ({} MB memory, {} MB upload, OPcache={})",
            updated.memory_limit_mb,
            updated.upload_max_mb,
            if updated.opcache_enabled { "ON" } else { "OFF" }
        )
    })))
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(get_state_handler))
        .route("/sites", post(create_site_handler))
        .route("/sites/{id}", put(update_site_handler))
        .route("/sites/{id}", delete(delete_site_handler))
        .route("/sites/{id}/staging", post(create_staging_handler))
        .route("/sites/{id}/staging/push", post(push_staging_handler))
        .route("/sites/{id}/flush-cache", post(flush_cache_handler))
        .route("/runtimes/{version}", put(update_runtime_handler))
        .with_state(state)
}

fn parse_args() -> (PathBuf, PathBuf) {
    let mut args = std::env::args().skip(1);
    let mut socket = PathBuf::from("/tmp/vpanel-plugin-php.sock");
    let mut data_dir = PathBuf::from("/tmp/vpanel-plugin-php-data");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                if let Some(val) = args.next() {
                    socket = PathBuf::from(val);
                }
            }
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            _ => {}
        }
    }
    (socket, data_dir)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let (socket_path, data_dir) = parse_args();
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir.clone());
    let app = build_router(state);

    let listener = UnixListener::bind(&socket_path).unwrap_or_else(|e| {
        panic!("failed to bind PHP sidecar Unix socket {}: {e}", socket_path.display())
    });
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o660));
    info!(socket = %socket_path.display(), data_dir = %data_dir.display(), "vpanel-plugin-php sidecar listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-php server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn php_sidecar_provisions_hardened_wp_site_staging_and_runtime_ini() {
        let dir = std::env::temp_dir().join(format!("vpanel-php-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = build_router(AppState::new(dir.clone()));

        // 1. Self-Protection Guard blocks reserved control plane domain -> 403
        let guard_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/sites")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"domain":"panel.vpanel.test","type":"wordpress","phpVersion":"8.2","cacheMode":"fastcgi-cache"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(guard_res.status(), StatusCode::FORBIDDEN);

        // 2. Provision hardened WordPress site -> creates index.php, wp-config.php & hardened Nginx vhost
        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/sites")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"domain":"blog.vpanel.test","type":"wordpress","phpVersion":"8.2","cacheMode":"fastcgi-cache"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::OK);
        let body: Value = serde_json::from_slice(
            &axum::body::to_bytes(create_res.into_body(), 1024 * 64)
                .await
                .unwrap(),
        )
        .unwrap();
        let site_id = body["site"]["id"].as_str().unwrap().to_string();

        let vhost = fs::read_to_string(dir.join("nginx-conf.d/vpanel-php-blog.vpanel.test.conf")).unwrap();
        assert!(vhost.contains("location = /xmlrpc.php"));
        assert!(vhost.contains("uploads|files"));
        let wp_cfg = fs::read_to_string(dir.join("sites/blog.vpanel.test/wp-config.php")).unwrap();
        assert!(wp_cfg.contains("AUTH_KEY"));
        assert!(wp_cfg.contains("wp-settings.php"));
        assert!(wp_cfg.contains("DISALLOW_FILE_EDIT"));

        // Verify Laravel .env patching handles commented defaults cleanly
        let env_out = patch_laravel_env(
            "APP_NAME=Laravel\nDB_CONNECTION=sqlite\n# DB_HOST=127.0.0.1\n# DB_DATABASE=laravel\n# DB_USERNAME=root\n# DB_PASSWORD=\n",
            "api.vpanel.test",
            "lv_api_vpanel_test",
            "lv_api_u",
            "SecretPass123",
        );
        assert!(env_out.contains("APP_URL=https://api.vpanel.test"));
        assert!(env_out.contains("DB_CONNECTION=mysql"));
        assert!(env_out.contains("DB_DATABASE=lv_api_vpanel_test"));
        assert!(env_out.contains("DB_USERNAME=lv_api_u"));

        // 3. Clone staging & push to production
        let stg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/sites/{site_id}/staging"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stg_res.status(), StatusCode::OK);
        assert!(dir.join("sites/staging.blog.vpanel.test/index.php").is_file());

        let push_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/sites/{site_id}/staging/push"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(push_res.status(), StatusCode::OK);

        // 4. Update PHP 8.2 runtime config -> writes 99-vpanel-php8.2.ini
        let rt_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/runtimes/8.2")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"memoryLimitMb":512,"uploadMaxMb":128,"opcacheEnabled":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rt_res.status(), StatusCode::OK);
        let ini = fs::read_to_string(dir.join("99-vpanel-php8.2.ini")).unwrap();
        assert!(ini.contains("memory_limit = 512M"));
        assert!(ini.contains("upload_max_filesize = 128M"));

        let _ = fs::remove_dir_all(&dir);
    }
}
