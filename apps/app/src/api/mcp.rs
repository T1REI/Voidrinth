mod tools;
mod transport;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, ensure};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{Result, integration_settings};
use tools::Tool;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    enabled: bool,
    #[serde(default)]
    danger_mode: bool,
    port: u16,
}

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    preferences: Preferences,
    token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preferences: Preferences {
                enabled: false,
                danger_mode: false,
                port: 32198,
            },
            token: new_token(),
        }
    }
}

fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

#[derive(Default)]
struct ServerState {
    settings: Settings,
    listener: Option<CancellationToken>,
    startup_error: Option<String>,
}

struct Service {
    path: PathBuf,
    server: tokio::sync::Mutex<ServerState>,
    history: Mutex<VecDeque<Activity>>,
    approval: tokio::sync::Mutex<()>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Activity {
    at: DateTime<Utc>,
    tool: Tool,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    preferences: Preferences,
    endpoint: Option<String>,
    pack_directory: PathBuf,
    startup_error: Option<String>,
    history: Vec<Activity>,
}

impl Service {
    fn pack_directory(&self) -> PathBuf {
        self.path.with_file_name("mcp-packs")
    }

    fn record(&self, tool: Tool, status: &'static str) {
        let mut history = self
            .history
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        history.push_front(Activity {
            at: Utc::now(),
            tool,
            status,
        });
        history.truncate(100);
    }

    async fn status(&self) -> Status {
        let server = self.server.lock().await;
        Status {
            preferences: server.settings.preferences.clone(),
            endpoint: server
                .listener
                .as_ref()
                .map(|_| endpoint(server.settings.preferences.port)),
            pack_directory: self.pack_directory(),
            startup_error: server.startup_error.clone(),
            history: self
                .history
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .iter()
                .cloned()
                .collect(),
        }
    }

    async fn apply<R: Runtime>(
        self: &Arc<Self>,
        app: &AppHandle<R>,
        preferences: Preferences,
        rotate_token: bool,
    ) -> anyhow::Result<()> {
        ensure!(
            preferences.port >= 1024,
            "Choose an MCP port between 1024 and 65535."
        );
        let mut server = self.server.lock().await;
        let reuse_listener = preferences.enabled
            && server.listener.is_some()
            && server.settings.preferences.port == preferences.port;
        let next = if preferences.enabled && !reuse_listener {
            Some(bind(preferences.port).await?)
        } else {
            None
        };
        let settings = Settings {
            preferences,
            token: if rotate_token {
                new_token()
            } else {
                server.settings.token.clone()
            },
        };
        if settings.preferences.enabled && settings.preferences.danger_mode {
            std::fs::create_dir_all(self.pack_directory())
                .context("Cannot create the MCP pack folder")?;
        }
        integration_settings::save(&self.path, &settings)?;
        server.settings = settings;
        server.startup_error = None;
        if !reuse_listener {
            if let Some(previous) = server.listener.take() {
                previous.cancel();
            }
            if let Some(next) = next {
                server.listener =
                    Some(transport::serve(next, app.clone(), Arc::clone(self)));
            }
        }
        Ok(())
    }
}

fn endpoint(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

async fn bind(port: u16) -> anyhow::Result<TcpListener> {
    TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .with_context(|| format!("Cannot start MCP on port {port}"))
}

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> anyhow::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("mcp.json"))
}

fn load(path: &Path) -> ServerState {
    fn read_settings(path: &Path) -> anyhow::Result<Option<Settings>> {
        let Some(saved) =
            integration_settings::read::<serde_json::Value>(path)?
        else {
            return Ok(None);
        };
        let had_tool_allowlist = saved["preferences"].get("tools").is_some();
        let mut settings: Settings = serde_json::from_value(saved)?;
        if had_tool_allowlist {
            settings.preferences.danger_mode = false;
        }
        Ok(Some(settings))
    }
    match read_settings(path) {
        Ok(settings) => ServerState {
            settings: settings.unwrap_or_default(),
            ..ServerState::default()
        },
        Err(error) => ServerState {
            startup_error: Some(error.to_string()),
            ..ServerState::default()
        },
    }
}

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("mcp")
        .invoke_handler(tauri::generate_handler![
            mcp_status,
            mcp_save,
            mcp_connection
        ])
        .setup(|app: &AppHandle<R>, _| {
            let path = settings_path(app)?;
            let initial = load(&path);
            let preferences = initial.settings.preferences.clone();
            let service = Arc::new(Service {
                path,
                server: tokio::sync::Mutex::new(initial),
                history: Mutex::new(VecDeque::new()),
                approval: tokio::sync::Mutex::new(()),
            });
            app.manage(Arc::clone(&service));
            if preferences.enabled {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let mut server = service.server.lock().await;
                    if server.settings.preferences.enabled
                        && server.listener.is_none()
                    {
                        match bind(server.settings.preferences.port).await {
                            Ok(listener) => {
                                server.listener = Some(transport::serve(
                                    listener,
                                    app,
                                    Arc::clone(&service),
                                ));
                            }
                            Err(error) => {
                                server.startup_error =
                                    Some(format!("{error:#}"))
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .build()
}

#[tauri::command]
async fn mcp_status(service: State<'_, Arc<Service>>) -> Result<Status> {
    Ok(service.status().await)
}

#[tauri::command]
async fn mcp_save<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<Service>>,
    preferences: Preferences,
    rotate_token: bool,
) -> Result<Status> {
    service.apply(&app, preferences, rotate_token).await?;
    Ok(service.status().await)
}

#[tauri::command]
async fn mcp_connection(
    service: State<'_, Arc<Service>>,
) -> Result<serde_json::Value> {
    let server = service.server.lock().await;
    if server.listener.is_none() {
        return Err(anyhow::anyhow!(
            "Enable the MCP server before copying its connection settings."
        )
        .into());
    }
    Ok(serde_json::json!({
        "mcpServers": {
            "voidrinth": {
                "url": endpoint(server.settings.preferences.port),
                "headers": { "Authorization": format!("Bearer {}", server.settings.token) }
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrading_the_tool_allowlist_restores_confirmations()
    -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("mcp.json");
        let saved = serde_json::json!({
            "preferences": {
                "enabled": true,
                "dangerMode": true,
                "port": 32199,
                "tools": ["install_curseforge_mod", "install_mod"],
            },
            "token": "existing-token",
        });
        integration_settings::save(&path, &saved)?;
        let state = load(&path);
        assert!(state.settings.preferences.enabled);
        assert_eq!(state.settings.preferences.port, 32199);
        assert_eq!(state.settings.token, "existing-token");
        assert!(!state.settings.preferences.danger_mode);
        Ok(())
    }
}
