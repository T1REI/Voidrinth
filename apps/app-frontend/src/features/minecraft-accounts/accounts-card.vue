<template>
	<AccountPickerModal ref="picker" @selected="refreshAfterChange" />
	<div
		v-if="accounts.length === 0"
		class="flex flex-col gap-3 bg-button-bg border border-solid border-surface-5 rounded-xl p-3 mt-2"
	>
		<span>{{ formatMessage(messages.notSignedIn) }}</span>
		<Button type="colored" color="brand" :disabled="loginDisabled" @click="login()">
			<LogInIcon v-if="!loginDisabled" />
			<SpinnerIcon v-else class="animate-spin" />
			{{ formatMessage(messages.addAccount) }}
		</Button>
	</div>
	<Accordion
		v-else
		class="w-full mt-2 bg-button-bg border border-solid border-surface-5 rounded-xl overflow-clip"
		button-class="button-base w-full bg-transparent px-3 py-2 border-0 cursor-pointer"
		:open-by-default="false"
	>
		<template #title>
			<div class="flex gap-2 w-full min-w-0">
				<Avatar
					v-if="!selectedAccount?.offline && !selectedAccount?.ely_by"
					size="36px"
					:src="
						selectedAccount
							? avatarUrl
							: 'https://launcher-files.modrinth.com/assets/steve_head.png'
					"
				/>
				<UserIcon v-else class="size-9 shrink-0 rounded-xl bg-surface-4 p-2 text-brand" />
				<div class="flex flex-col items-start w-full min-w-0">
					<span class="truncate w-full text-left">{{
						selectedAccount ? selectedAccount.profile.name : formatMessage(messages.selectAccount)
					}}</span>
					<span class="text-secondary text-xs">{{
						formatMessage(accountType(selectedAccount))
					}}</span>
				</div>
			</div>
		</template>
		<div class="bg-button-bg pt-1 pb-2 border-0 border-t border-solid border-surface-5">
			<template v-if="accounts.length > 0">
				<div v-for="account in accounts" :key="account.profile.id" class="flex gap-1 items-center">
					<button
						class="flex items-center flex-shrink flex-grow overflow-clip gap-2 p-2 border-0 bg-transparent cursor-pointer button-base min-w-0"
						@click="setAccount(account)"
					>
						<RadioButtonCheckedIcon
							v-if="selectedAccount && selectedAccount.profile.id === account.profile.id"
							class="w-5 h-5 text-brand shrink-0"
						/>
						<RadioButtonIcon v-else class="w-5 h-5 text-secondary shrink-0" />
						<UserIcon
							v-if="account.offline || account.ely_by"
							class="size-6 shrink-0 rounded-md bg-surface-4 p-1 text-brand"
						/>
						<Avatar v-else :src="getAccountAvatarUrl(account)" size="24px" />
						<span
							class="flex min-w-0 flex-col text-left"
							:class="
								selectedAccount && selectedAccount.profile.id === account.profile.id
									? 'text-contrast font-semibold'
									: 'text-primary'
							"
						>
							<span class="truncate">{{ account.profile.name }}</span>
							<span class="truncate text-xs font-normal text-secondary">{{
								formatMessage(accountType(account))
							}}</span>
						</span>
					</button>
					<IconButton
						v-tooltip="formatMessage(messages.removeAccount)"
						type="quiet"
						color="red"
						:label="formatMessage(messages.removeAccount)"
						class="mr-2 !bg-button-bg !text-primary ![box-shadow:var(--shadow-button)] hover:!bg-red focus-visible:!bg-red hover:!text-[var(--color-accent-contrast)] focus-visible:!text-[var(--color-accent-contrast)]"
						@click="logout(account.profile.id)"
					>
						<TrashIcon />
					</IconButton>
				</div>
			</template>
			<div class="flex flex-col gap-2 px-2 pt-2">
				<Button
					v-if="accounts.length > 0"
					class="w-full !bg-button-bg !text-primary ![box-shadow:var(--shadow-button)]"
					:disabled="loginDisabled"
					@click="login()"
				>
					<PlusIcon />
					{{ formatMessage(messages.addAccount) }}
				</Button>
			</div>
		</div>
	</Accordion>
</template>

<script setup lang="ts">
import {
	LogInIcon,
	PlusIcon,
	RadioButtonCheckedIcon,
	RadioButtonIcon,
	SpinnerIcon,
	TrashIcon,
	UserIcon,
} from '@modrinth/assets'
import {
	Accordion,
	Avatar,
	Button,
	defineMessages,
	IconButton,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, onUnmounted, ref } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'
import { remove_user, set_default_user } from '@/helpers/auth'
import type { Skin } from '@/helpers/skins'
import { get_available_skins } from '@/helpers/skins'
import {
	type MinecraftAccount,
	listMinecraftAccounts,
} from '@/platform/app-lib/minecraft-accounts/commands'
import { renderSkinHead } from '@/platform/app-lib/skins/commands'

