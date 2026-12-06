use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use theseus::{cache, data, install, instance, logs, process, worlds};
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub(super) enum Tool {
    ListInstances,
    ListInstanceGroups,
    CreateInstanceGroup,
    RenameInstanceGroup,
    DeleteInstanceGroup,
    SetInstanceGroupOrder,
    SetInstanceGroups,
    ListWorlds,
    ListContent,
    CheckModConflicts,
    SearchModrinth,
    ListCompatibleVersions,
    GetGameSettings,
    ReadLiveLog,
    ListCrashReports,
    ReadCrashReport,
    CreateInstance,
    InstallMod,
    InstallResourcePack,
    InstallShader,
    RemoveMod,
    SetModEnabled,
    SetModFrozen,
    GetInstallJob,
    SetGameSettings,
    BackupWorld,
    ImportModpack,
    ExportModpack,
    LaunchGame,
    StopGame,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ToolDescription {
    name: Tool,
    description: &'static str,
    pub input_schema: Value,
    annotations: Value,
}

type Args = BTreeMap<String, Value>;

impl Tool {
    pub(super) const ALL: &[Self] = &[
        Self::ListInstances,
        Self::ListInstanceGroups,
        Self::CreateInstanceGroup,
        Self::RenameInstanceGroup,
        Self::DeleteInstanceGroup,
        Self::SetInstanceGroupOrder,
        Self::SetInstanceGroups,
        Self::ListWorlds,
        Self::ListContent,
        Self::CheckModConflicts,
        Self::SearchModrinth,
        Self::ListCompatibleVersions,
        Self::GetGameSettings,
        Self::ReadLiveLog,
        Self::ListCrashReports,
        Self::ReadCrashReport,
        Self::CreateInstance,
        Self::InstallMod,
        Self::InstallResourcePack,
        Self::InstallShader,
        Self::RemoveMod,
        Self::SetModEnabled,
        Self::SetModFrozen,
        Self::GetInstallJob,
        Self::SetGameSettings,
        Self::BackupWorld,
        Self::ImportModpack,
        Self::ExportModpack,
        Self::LaunchGame,
        Self::StopGame,
    ];

    const fn is_write(self) -> bool {
        matches!(
            self,
            Self::CreateInstance
                | Self::CreateInstanceGroup
                | Self::RenameInstanceGroup
                | Self::DeleteInstanceGroup
                | Self::SetInstanceGroupOrder
                | Self::SetInstanceGroups
                | Self::InstallMod
                | Self::InstallResourcePack
                | Self::InstallShader
                | Self::RemoveMod
                | Self::SetModEnabled
                | Self::SetModFrozen
                | Self::SetGameSettings
                | Self::BackupWorld
                | Self::ImportModpack
                | Self::ExportModpack
                | Self::LaunchGame
                | Self::StopGame
        )
    }

    pub(super) const fn requires_approval(self) -> bool {
        self.is_write()
            || matches!(self, Self::ReadLiveLog | Self::ReadCrashReport)
    }

    pub(super) fn description(self, danger_mode: bool) -> ToolDescription {
        let (description, parameters): (&str, &[(&str, &str, &str)]) =
            match self {
                Self::ListInstances => (
                    "List local Minecraft instances, their game versions, loaders, and group IDs.",
                    &[],
                ),
                Self::ListInstanceGroups => (
                    "List instance groups in display order, including Favorites.",
                    &[],
                ),
                Self::CreateInstanceGroup => (
                    "Create an empty instance group.",
                    &[("name", "string", "Name of the new group")],
                ),
                Self::RenameInstanceGroup => (
                    "Rename an instance group. Favorites cannot be renamed.",
                    &[GROUP, ("name", "string", "New group name")],
                ),
                Self::DeleteInstanceGroup => (
                    "Delete an instance group and remove its memberships. Instances are kept. Favorites cannot be deleted.",
                    &[GROUP],
                ),
                Self::SetInstanceGroupOrder => (
                    "Order instance groups. Omitted groups follow the supplied ones in their current order.",
                    &[(
                        "group_ids",
                        "array",
                        "Ordered group IDs, excluding Favorites",
                    )],
                ),
                Self::SetInstanceGroups => (
                    "Replace an instance's group memberships. Supply all groups to keep, including Favorites if desired. An empty array removes all memberships.",
                    &[
                        INSTANCE,
                        (
                            "group_ids",
                            "array",
                            "Group IDs from list_instance_groups",
                        ),
                    ],
                ),
                Self::ListWorlds => (
                    "List singleplayer worlds and their folder names for backups.",
                    &[INSTANCE],
                ),
                Self::ListContent => (
                    "List installed content, relative file paths, and enable and freeze states.",
                    &[INSTANCE],
                ),
                Self::CheckModConflicts => (
                    "Check for duplicate Modrinth project versions and duplicate enabled files. Does not prove runtime compatibility.",
                    &[INSTANCE],
                ),
                Self::SearchModrinth => (
                    "Search Modrinth for mods, resource packs, or shaders for an instance.",
                    &[
                        INSTANCE,
                        ("query", "string", "Search terms"),
                        CONTENT_TYPE,
                    ],
                ),
                Self::ListCompatibleVersions => (
                    "List compatible Modrinth versions for an instance. Use the same content type as in search_modrinth.",
                    &[INSTANCE, PROJECT, CONTENT_TYPE],
                ),
                Self::GetGameSettings => (
                    "Read editable Minecraft settings and revision numbers for an instance.",
                    &[INSTANCE],
                ),
                Self::ReadLiveLog => (
                    "Read the redacted tail of an instance's live Minecraft log.",
                    &[INSTANCE],
                ),
                Self::ListCrashReports => (
                    "List Minecraft crash report filenames for an instance.",
                    &[INSTANCE],
                ),
                Self::ReadCrashReport => (
                    "Read a redacted Minecraft crash report.",
                    &[
                        INSTANCE,
                        (
                            "filename",
                            "string",
                            "A crash report returned by list_crash_reports",
                        ),
                    ],
                ),
                Self::CreateInstance => (
                    "Create and install a new Minecraft instance.",
                    &[
                        ("name", "string", "Instance name"),
                        (
                            "game_version",
                            "string",
                            "Minecraft version, such as 1.21.1",
                        ),
                        (
                            "loader",
                            "string",
                            "One of vanilla, fabric, forge, quilt, or neoforge",
                        ),
                    ],
                ),
                Self::InstallMod => (
                    "Queue installation of a Modrinth mod and its required dependencies.",
                    &[INSTANCE, PROJECT, VERSION],
                ),
                Self::InstallResourcePack => (
                    "Queue installation of a Modrinth resource pack and its required dependencies.",
                    &[INSTANCE, PROJECT, VERSION],
                ),
                Self::InstallShader => (
                    "Queue installation of a Modrinth shader pack and its required dependencies. Enable the shader in Minecraft using a compatible shader loader.",
                    &[INSTANCE, PROJECT, VERSION],
                ),
                Self::RemoveMod => (
                    "Remove an installed mod file. Use its exact path from list_content.",
                    &[INSTANCE, MOD_PATH],
                ),
                Self::SetModEnabled => (
                    "Enable or disable an installed mod. Use the returned path after a change.",
                    &[
                        INSTANCE,
                        MOD_PATH,
                        (
                            "enabled",
                            "boolean",
                            "Whether the mod should be enabled",
                        ),
                    ],
                ),
                Self::SetModFrozen => (
                    "Freeze or unfreeze a mod's version for launcher updates.",
                    &[
                        INSTANCE,
                        MOD_PATH,
                        (
                            "frozen",
                            "boolean",
                            "Whether the version should be frozen",
                        ),
                    ],
                ),
                Self::GetInstallJob => (
                    "Check the status of an installation job.",
                    &[("job_id", "string", "Installation job UUID")],
                ),
                Self::SetGameSettings => (
                    "Save local Minecraft settings using the revisions from get_game_settings.",
                    &[
                        INSTANCE,
                        (
                            "request",
                            "object",
                            "UpdateGameSettingsRequest containing expected revisions and changes",
                        ),
                    ],
                ),
                Self::BackupWorld => (
                    "Create a ZIP backup of a singleplayer world.",
                    &[
                        INSTANCE,
                        ("world", "string", "World folder name under saves"),
                    ],
                ),
                Self::ImportModpack if danger_mode => (
                    "Import a local .mrpack from the MCP pack folder shown in Voidrinth's MCP settings.",
                    &[PACK_FILENAME],
                ),
                Self::ImportModpack => (
                    "Ask the user to choose a local .mrpack file and import it.",
                    &[],
                ),
                Self::ExportModpack if danger_mode => (
                    "Export an .mrpack with default exportable content to the MCP pack folder. The output filename must be unused.",
                    &[INSTANCE, PACK_FILENAME],
                ),
                Self::ExportModpack => (
                    "Ask where to save an .mrpack with default exportable content.",
                    &[INSTANCE],
                ),
                Self::LaunchGame => (
                    "Launch an instance as the selected Minecraft account.",
                    &[INSTANCE],
                ),
                Self::StopGame => ("Stop a running instance.", &[INSTANCE]),
            };
        let properties = parameters
            .iter()
            .map(|(name, kind, help)| {
                let mut schema = json!({ "type": kind, "description": help });
                if *kind == "array" {
                    schema["items"] = json!({ "type": "string" });
                    schema["uniqueItems"] = json!(true);
                    schema["maxItems"] = json!(200);
                } else if *name == CONTENT_TYPE.0 {
                    schema["enum"] = json!(["mod", "resourcepack", "shader"]);
                    schema["default"] = json!("mod");
                }
                (*name, schema)
            })
            .collect::<BTreeMap<_, _>>();
        ToolDescription {
            name: self,
            description,
            input_schema: json!({
                "type": "object",
                "properties": properties,
                "required": parameters.iter().map(|parameter| parameter.0)
                    .filter(|name| *name != CONTENT_TYPE.0).collect::<Vec<_>>(),
                "additionalProperties": false,
            }),
            annotations: json!({
                "readOnlyHint": !self.is_write(),
                "destructiveHint": matches!(self, Self::StopGame | Self::ExportModpack |
                    Self::SetGameSettings | Self::RemoveMod | Self::DeleteInstanceGroup | Self::SetInstanceGroups),
                "openWorldHint": matches!(self, Self::SearchModrinth | Self::ListCompatibleVersions |
                    Self::CreateInstance | Self::InstallMod | Self::InstallResourcePack |
                    Self::InstallShader | Self::ImportModpack | Self::LaunchGame),
            }),
        }
    }

    pub(super) fn validate(
        self,
        args: &Args,
        danger_mode: bool,
    ) -> anyhow::Result<()> {
        let description = self.description(danger_mode);
        let properties = description.input_schema["properties"]
            .as_object()
            .context("Invalid tool schema")?;
        ensure!(
            args.keys().all(|key| properties.contains_key(key)),
            "Unexpected tool argument."
        );
        for (key, property) in properties {
            let Some(value) = args.get(key) else {
                ensure!(key == CONTENT_TYPE.0, "Missing argument: {key}.");
                continue;
            };
            match property["type"].as_str() {
                Some("string") => ensure!(
                    value.as_str().is_some_and(|text| valid_text(
                        text,
                        if key == MOD_PATH.0 { 1024 } else { 256 }
                    )) && property["enum"]
                        .as_array()
                        .is_none_or(|allowed| allowed.contains(value)),
                    "Invalid argument: {key}."
                ),
                Some("object") => {
                    ensure!(value.is_object(), "Invalid argument: {key}.")
                }
                Some("boolean") => {
                    ensure!(value.is_boolean(), "Invalid argument: {key}.")
                }
                Some("array") => {
                    let mut unique = std::collections::HashSet::new();
                    ensure!(
                        value.as_array().is_some_and(|items| items.len()
                            <= 200
                            && items.iter().all(|item| item
                                .as_str()
                                .is_some_and(|text| valid_text(text, 256)
                                    && unique.insert(text)))),
                        "Invalid argument: {key}."
                    );
                }
                _ => bail!("Invalid tool schema."),
            }
        }
        Ok(())
    }

    pub(super) async fn approval_details(
        self,
        args: &Args,
    ) -> anyhow::Result<String> {
        let mut details = Vec::new();
        if let Some(id) = args.get("instance_id").and_then(Value::as_str) {
            let profile = find_instance(id).await?;
            details.push(format!("Instance: {} ({id})", profile.instance.name));
        }
        for (key, value) in args {
            if key == "instance_id" {
                continue;
            }
            let value = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string());
            ensure!(
                value.len() <= 1600,
                "Split this request into smaller actions for approval."
            );
            details.push(format!("{key}: {value}"));
        }
        Ok(format!(
            "{}\n\n{}",
            self.description(false).description,
            details.join("\n")
        ))
    }

    pub(super) async fn run<R: Runtime>(
        self,
        app: &AppHandle<R>,
        args: &Args,
        pack_directory: Option<&Path>,
    ) -> anyhow::Result<Value> {
        let arg = |name: &str| {
            args.get(name).and_then(Value::as_str).unwrap_or_default()
        };
        let id = arg("instance_id");
        match self {
            Self::ListInstances => {
                let running = process::get_all().await?;
                Ok(json!(instance::list().await?.into_iter().take(200).map(|profile| json!({
                    "id": profile.instance.id, "name": profile.instance.name,
                    "loader": profile.applied_content_set.loader, "gameVersion": profile.applied_content_set.game_version,
                    "groupIds": profile.group_ids,
                    "state": profile.instance.install_stage.as_str(),
                    "running": running.iter().any(|game| game.instance_id == profile.instance.id),
                })).collect::<Vec<_>>()))
            }
            Self::ListInstanceGroups => {
                Ok(json!(instance::list_groups().await?))
            }
            Self::CreateInstanceGroup => {
                Ok(json!(instance::create_group(arg("name").to_owned()).await?))
            }
            Self::RenameInstanceGroup => Ok(json!(
                instance::rename_group(
                    arg("group_id").to_owned(),
                    arg("name").to_owned()
                )
                .await?
            )),
            Self::DeleteInstanceGroup => {
                instance::delete_group(arg("group_id").to_owned()).await?;
                Ok(json!({ "groupId": arg("group_id"), "deleted": true }))
            }
            Self::SetInstanceGroupOrder => {
                instance::set_group_order(serde_json::from_value(
                    args["group_ids"].clone(),
                )?)
                .await?;
                Ok(json!(instance::list_groups().await?))
            }
            Self::SetInstanceGroups => {
                let group_ids: Vec<String> =
                    serde_json::from_value(args["group_ids"].clone())?;
                instance::set_group_memberships(vec![
                    instance::InstanceGroupMembershipUpdate {
                        instance_id: id.to_owned(),
                        group_ids: group_ids.clone(),
                    },
                ])
                .await?;
                Ok(json!({ "instanceId": id, "groupIds": group_ids }))
            }
            Self::ListWorlds => {
                let worlds = worlds::get_instance_worlds(id).await?;
                Ok(json!(worlds.into_iter().filter_map(|world| {
                    if let worlds::WorldDetails::Singleplayer { path, .. } = world.details {
                        Some(json!({ "folder": path, "name": world.name, "lastPlayed": world.last_played }))
                    } else {
                        None
                    }
                }).take(100).collect::<Vec<_>>()))
            }
            Self::ListContent => {
                let files = instance::get_projects(id, None).await?;
                Ok(json!(
                    files
                        .into_iter()
                        .take(1000)
                        .map(|(path, file)| ListedContent { path, file })
                        .collect::<Vec<_>>()
                ))
            }
            Self::CheckModConflicts => {
                let files = instance::get_projects(id, None).await?;
                let mut by_hash: BTreeMap<String, Vec<String>> =
                    BTreeMap::new();
                let mut by_project: BTreeMap<String, Vec<(String, String)>> =
                    BTreeMap::new();
                for (_, file) in files.into_iter().filter(|(_, file)| {
                    file.enabled && file.project_type == data::ProjectType::Mod
                }) {
                    by_hash
                        .entry(file.hash)
                        .or_default()
                        .push(file.file_name.clone());
                    if let Some(metadata) = file.metadata {
                        by_project
                            .entry(metadata.project_id)
                            .or_default()
                            .push((metadata.version_id, file.file_name));
                    }
                }
                by_hash.retain(|_, files| files.len() > 1);
                by_project.retain(|_, entries| {
                    entries.first().is_some_and(|(first, _)| {
                        entries.iter().any(|(version, _)| version != first)
                    })
                });
                Ok(
                    json!({ "duplicateFiles": by_hash, "conflictingVersions": by_project }),
                )
            }
            Self::SearchModrinth => {
                let profile = find_instance(id).await?;
                let content_type = requested_content_type(arg("content_type"))?;
                let loaders = content_loaders(
                    content_type,
                    profile.applied_content_set.loader,
                );
                if loaders.is_empty() {
                    return Ok(
                        json!({ "hits": [], "offset": 0, "limit": 12, "total_hits": 0 }),
                    );
                }
                let mut facets = vec![
                    vec![format!("project_type:{}", content_type.as_str())],
                    vec![format!(
                        "versions:{}",
                        profile.applied_content_set.game_version
                    )],
                ];
                if content_type != data::ContentType::ResourcePack {
                    facets.push(
                        loaders
                            .iter()
                            .map(|loader| format!("categories:{loader}"))
                            .collect(),
                    );
                }
                let facets = serde_json::to_string(&facets)?;
                let query = format!(
                    "?query={}&facets={}&limit=12",
                    urlencoding::encode(arg("query")),
                    urlencoding::encode(&facets)
                );
                Ok(json!(
                    cache::get_search_results(&query, None)
                        .await?
                        .context("Modrinth did not return search results.")?
                        .result
                ))
            }
            Self::ListCompatibleVersions => {
                let profile = find_instance(id).await?;
                let content_type = requested_content_type(arg("content_type"))?;
                let loaders = content_loaders(
                    content_type,
                    profile.applied_content_set.loader,
                );
                let versions =
                    cache::get_project_versions(arg("project_id"), None)
                        .await?
                        .unwrap_or_default();
                Ok(json!(versions.into_iter().filter(|version| {
                    compatible_version(version, &profile.applied_content_set.game_version, &loaders)
                }).take(40).map(|version| json!({
                    "id": version.id, "name": version.name, "version": version.version_number,
                    "channel": version.version_type, "publishedAt": version.date_published,
                })).collect::<Vec<_>>()))
            }
            Self::GetGameSettings => {
                Ok(json!(instance::get_local_game_options_config(id).await?))
            }
            Self::ReadLiveLog => tail(logs::get_live_log_buffer(id).await?),
            Self::ListCrashReports => {
                let mut reports = Vec::new();
                logs::get_logs_from_type(
                    id,
                    logs::LogType::CrashReport,
                    Some(true),
                    &mut reports,
                )
                .await?;
                let mut reports: Vec<_> =
                    reports.into_iter().collect::<anyhow::Result<_>>()?;
                reports.sort_by_key(|report| std::cmp::Reverse(report.age));
                Ok(json!(reports.into_iter().take(40).collect::<Vec<_>>()))
            }
            Self::ReadCrashReport => {
                let filename = arg("filename");
                ensure!(
                    path_util::is_safe_file_name(filename)
                        && filename.ends_with(".txt"),
                    "Select a crash report filename."
                );
                let root = instance::get_full_path(id).await?;
                let folder = root.join("crash-reports");
                let path = folder.join(filename);
                ensure!(
                    theseus::prelude::canonicalize(&path)? == path
                        && path.is_file(),
                    "This report is not a regular file inside the instance."
                );
                tail(
                    logs::get_output_by_filename(
                        id,
                        logs::LogType::CrashReport,
                        filename,
                    )
                    .await?,
                )
            }
            Self::CreateInstance => {
                let loader: data::ModLoader =
                    serde_json::from_value(json!(arg("loader")))?;
                job(install::create_instance(
                    arg("name").trim().into(),
                    arg("game_version").into(),
                    loader,
                    None,
                    None,
                    None,
                    data::InstanceLink::Unmanaged,
                )
                .await?)
            }
            Self::InstallMod
            | Self::InstallResourcePack
            | Self::InstallShader => {
                ensure!(
                    process::get_by_instance_id(id).await?.is_empty(),
                    "Close the game before installing content."
                );
                let content_type = match self {
                    Self::InstallResourcePack => {
                        data::ContentType::ResourcePack
                    }
                    Self::InstallShader => data::ContentType::Shader,
                    _ => data::ContentType::Mod,
                };
                let profile = find_instance(id).await?;
                let installed_for = &profile.applied_content_set;
                let loaders =
                    content_loaders(content_type, installed_for.loader);
                let version = cache::get_version(arg("version_id"), None)
                    .await?
                    .context("Modrinth version not found.")?;
                ensure!(
                    version.project_id == arg("project_id")
                        && compatible_version(
                            &version,
                            &installed_for.game_version,
                            &loaders
                        ),
                    "Select a version of this project and content type from list_compatible_versions."
                );
                let plan = instance::install_project_with_dependencies(
                    id,
                    instance::InstallProjectWithDependenciesRequest {
                        project_id: arg("project_id").to_owned(),
                        version_id: Some(arg("version_id").to_owned()),
                        content_type,
                        selected: data::ResolutionPreferences::default(),
                    },
                )
                .await?;
                let mut response = serde_json::to_value(plan)?;
                response["queued"] = json!(true);
                Ok(response)
            }
            Self::RemoveMod | Self::SetModEnabled | Self::SetModFrozen => {
                let path = arg("path");
                ensure!(
                    process::get_by_instance_id(id).await?.is_empty(),
                    "Close the game before changing installed mods."
                );
                ensure!(
                    instance::get_projects(id, None)
                        .await?
                        .get(path)
                        .is_some_and(
                            |file| file.project_type == data::ProjectType::Mod
                        ),
                    "Select the exact path of a mod from list_content."
                );
                match self {
                    Self::RemoveMod => {
                        instance::remove_project(id, path).await?;
                        Ok(json!({ "path": path, "removed": true }))
                    }
                    Self::SetModEnabled => {
                        let enabled = args["enabled"]
                            .as_bool()
                            .context("Missing enabled state")?;
                        let path = instance::toggle_disable_project(
                            id,
                            path,
                            Some(enabled),
                        )
                        .await?;
                        Ok(json!({ "path": path, "enabled": enabled }))
                    }
                    Self::SetModFrozen => {
                        let frozen = args["frozen"]
                            .as_bool()
                            .context("Missing frozen state")?;
                        instance::set_project_locked(id, path, frozen).await?;
                        Ok(json!({ "path": path, "frozen": frozen }))
                    }
                    _ => unreachable!(),
                }
            }
            Self::GetInstallJob => {
                job(install::get_job(Uuid::parse_str(arg("job_id"))?).await?)
            }
            Self::SetGameSettings => {
                ensure!(
                    process::get_by_instance_id(id).await?.is_empty(),
                    "Close the game before editing its settings."
                );
                let update = serde_json::from_value(args["request"].clone())
                    .context("Invalid game settings update")?;
                Ok(json!(
                    instance::save_local_game_option_changes(id, update)
                        .await?
                ))
            }
            Self::BackupWorld => {
                let world = arg("world");
                ensure!(
                    path_util::is_safe_file_name(world),
                    "Use the name of a world folder."
                );
                let root = instance::get_full_path(id).await?;
                let world_dir = root.join("saves").join(world);
                ensure!(
                    theseus::prelude::canonicalize(&world_dir)? == world_dir
                        && world_dir.is_dir(),
                    "World must be inside the instance's saves folder."
                );
                let backup_dir = root.join("backups");
                if backup_dir.symlink_metadata().is_ok() {
                    ensure!(
                        theseus::prelude::canonicalize(&backup_dir)?
                            == backup_dir,
                        "Backup folder must be inside the instance."
                    );
                }
                Ok(
                    json!({ "bytes": worlds::backup_world(&root, world).await? }),
                )
            }
            Self::ImportModpack => {
                let path = if let Some(directory) = pack_directory {
                    let path = managed_pack_path(directory, arg("filename"))?;
                    ensure!(
                        std::fs::symlink_metadata(&path)?.is_file()
                            && theseus::prelude::canonicalize(&path)? == path,
                        "The import must be a regular .mrpack in the MCP pack folder."
                    );
                    path
                } else {
                    choose_pack(app, false).await?
                };
                job(install::create_modpack_instance(
                    theseus::pack::install_from::CreatePackLocation::FromFile {
                        path,
                    },
                    None,
                )
                .await?)
            }
            Self::ExportModpack => {
                let managed_export = if let Some(directory) = pack_directory {
                    let destination =
                        managed_pack_path(directory, arg("filename"))?;
                    let temporary = tempfile::NamedTempFile::new_in(
                        destination
                            .parent()
                            .context("Missing MCP pack directory")?,
                    )?
                    .into_temp_path();
                    Some((destination, temporary))
                } else {
                    None
                };
                let path = match &managed_export {
                    Some((_, path)) => path.to_path_buf(),
                    None => choose_pack(app, true).await?,
                };
                let candidates = instance::get_pack_export_candidates(id)
                    .await?
                    .into_iter()
                    .filter(|candidate| {
                        candidate.default_selected && !candidate.disabled
                    })
                    .map(|candidate| candidate.path.to_string())
                    .collect();
                instance::export_mrpack(
                    id,
                    path,
                    candidates,
                    Vec::new(),
                    None,
                    None,
                    None,
                )
                .await?;
                if let Some((destination, temporary)) = managed_export {
                    temporary.persist_noclobber(&destination)?;
                    Ok(json!({ "exported": true, "path": destination }))
                } else {
                    Ok(json!({ "exported": true }))
                }
            }
            Self::LaunchGame => {
                ensure!(
                    process::get_by_instance_id(id).await?.is_empty(),
                    "This instance is already running."
                );
                let game =
                    instance::run(id, instance::QuickPlayType::None).await?;
                Ok(
                    json!({ "instanceId": game.instance_id, "processId": game.uuid }),
                )
            }
            Self::StopGame => {
                instance::kill(id).await?;
                Ok(json!({ "stopped": true }))
            }
        }
    }
}

