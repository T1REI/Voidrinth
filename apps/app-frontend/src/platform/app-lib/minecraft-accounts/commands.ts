import { invoke } from '@tauri-apps/api/core'

export interface MinecraftAccount {
	profile: {
		id: string
		name: string
	}
	offline: boolean
	ely_by: boolean
	active: boolean
}

export function signInEly(
	username: string,
	password: string,
	otp?: string,
): Promise<{ status: 'signed_in' | 'two_factor_required' | 'invalid_credentials' }> {
	return invoke('plugin:auth|sign_in_ely', { username, password, otp })
}

export function listMinecraftAccounts(): Promise<MinecraftAccount[]> {
	return invoke('plugin:auth|get_users')
}

export function createOfflineMinecraftAccount(name: string): Promise<string | null> {
	return invoke('plugin:auth|create_offline_user', { name })
}
