
pub mod config;
pub mod gemini;

pub use config::ProviderConfig;

/// Memilih provider AI berdasarkan nama.
pub async fn generate(
    provider: &str,
    prompt: &str,
    config: &ProviderConfig,
) -> worker::Result<String> {
    match provider {
        "gemini" => {
            gemini::generate(
                prompt,
                &config.api_key,
                &config.model,
            )
            .await
        }

        _ => Err(worker::Error::RustError(
            format!("Provider '{}' belum didukung", provider)
        )),
    }
}

