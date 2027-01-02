
use serde_json::{json, Value};
use wasm_bindgen::JsValue;
use worker::*;

/// Mengirim prompt ke Gemini dan mengembalikan teks jawabannya.
pub async fn generate(
    prompt: &str,
    api_key: &str,
    model: &str,
) -> Result<String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model,
        api_key
    );
  
    let payload = json!({
        "contents": [{
            "parts": [{ "text": prompt }]
        }]
    });

    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&payload.to_string())));

    let request = Request::new_with_init(&url, &init)?;
    let mut response = Fetch::Request(request).send().await?;

    let status = response.status_code();
    let body = response.text().await.unwrap_or_default();

    if status >= 400 {
        return Err(Error::RustError(format!(
            "Gemini API gagal: status={}, model={}, response={}",
            status, model, body
        )));
    }

    let parsed: Value = serde_json::from_str(&body)
        .map_err(|_| Error::RustError("Respons Gemini bukan JSON valid".into()))?;

    let reply = parsed["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("");

    if reply.is_empty() {
        return Err(Error::RustError(
            "Gemini tidak mengembalikan teks jawaban".into()
        ));
    }

    Ok(reply.to_string())
}
