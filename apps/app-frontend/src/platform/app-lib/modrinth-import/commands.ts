import { invoke } from '@tauri-apps/api/core'

export interface ModrinthSource {
	settingsPath: string
	dataPath: string
}

export function detectModrinth() {
	return invoke<ModrinthSource | null>('plugin:import|detect_modrinth')
}

export function inspectModrinth(path: string) {
	return invoke<ModrinthSource>('plugin:import|inspect_modrinth', { path })
}

export function importModrinth(path: string) {
	return invoke<void>('plugin:import|import_modrinth', { path })
}
