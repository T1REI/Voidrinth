import { invoke } from '@tauri-apps/api/core'

export interface McpPreferences {
	enabled: boolean
	dangerMode: boolean
	port: number
}

export interface McpStatus {
	preferences: McpPreferences
	endpoint?: string
	packDirectory: string
	startupError?: string
	history: { at: string; tool: string; status: string }[]
}

export function getMcpStatus(): Promise<McpStatus> {
	return invoke('plugin:mcp|mcp_status')
}

export function saveMcpPreferences(
	preferences: McpPreferences,
	rotateToken = false,
): Promise<McpStatus> {
	return invoke('plugin:mcp|mcp_save', { preferences, rotateToken })
}

export function getMcpConnection(): Promise<object> {
	return invoke('plugin:mcp|mcp_connection')
}
