use askama::Template;
use serde_json::{json, Value};
use wasm_bindgen::JsValue;
use worker::*;

mod providers;
mod agents;

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    title: &'static str,
}

fn with_cors(mut res: Response) -> Result<Response> {
    let headers = res.headers_mut();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
    headers.set("Access-Control-Allow-Headers", "Content-Type")?;
    Ok(res)
}

fn json_cors(value: &Value, status: u16) -> Result<Response> {
    let res = Response::from_json(value)?.with_status(status);
    with_cors(res)
}

async fn handle_ai(mut req: Request, env: &Env) -> Result<Response> {
    let raw_body = req.text().await.unwrap_or_default();
    let input: Value = match serde_json::from_str(&raw_body) {
        Ok(v) => v,
        Err(_) => {
            return json_cors(
                &json!({ "ok": false, "error": "Body harus JSON valid, contoh: {\"prompt\":\"Halo\"}" }),
                400,
            );
        }
    };

    let prompt = input["prompt"].as_str().unwrap_or("").trim();
    if prompt.is_empty() {
        return json_cors(
            &json!({ "ok": false, "error": "Field 'prompt' tidak boleh kosong." }),
            400,
        );
    }

    // Prioritas: input BYOK dari user (jika dikirim) -> fallback ke Cloudflare Secrets
    let provider = input["provider"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_lowercase())
        .or_else(|| env.secret("AI_PROVIDER").ok().map(|s| s.to_string().to_lowercase()))
        .unwrap_or_else(|| "gemini".to_string());

        let api_key = if let Some(key) = input["api_key"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    {
        key.to_string()
    } else {
        match env.secret("AI_API_KEY") {
            Ok(secret) => secret.to_string(),
            Err(err) => {
                return json_cors(
                    &json!({
                        "ok": false,
                        "error": "Gagal membaca binding AI_API_KEY",
                        "debug": format!("{:?}", err)
                    }),
                    500,
                );
            }
        }
    };
    if api_key.is_empty() {
        return json_cors(
            &json!({
                "ok": false,
                "error": "Binding AI_API_KEY berhasil dibaca, tetapi nilainya kosong."
            }),
            500,
        );
    }

    let model = input["model"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .or_else(|| env.secret("AI_MODEL").ok().map(|s| s.to_string()))
        .unwrap_or_else(|| match provider.as_str() {
            "deepseek" => "deepseek-chat".to_string(),
            "claude" => "claude-3-5-sonnet-latest".to_string(),
            _ => "gemini-3.5-flash-lite".to_string(),
        });
    let model = match model.as_str() {
        "gemini-2.5-flash" | "gemini-2.5-flash-lite" => "gemini-3.5-flash-lite".to_string(),
        _ => model,
    };

    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;

    let (target_url, payload) = match provider.as_str() {
        "gemini" => (
            format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
                model, api_key
            ),
            json!({
                "contents": [{ "parts": [{ "text": prompt }] }]
            }),
        ),
        "deepseek" => {
            headers.set("Authorization", &format!("Bearer {}", api_key))?;
            (
                "https://api.deepseek.com/chat/completions".to_string(),
                json!({
                    "model": model,
                    "messages": [{ "role": "user", "content": prompt }]
                }),
            )
        }
        "claude" => {
            headers.set("x-api-key", &api_key)?;
            headers.set("anthropic-version", "2023-06-01")?;
            (
                "https://api.anthropic.com/v1/messages".to_string(),
                json!({
                    "model": model,
                    "max_tokens": 1024,
                    "messages": [{ "role": "user", "content": prompt }]
                }),
            )
        }
        _ => {
            return json_cors(
                &json!({ "ok": false, "error": "Provider tidak didukung. Gunakan: gemini, deepseek, atau claude." }),
                400,
            );
        }
    };

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&payload.to_string())));

    let upstream_req = Request::new_with_init(&target_url, &init)?;
    let mut upstream_res = Fetch::Request(upstream_req).send().await?;
    let status = upstream_res.status_code();
    let res_text = upstream_res.text().await.unwrap_or_default();
    let parsed: Value = serde_json::from_str(&res_text).unwrap_or(Value::Null);

    if status >= 400 {
        return json_cors(
            &json!({
                "ok": false,
                "provider": provider,
                "model": model,
                "status": status,
                "error": parsed
            }),
            status,
        );
    }

    let reply = match provider.as_str() {
        "gemini" => parsed["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .unwrap_or(""),
        "deepseek" => parsed["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or(""),
        "claude" => parsed["content"][0]["text"].as_str().unwrap_or(""),
        _ => "",
    };

    json_cors(
        &json!({
            "ok": true,
            "provider": provider,
            "model": model,
            "reply": reply
        }),
        200,
    )
}



async fn handle_agent(mut req: Request, env: &Env) -> Result<Response> {
    let raw_body = req.text().await.unwrap_or_default();

    let input: Value = match serde_json::from_str(&raw_body) {
        Ok(v) => v,
        Err(_) => {
            return json_cors(
                &json!({ "ok": false, "error": "Body harus JSON valid." }),
                400,
            );
        }
    };

    let task = input["task"].as_str().unwrap_or("").trim();

    if task.is_empty() {
        return json_cors(
            &json!({ "ok": false, "error": "Field task tidak boleh kosong." }),
            400,
        );
    }

    let provider = env.secret("AI_PROVIDER")
        .ok()
        .map(|s| s.to_string().trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "gemini".to_string());

if provider != "gemini" {
    return json_cors(
        &json!({
            "ok": false,
            "error": format!(
    "Agent hanya mendukung Gemini. Provider terdeteksi: '{}'",
    provider
)
        }),
        400,
    );
}
    let api_key = match env.secret("AI_API_KEY") {
        Ok(secret) => secret.to_string(),
        Err(_) => {
            return json_cors(
                &json!({ "ok": false, "error": "Konfigurasi AI_API_KEY tidak tersedia." }),
                500,
            );
        }
    };

    let model = env.secret("AI_MODEL")
        .ok()
        .map(|s| s.to_string().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "gemini-3.5-flash-lite".to_string());

    let config = providers::ProviderConfig {
        api_key,
        model,
    };

    match agents::research::run(task, &provider, &config).await {
        Ok(report) => json_cors(
            &json!({
                "ok": true,
                "result": report
            }),
            200,
        ),
        Err(err) => json_cors(
            &json!({
                "ok": false,
                "error": err.to_string()
            }),
            502,
        ),
    }
}

#[event(fetch)]
pub async fn main(
    req: Request,
    env: Env,
    _ctx: worker::Context,
) -> Result<Response> {
    let url = req.url()?;

    match (req.method(), url.path()) {
        (Method::Get, "/health") => Response::from_json(&json!({
            "app": "elcica",
            "status": "ok",
            "version": "0.1.0"
        })),

        // Halaman admin sekarang dilayani auth.elcica.xyz.
        (Method::Get, "/admin") => {
            let mut res = Response::empty()?;
            res.headers_mut()
                .set("Location", "https://auth.elcica.xyz/login")?;
            Ok(res.with_status(302))
        }

        // Preflight CORS untuk request dari 4fr1.github.io
        (Method::Options, "/api/ai") => with_cors(Response::empty()?.with_status(204)),

        // Endpoint BYOK AI Company
        (Method::Post, "/api/ai") => handle_ai(req, &env).await,

(Method::Options, "/api/agent") =>
    with_cors(Response::empty()?.with_status(204)),

(Method::Post, "/api/agent") =>
    handle_agent(req, &env).await,

        _ => {
            let page = IndexTemplate {
                title: "ELCICA",
            };

            match page.render() {
                Ok(html) => Response::from_html(html),
                Err(_err) => Response::error("Internal Server Error", 500),
            }
        }
    }
}
