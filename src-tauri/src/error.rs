#[derive(Debug, thiserror::Error)]
pub enum OperError {
    #[error("jaringan: {0}")]
    Io(#[from] std::io::Error),
    #[error("mDNS: {0}")]
    Mdns(#[from] mdns_sd::Error),
    #[allow(dead_code)]
    #[error("protokol: {0}")]
    Protocol(String),
}
