#[derive(Debug, thiserror::Error)]
pub enum OperError {
    #[error("jaringan: {0}")]
    Io(#[from] std::io::Error),
    #[error("mDNS: {0}")]
    Mdns(#[from] mdns_sd::Error),
    #[error("identitas: {0}")]
    Identity(String),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[allow(dead_code)]
    #[error("protokol: {0}")]
    Protocol(String),
}
