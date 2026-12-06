<script setup lang="ts">
import { LogInIcon, PlusIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref, useId } from 'vue'

import ElySignIn from './ely-sign-in.vue'

import { handleSevereError } from '@/composables/use-error.js'
import { login } from '@/helpers/auth'
import { createOfflineMinecraftAccount } from '@/platform/app-lib/minecraft-accounts/commands'

const emit = defineEmits<{ selected: [] }>()
const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const modal = ref<InstanceType<typeof NewModal>>()
const nameId = useId()
const showEly = ref(false)
const elyBusy = ref(false)
const name = ref('')
const pending = ref<'microsoft' | 'offline'>()
const failure = ref<'invalidName' | 'duplicateName'>()
const validName = computed(() => /^[A-Za-z0-9_]{3,16}$/.test(name.value))

const messages = defineMessages({
	title: { id: 'minecraft-account.picker.title', defaultMessage: 'Add a Minecraft account' },
	microsoft: { id: 'minecraft-account.picker.microsoft', defaultMessage: 'Sign in with Microsoft' },
	microsoftHint: {
		id: 'minecraft-account.picker.microsoft-hint',
		defaultMessage: 'Use your Minecraft profile, skins, Realms, and servers that verify accounts.',
	},
	ely: { id: 'minecraft-account.picker.ely', defaultMessage: 'Sign in with Ely.by' },
	offline: { id: 'minecraft-account.picker.offline', defaultMessage: 'Offline profile' },
	offlineHint: {
		id: 'minecraft-account.picker.offline-hint',
		defaultMessage:
			'Play locally with a username. Realms and servers that verify accounts require Microsoft.',
	},
	name: { id: 'minecraft-account.picker.name', defaultMessage: 'Minecraft username' },
	invalidName: {
		id: 'minecraft-account.picker.invalid-name',
		defaultMessage: 'Use 3 to 16 letters (A–Z), numbers, or underscores.',
	},
	duplicateName: {
		id: 'minecraft-account.picker.duplicate-name',
		defaultMessage: 'An offline profile with this username already exists.',
	},
	createOffline: {
		id: 'minecraft-account.picker.create-offline',
		defaultMessage: 'Create offline profile',
	},
})

function show() {
	if (pending.value || elyBusy.value) return
	name.value = ''
	showEly.value = false
	failure.value = undefined
	modal.value?.show()
}

function complete() {
	modal.value?.hide()
	emit('selected')
}

async function addMicrosoft() {
	if (pending.value || elyBusy.value) return
	pending.value = 'microsoft'
	try {
		if (await login()) complete()
	} catch (error) {
		handleSevereError(error)
	} finally {
		pending.value = undefined
	}
}

async function addOffline() {
	if (pending.value || elyBusy.value) return
	if (!validName.value) {
		failure.value = 'invalidName'
		return
	}
	pending.value = 'offline'
	try {
		if (await createOfflineMinecraftAccount(name.value)) complete()
		else failure.value = 'duplicateName'
	} catch (error) {
		handleError(error as Error)
	} finally {
		pending.value = undefined
	}
}

defineExpose({ show })
</script>

<template>
	<NewModal ref="modal" :header="formatMessage(messages.title)" max-width="480px">
		<div class="flex flex-col gap-5">
			<div class="flex flex-col gap-2">
				<Button
					type="colored"
					color="brand"
					size="lg"
					:disabled="!!pending || elyBusy"
					@click="addMicrosoft"
				>
					<SpinnerIcon v-if="pending === 'microsoft'" class="animate-spin" />
					<LogInIcon v-else />
					{{ formatMessage(messages.microsoft) }}
				</Button>
				<p class="m-0 text-sm leading-5 text-secondary">
					{{ formatMessage(messages.microsoftHint) }}
				</p>
			</div>
			<div class="flex flex-col gap-3 border-0 border-t border-solid border-surface-4 pt-4">
				<Button
					size="lg"
					:disabled="!!pending || elyBusy"
					:aria-expanded="showEly"
					@click="showEly = !showEly"
				>
					<LogInIcon class="text-[var(--color-blue)]" />
					{{ formatMessage(messages.ely) }}
				</Button>
				<ElySignIn v-if="showEly" @selected="complete" @busy="elyBusy = $event" />
			</div>
			<form
				class="flex flex-col gap-3 border-0 border-t border-solid border-surface-4 pt-4"
				novalidate
				@submit.prevent="addOffline"
			>
				<div class="flex flex-col gap-1">
					<h3 class="m-0 text-base font-semibold text-contrast">
						{{ formatMessage(messages.offline) }}
					</h3>
					<p class="m-0 text-sm leading-5 text-secondary">
						{{ formatMessage(messages.offlineHint) }}
					</p>
				</div>
				<div class="flex flex-col gap-1.5">
					<label :for="nameId" class="text-sm font-semibold text-primary">{{
						formatMessage(messages.name)
					}}</label>
					<Input
						:id="nameId"
						v-model="name"
						autocomplete="off"
						autocapitalize="off"
						:spellcheck="false"
						:disabled="!!pending || elyBusy"
						:error="!!failure"
						:aria-describedby="`${nameId}-hint`"
						wrapper-class="w-full"
						@update:model-value="failure = undefined"
					/>
					<p
						:id="`${nameId}-hint`"
						class="m-0 text-xs leading-5"
						:class="failure ? 'text-red' : 'text-secondary'"
						aria-live="polite"
					>
						{{ formatMessage(messages[failure ?? 'invalidName']) }}
					</p>
				</div>
				<Button native-type="submit" :disabled="!!pending || elyBusy">
					<SpinnerIcon v-if="pending === 'offline'" class="animate-spin" />
					<PlusIcon v-else />
					{{ formatMessage(messages.createOffline) }}
				</Button>
			</form>
		</div>
	</NewModal>
</template>
