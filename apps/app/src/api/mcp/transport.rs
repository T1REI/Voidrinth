use std::collections::BTreeMap;
use std::convert::Infallible;
use std::future::poll_fn;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, ensure};
use hyper::body::{Body, Incoming};
use hyper::{Method, Request, Response, StatusCode, header};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use tauri::{AppHandle, Runtime};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::{Service, Tool, tools};

const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];
const MAX_BODY: usize = 32 * 1024;

pub(super) fn serve<R: Runtime>(
    listener: TcpListener,
    app: AppHandle<R>,
    service: Arc<Service>,
) -> CancellationToken {
    let stop = CancellationToken::new();
    let lifetime = stop.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(address) = listener.local_addr() else {
            return;
        };
        let host = Arc::new(address.to_string());
        let connections = Arc::new(Semaphore::new(16));
        loop {
            let accept = tokio::select! {
                () = lifetime.cancelled() => break,
                accept = listener.accept() => accept,
            };
            let Ok((stream, _)) = accept else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            let Ok(permit) = Arc::clone(&connections).try_acquire_owned()
            else {
                continue;
            };
            let (app, service, host, lifetime) = (
                app.clone(),
                Arc::clone(&service),
                Arc::clone(&host),
                lifetime.clone(),
            );
            tauri::async_runtime::spawn(async move {
                let _permit = permit;
                let service = hyper::service::service_fn(|request| async {
                    Ok::<_, Infallible>(
                        handle(request, &app, &service, &host, &lifetime).await,
                    )
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .timer(TokioTimer::new())
                    .keep_alive(false)
                    .header_read_timeout(Duration::from_secs(5))
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    });
    stop
}

async fn handle<R: Runtime>(
    request: Request<Incoming>,
    app: &AppHandle<R>,
    service: &Service,
    host: &str,
    lifetime: &CancellationToken,
) -> Response<String> {
    let headers = request.headers();
    if request.uri().path_and_query().map(|entry| entry.as_str())
        != Some("/mcp")
    {
        return empty(StatusCode::NOT_FOUND);
    }
    if headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        != Some(host)
        || headers.get(header::ORIGIN).is_some_and(|origin| {
            origin
                .to_str()
                .ok()
                .and_then(|url| url.strip_prefix("http://"))
                != Some(host)
        })
        || request
            .uri()
            .authority()
            .is_some_and(|authority| authority.as_str() != host)
    {
        return empty(StatusCode::FORBIDDEN);
    }
    let token = {
        let state = service.server.lock().await;
        state.settings.token.clone()
    };
    if lifetime.is_cancelled() || !authorized(headers, &token) {
        let mut response = empty(StatusCode::UNAUTHORIZED);
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
        return response;
    }
    if request.method() != Method::POST {
        let mut response = empty(StatusCode::METHOD_NOT_ALLOWED);
        response
            .headers_mut()
            .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
        return response;
    }
    if headers.get("mcp-protocol-version").is_some_and(|version| {
        !version
            .to_str()
            .ok()
            .is_some_and(|version| PROTOCOL_VERSIONS.contains(&version))
    }) {
        return empty(StatusCode::BAD_REQUEST);
    }
    if !headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.split(';').next().is_some_and(|kind| {
                kind.trim().eq_ignore_ascii_case("application/json")
            })
        })
    {
        return empty(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let Ok(Ok(bytes)) = tokio::time::timeout(
        Duration::from_secs(5),
        read_body(request.into_body()),
    )
    .await
    else {
        return empty(StatusCode::BAD_REQUEST);
    };
    let Ok(message) = serde_json::from_slice::<Value>(&bytes) else {
        return json_response(rpc_error(Value::Null, -32700, "Invalid JSON"));
    };
    let id = message.get("id").cloned();
    if message["jsonrpc"] != "2.0"
        || !message["method"].is_string()
        || id
            .as_ref()
            .is_some_and(|id| !id.is_string() && !id.is_i64() && !id.is_u64())
    {
        return json_response(rpc_error(
            Value::Null,
            -32600,
            "Invalid JSON-RPC request",
        ));
    }
    let Some(id) = id else {
        return empty(StatusCode::ACCEPTED);
    };
    let params = &message["params"];
    let method = message["method"].as_str().unwrap_or_default();
    let result = match method {
        "initialize" => {
            let Some(requested) = params["protocolVersion"].as_str() else {
                return json_response(rpc_error(
                    id,
                    -32602,
                    "Missing protocolVersion",
                ));
            };
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|&&entry| entry == requested)
                .unwrap_or(&PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "voidrinth", "title": "Voidrinth", "version": env!("CARGO_PKG_VERSION") },
            })
        }
        "ping" => json!({}),
        "tools/list" => {
            let state = service.server.lock().await;
            let preferences = &state.settings.preferences;
            json!({ "tools": Tool::ALL.iter().map(|tool| tool.description(preferences.danger_mode)).collect::<Vec<_>>() })
        }
        "tools/call" => {
            let tool = serde_json::from_value::<Tool>(params["name"].clone());
            let args = if params["arguments"].is_null() {
                Ok(BTreeMap::new())
            } else {
                serde_json::from_value::<BTreeMap<String, Value>>(
                    params["arguments"].clone(),
                )
            };
            let (Ok(tool), Ok(args)) = (tool, args) else {
                return json_response(rpc_error(
                    id,
                    -32602,
                    "Unknown tool or invalid arguments",
                ));
            };
            let danger_mode =
                service.server.lock().await.settings.preferences.danger_mode;
            if let Err(error) = tool.validate(&args, danger_mode) {
                return json_response(rpc_error(
                    id,
                    -32602,
                    &error.to_string(),
                ));
            }
            let result = call_tool(
                app,
                service,
                tool,
                &args,
                lifetime,
                &token,
                danger_mode,
            )
            .await;
            match result {
                Ok(value) => {
                    json!({ "content": [{ "type": "text", "text": value.to_string() }] })
                }
                Err(error) => {
                    json!({ "isError": true, "content": [{ "type": "text", "text": error.to_string() }] })
                }
            }
        }
        _ => return json_response(rpc_error(id, -32601, "Unknown method")),
    };
    json_response(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

async fn call_tool<R: Runtime>(
    app: &AppHandle<R>,
    service: &Service,
    tool: Tool,
    args: &BTreeMap<String, Value>,
    lifetime: &CancellationToken,
    token: &str,
    danger_mode: bool,
) -> anyhow::Result<Value> {
    let check_permission = || async {
        let state = service.server.lock().await;
        !lifetime.is_cancelled()
            && state.settings.token == token
            && state.settings.preferences.enabled
            && state.settings.preferences.danger_mode == danger_mode
    };
    if !check_permission().await {
        service.record(tool, "blocked");
        anyhow::bail!("The MCP server was disabled or its settings changed.");
    }
    let _approval = if tool.requires_approval() {
        let guard = service
            .approval
            .try_lock()
            .context("Another MCP request is awaiting approval or running.")?;
        let approved = if danger_mode {
            true
        } else {
            let details = tool.approval_details(args).await?;
            service.record(tool, "awaiting_approval");
            tokio::select! {
                () = lifetime.cancelled() => false,
                approved = tokio::time::timeout(Duration::from_secs(90), tools::confirm(app, details)) => approved.unwrap_or(false),
            }
        };
        if !approved || !check_permission().await {
            service.record(tool, "denied");
            anyhow::bail!("The action was not approved.");
        }
        Some(guard)
    } else {
        None
    };
    let pack_directory = danger_mode.then(|| service.pack_directory());
    let result = tool.run(app, args, pack_directory.as_deref()).await;
    service.record(
        tool,
        if result.is_ok() {
            "completed"
        } else {
            "failed"
        },
    );
    result
}

fn authorized(headers: &header::HeaderMap, token: &str) -> bool {
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some((scheme, value)) = value.split_once(' ') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("Bearer")
        && value.len() == token.len()
        && value
            .bytes()
            .zip(token.bytes())
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

async fn read_body(mut body: Incoming) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(frame) =
        poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await
    {
        if let Ok(data) = frame?.into_data() {
            ensure!(
                bytes.len() + data.len() <= MAX_BODY,
                "JSON-RPC request is too large"
            );
            bytes.extend_from_slice(&data);
        }
    }
    Ok(bytes)
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn empty(status: StatusCode) -> Response<String> {
    let mut response = Response::new(String::new());
    *response.status_mut() = status;
    response
}

fn json_response(message: Value) -> Response<String> {
    let mut response = Response::new(message.to_string());
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_authentication_requires_the_complete_token() {
        let mut headers = header::HeaderMap::new();
        assert!(!authorized(&headers, "sample-token"));
        for value in
            ["sample-token", "Bearer sample-toke", "Bearer sample-tokfn"]
        {
            headers.insert(
                header::AUTHORIZATION,
                header::HeaderValue::from_static(value),
            );
            assert!(!authorized(&headers, "sample-token"));
        }
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_static("Bearer sample-token"),
        );
        assert!(authorized(&headers, "sample-token"));
    }
}
