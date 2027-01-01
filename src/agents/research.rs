
use crate::providers::{self, ProviderConfig};
use serde_json::{json, Value};
use worker::Result;

/// Menjalankan Research Agent.
pub async fn run(
    task: &str,
    provider: &str,
    config: &ProviderConfig,
) -> Result<Value> {
    let system_prompt = r#"
You are ELCICA Research Agent.

Your responsibility:
1. Understand the user's research task.
2. Identify important information.
3. Separate findings from assumptions.
4. Identify information that is still unknown.
5. Never invent facts or pretend to have performed external research.

Return ONLY valid JSON using this structure:
{
  "agent": "research",
  "findings": [],
  "assumptions": [],
  "unknowns": [],
  "conclusion": ""
}

Write the report in the same language as the user's task.
"#;

    let prompt = format!(
        "{}\n\nResearch task:\n{}",
        system_prompt,
        task
    );

    let response = providers::generate(
        provider,
        &prompt,
        config,
    ).await?;

    let report: Value = serde_json::from_str(&response)
        .map_err(|_| worker::Error::RustError(
            "Research Agent menghasilkan JSON tidak valid".into()
        ))?;

    if report["agent"].as_str() != Some("research") {
        return Err(worker::Error::RustError(
            "Format laporan Research Agent tidak sesuai".into()
        ));
    }

    Ok(json!({
        "agent": "research",
        "status": "completed",
        "report": report
    }))
}