const INSTANCE: (&str, &str, &str) =
    ("instance_id", "string", "Instance ID from list_instances");
const PROJECT: (&str, &str, &str) =
    ("project_id", "string", "Modrinth project ID");
const CONTENT_TYPE: (&str, &str, &str) = (
    "content_type",
    "string",
    "Modrinth content type; defaults to mod",
);
const VERSION: (&str, &str, &str) = (
    "version_id",
    "string",
    "Version ID from list_compatible_versions",
);
const MOD_PATH: (&str, &str, &str) =
    ("path", "string", "Exact relative path from list_content");
const GROUP: (&str, &str, &str) =
    ("group_id", "string", "Group ID from list_instance_groups");
const PACK_FILENAME: (&str, &str, &str) = (
    "filename",
    "string",
    "A single .mrpack filename, without directories",
);

#[derive(Serialize)]
struct ListedContent {
    path: String,
    #[serde(flatten)]
    file: data::ContentFile,
}

fn valid_text(text: &str, limit: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= limit
        && !text.chars().any(char::is_control)
}

fn requested_content_type(value: &str) -> anyhow::Result<data::ContentType> {
    match value {
        "" | "mod" => Ok(data::ContentType::Mod),
        "resourcepack" => Ok(data::ContentType::ResourcePack),
        "shader" => Ok(data::ContentType::Shader),
        _ => bail!("Select mod, resourcepack, or shader."),
    }
}

