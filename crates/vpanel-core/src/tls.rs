use std::fs;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoConnBuilder;
use hyper_util::service::TowerToHyperService;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs1KeyDer, PrivatePkcs8KeyDer, PrivateSec1KeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tracing::{info, warn};

/// Optional Native TLS / mTLS server configuration loaded from environment variables:
/// - `VPANEL_TLS_CERT`: path to PEM certificate chain
/// - `VPANEL_TLS_KEY`: path to PEM private key (PKCS#8, PKCS#1 RSA, or SEC1 EC)
/// - `VPANEL_TLS_CLIENT_CA`: optional path to PEM Client CA certificate — when set,
///   enforces **mutual TLS (mTLS)** rejecting any client without a valid signed certificate!
#[derive(Debug, Clone)]
pub struct TlsServerConfigPaths {
    pub cert_path: String,
    pub key_path: String,
    pub client_ca_path: Option<String>,
}

impl TlsServerConfigPaths {
    pub fn from_env() -> Option<Self> {
        let cert = std::env::var("VPANEL_TLS_CERT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let key = std::env::var("VPANEL_TLS_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let client_ca = std::env::var("VPANEL_TLS_CLIENT_CA")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Some(Self {
            cert_path: cert,
            key_path: key,
            client_ca_path: client_ca,
        })
    }
}

fn parse_pem_blocks(pem: &str) -> Vec<(String, Vec<u8>)> {
    let mut blocks = Vec::new();
    let mut current_label: Option<String> = None;
    let mut b64 = String::new();
    for line in pem.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("-----BEGIN ") {
            if let Some(label) = rest.strip_suffix("-----") {
                current_label = Some(label.to_string());
                b64.clear();
            }
        } else if trimmed.starts_with("-----END ") {
            if let Some(label) = current_label.take() {
                if let Ok(der) = BASE64.decode(b64.as_bytes()) {
                    blocks.push((label, der));
                }
            }
            b64.clear();
        } else if current_label.is_some() {
            b64.push_str(trimmed);
        }
    }
    blocks
}

pub fn load_certs_from_pem(path: &Path) -> Result<Vec<CertificateDer<'static>>, String> {
    let pem = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading TLS cert {}: {e}", path.display()))?;
    let certs: Vec<CertificateDer<'static>> = parse_pem_blocks(&pem)
        .into_iter()
        .filter(|(label, _)| label == "CERTIFICATE")
        .map(|(_, der)| CertificateDer::from(der))
        .collect();
    if certs.is_empty() {
        return Err(format!("No CERTIFICATE blocks found in {}", path.display()));
    }
    Ok(certs)
}

pub fn load_private_key_from_pem(path: &Path) -> Result<PrivateKeyDer<'static>, String> {
    let pem = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading TLS key {}: {e}", path.display()))?;
    for (label, der) in parse_pem_blocks(&pem) {
        match label.as_str() {
            "PRIVATE KEY" => return Ok(PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(der))),
            "RSA PRIVATE KEY" => return Ok(PrivateKeyDer::Pkcs1(PrivatePkcs1KeyDer::from(der))),
            "EC PRIVATE KEY" => return Ok(PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(der))),
            _ => {}
        }
    }
    Err(format!(
        "No supported PRIVATE KEY block found in {}",
        path.display()
    ))
}

pub fn build_rustls_server_config(cfg: &TlsServerConfigPaths) -> Result<Arc<ServerConfig>, String> {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let certs = load_certs_from_pem(Path::new(&cfg.cert_path))?;
    let key = load_private_key_from_pem(Path::new(&cfg.key_path))?;

    let builder = if let Some(ref ca_path) = cfg.client_ca_path {
        let ca_certs = load_certs_from_pem(Path::new(ca_path))?;
        let mut root_store = RootCertStore::empty();
        for cert in ca_certs {
            root_store
                .add(cert)
                .map_err(|e| format!("Failed adding client CA cert: {e}"))?;
        }
        let verifier =
            WebPkiClientVerifier::builder_with_provider(Arc::new(root_store), provider.clone())
                .build()
                .map_err(|e| format!("Failed building mTLS client verifier: {e}"))?;
        ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("TLS protocol error: {e}"))?
            .with_client_cert_verifier(verifier)
    } else {
        ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("TLS protocol error: {e}"))?
            .with_no_client_auth()
    };

    let mut server_cfg = builder
        .with_single_cert(certs, key)
        .map_err(|e| format!("Invalid TLS cert/key pair: {e}"))?;
    server_cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(server_cfg))
}

/// Serves an Axum `Router` over native `rustls` TLS (with optional mutual TLS client verification).
pub async fn serve_axum_with_rustls(
    listener: TcpListener,
    app: Router,
    tls_paths: &TlsServerConfigPaths,
) -> Result<(), String> {
    let server_cfg = build_rustls_server_config(tls_paths)?;
    let acceptor = TlsAcceptor::from(server_cfg);
    info!(
        cert = %tls_paths.cert_path,
        mtls_client_ca = ?tls_paths.client_ca_path,
        "Native rustls TLS/mTLS listener active"
    );

    loop {
        let (stream, peer) = tokio::select! {
            res = listener.accept() => match res {
                Ok(pair) => pair,
                Err(e) => {
                    warn!("TLS accept error: {e}");
                    continue;
                }
            },
            _ = tokio::signal::ctrl_c() => {
                info!("received Ctrl+C, shutting down native TLS listener...");
                break;
            }
        };

        let acceptor = acceptor.clone();
        let router = app.clone();
        tokio::spawn(async move {
            match acceptor.accept(stream).await {
                Ok(tls_stream) => {
                    let io = TokioIo::new(tls_stream);
                    let svc = TowerToHyperService::new(router);
                    if let Err(err) = AutoConnBuilder::new(TokioExecutor::new())
                        .serve_connection_with_upgrades(io, svc)
                        .await
                    {
                        warn!(%peer, "TLS HTTP connection error: {err}");
                    }
                }
                Err(err) => {
                    warn!(%peer, "TLS/mTLS handshake rejected: {err}");
                }
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pem_parser_extracts_blocks_cleanly() {
        let sample = "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";
        let blocks = parse_pem_blocks(sample);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].0, "CERTIFICATE");
        assert_eq!(blocks[0].1, vec![1, 2, 3]);
    }
}
