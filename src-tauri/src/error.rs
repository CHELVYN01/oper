#[derive(Debug, thiserror::Error)]
pub enum OperError {
    #[error("network: {0}")]
    Io(#[from] std::io::Error),
    #[error("mDNS: {0}")]
    Mdns(#[from] mdns_sd::Error),
    #[error("identity: {0}")]
    Identity(String),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[allow(dead_code)]
    #[error("protocol: {0}")]
    Protocol(String),
}