fn content_loaders(
    content_type: data::ContentType,
    loader: data::ModLoader,
) -> Vec<&'static str> {
    match content_type {
        data::ContentType::ResourcePack => vec!["minecraft"],
        data::ContentType::Shader => vec!["iris", "optifine"],
        data::ContentType::Mod if loader == data::ModLoader::Vanilla => {
            Vec::new()
        }
        _ => vec![loader.as_str()],
    }
}

fn compatible_version(
    version: &data::Version,
    game_version: &str,
    loaders: &[&str],
) -> bool {
    version
        .game_versions
        .iter()
        .any(|game| game == game_version)
        && version
            .loaders
            .iter()
            .any(|loader| loaders.contains(&loader.as_str()))
}

fn managed_pack_path(
    directory: &Path,
    filename: &str,
) -> anyhow::Result<PathBuf> {
    ensure!(
        path_util::is_safe_file_name(filename)
            && !filename.chars().any(|character| character.is_control()
                || ":<>|\"?*".contains(character))
            && Path::new(filename).extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case("mrpack")
            }),
        "Use a single .mrpack filename without directories."
    );
    let parent = directory
        .parent()
        .context("Missing MCP configuration directory")?;
    let folder_name = directory
        .file_name()
        .context("Missing MCP pack folder name")?;
    let expected = theseus::prelude::canonicalize(parent)?.join(folder_name);
    let actual = theseus::prelude::canonicalize(directory)?;
    ensure!(
        actual == expected && actual.is_dir(),
        "The MCP pack folder must be a regular directory."
    );
    Ok(actual.join(filename))
}