import AccountPickerModal from './account-picker-modal.vue'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()

const emit = defineEmits<{
	change: []
}>()

const accounts = ref<MinecraftAccount[]>([])
const picker = ref<InstanceType<typeof AccountPickerModal>>()
const loginDisabled = ref(false)
const equippedSkin = ref<Skin | null>(null)
const equippedHeadUrl = ref<string>()
const selectedAccount = computed(() => accounts.value.find((account) => account.active))
let headRequest = 0
let refreshRequest = 0

async function updateHeadUrl(skin: Skin | null) {
	const request = ++headRequest
	equippedHeadUrl.value = undefined
	if (!skin) return
	const url = await renderSkinHead(skin)
	if (request === headRequest) equippedHeadUrl.value = url
}

onUnmounted(() => {
	headRequest++
	refreshRequest++
})

async function refreshValues() {
	const request = ++refreshRequest
	const userList = await listMinecraftAccounts().catch(handleError)
	if (!userList || request !== refreshRequest) return
	accounts.value = userList.sort((a, b) => a.profile.name.localeCompare(b.profile.name))
	equippedSkin.value = null
	void updateHeadUrl(null)
	if (!selectedAccount.value || selectedAccount.value.offline || selectedAccount.value.ely_by) return

	try {
		const skins = await get_available_skins()
		if (request !== refreshRequest) return
		equippedSkin.value = skins.find((skin) => skin.is_equipped) ?? null

		await updateHeadUrl(equippedSkin.value)
	} catch {
		// An unavailable skin service should not prevent switching accounts.
	}
}

async function setEquippedSkin(skin: Skin) {
	equippedSkin.value = skin

	try {
		await updateHeadUrl(skin)
	} catch (error) {
		console.warn('Failed to get head render for equipped skin:', error)
	}
}

function setLoginDisabled(value: boolean) {
	loginDisabled.value = value
}

defineExpose({
	refreshValues,
	setEquippedSkin,
	setLoginDisabled,
	login,
	loginDisabled,
})

await refreshValues()

const avatarUrl = computed(() => {
	if (equippedSkin.value?.texture_key) {
		const cachedUrl = equippedHeadUrl.value
		if (cachedUrl) {
			return cachedUrl
		}
		return `https://mc-heads.net/avatar/${equippedSkin.value.texture_key}/128`
	}
	if (selectedAccount.value?.profile?.id) {
		return `https://mc-heads.net/avatar/${selectedAccount.value.profile.id}/128`
	}
	return 'https://launcher-files.modrinth.com/assets/steve_head.png'
})

function getAccountAvatarUrl(account: MinecraftAccount) {
	if (
		account.profile.id === selectedAccount.value?.profile?.id &&
		equippedSkin.value?.texture_key
	) {
		const cachedUrl = equippedHeadUrl.value
		if (cachedUrl) {
			return cachedUrl
		}
	}
	return `https://mc-heads.net/avatar/${account.profile.id}/128`
}

async function refreshAfterChange() {
	await refreshValues()
	emit('change')
}

async function setAccount(account: MinecraftAccount) {
	try {
		await set_default_user(account.profile.id)
		await refreshAfterChange()
	} catch (error) {
		handleError(error as Error)
	}
}

async function login() {
	if (!loginDisabled.value) picker.value?.show()
}

async function logout(id: string) {
	try {
		await remove_user(id)
		await refreshAfterChange()
	} catch (error) {
		handleError(error as Error)
	}
}

useAppEvent('process', async (e) => {
	if (e.event === 'launched') {
		await refreshValues()
	}
})

function accountType(account?: Pick<MinecraftAccount, 'ely_by' | 'offline'> | null) {
	if (account?.ely_by) return messages.ely
	return account?.offline ? messages.offline : messages.microsoft
}

const messages = defineMessages({
	notSignedIn: {
		id: 'minecraft-account.not-signed-in',
		defaultMessage: 'Not signed in',
	},
	addAccount: {
		id: 'minecraft-account.add-account',
		defaultMessage: 'Add account',
	},
	removeAccount: {
		id: 'minecraft-account.remove-account',
		defaultMessage: 'Remove account',
	},
	selectAccount: {
		id: 'minecraft-account.select-account',
		defaultMessage: 'Select account',
	},
	microsoft: {
		id: 'minecraft-account.type.microsoft',
		defaultMessage: 'Microsoft account',
	},
	ely: { id: 'minecraft-account.type.ely', defaultMessage: 'Ely.by' },
	offline: {
		id: 'minecraft-account.type.offline',
		defaultMessage: 'Offline profile',
	},
})
</script>