async fn find_instance(id: &str) -> anyhow::Result<data::InstanceMetadata> {
    instance::get(id).await?.context("Unknown instance.")
}

fn job(job: install::InstallJobSnapshot) -> anyhow::Result<Value> {
    Ok(
        json!({ "jobId": job.job_id, "instanceId": job.instance_id, "status": job.status, "phase": job.phase }),
    )
}

fn tail(log: logs::CensoredString) -> anyhow::Result<Value> {
    let text = serde_json::to_value(log)?;
    let text = text.as_str().unwrap_or_default();
    let offset = text.ceil_char_boundary(text.len().saturating_sub(24_000));
    Ok(json!({ "text": &text[offset..], "truncated": offset > 0 }))
}

async fn choose_pack<R: Runtime>(
    app: &AppHandle<R>,
    save: bool,
) -> anyhow::Result<PathBuf> {
    let (send, receive) = oneshot::channel();
    let mut picker = app
        .dialog()
        .file()
        .add_filter("Modrinth modpack", &["mrpack"]);
    if let Some(window) = app.get_webview_window("main") {
        picker = picker.set_parent(&window);
    }
    let finish = |selection| {
        let _ = send.send(selection);
    };
    if save {
        picker.save_file(finish)
    } else {
        picker.pick_file(finish)
    }
    let path =
        PathBuf::try_from(receive.await?.context("No modpack was selected.")?)?;
    ensure!(
        path.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mrpack")),
        "Select an .mrpack file."
    );
    Ok(path)
}

pub(super) async fn confirm<R: Runtime>(
    app: &AppHandle<R>,
    details: String,
) -> bool {
    let (send, receive) = oneshot::channel();
    let mut dialog = app
        .dialog()
        .message(details)
        .title("Voidrinth MCP")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancel);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.parent(&window);
    } else {
        return false;
    }
    dialog.show(move |allowed| {
        let _ = send.send(allowed);
    });
    receive.await.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modrinth_search_can_select_a_supported_content_type() {
        let mut args = Args::from([
            ("instance_id".into(), json!("Survival")),
            ("query".into(), json!("Complementary")),
        ]);
        assert!(Tool::SearchModrinth.validate(&args, false).is_ok());
        args.insert("content_type".into(), json!("shader"));
        assert!(Tool::SearchModrinth.validate(&args, false).is_ok());
        args.insert("content_type".into(), json!("modpack"));
        assert!(Tool::SearchModrinth.validate(&args, false).is_err());
    }

    #[test]
    fn content_and_group_changes_keep_their_approval_boundary() {
        let mut args = Args::from([
            ("instance_id".into(), json!("Survival")),
            ("path".into(), json!("mods/example.jar.disabled")),
            ("enabled".into(), json!(true)),
        ]);
        assert!(Tool::SetModEnabled.validate(&args, true).is_ok());
        args.insert("enabled".into(), json!("true"));
        assert!(Tool::SetModEnabled.validate(&args, true).is_err());
        let mut args = Args::from([
            ("instance_id".into(), json!("Survival")),
            ("group_ids".into(), json!([])),
        ]);
        assert!(Tool::SetInstanceGroups.validate(&args, false).is_ok());
        args.insert("group_ids".into(), json!(["survival", "survival"]));
        assert!(Tool::SetInstanceGroups.validate(&args, false).is_err());
        for tool in [
            Tool::InstallResourcePack,
            Tool::InstallShader,
            Tool::RemoveMod,
            Tool::SetModEnabled,
            Tool::SetModFrozen,
            Tool::CreateInstanceGroup,
            Tool::RenameInstanceGroup,
            Tool::DeleteInstanceGroup,
            Tool::SetInstanceGroupOrder,
            Tool::SetInstanceGroups,
        ] {
            assert!(tool.requires_approval(), "{tool:?}");
        }
        assert!(!Tool::ListInstanceGroups.requires_approval());
    }

    #[test]
    fn unattended_pack_tools_accept_only_a_filename_in_the_exchange_folder()
    -> anyhow::Result<()> {
        let config = tempfile::tempdir()?;
        let directory = config.path().join("mcp-packs");
        std::fs::create_dir(&directory)?;
        let args =
            BTreeMap::from([("filename".into(), json!("Survival.mrpack"))]);
        assert!(Tool::ImportModpack.validate(&args, true).is_ok());
        assert!(Tool::ImportModpack.validate(&args, false).is_err());
        assert!(
            Tool::ImportModpack
                .validate(&BTreeMap::new(), true)
                .is_err()
        );
        assert!(managed_pack_path(&directory, "Survival.mrpack").is_ok());
        for filename in [
            "../Survival.mrpack",
            "C:\\Survival.mrpack",
            "Survival.zip",
            "NUL.mrpack",
        ] {
            assert!(
                managed_pack_path(&directory, filename).is_err(),
                "{filename}"
            );
        }
        Ok(())
    }
}
