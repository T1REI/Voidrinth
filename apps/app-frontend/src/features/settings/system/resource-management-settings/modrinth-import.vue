<script setup lang="ts">
import { FolderSearchIcon, ImportIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { getErrorMessage } from '@/helpers/install'
import { restartApp } from '@/helpers/utils.js'
import {
	detectModrinth,
	importModrinth,
	inspectModrinth,
	type ModrinthSource,
} from '@/platform/app-lib/modrinth-import/commands'
import { pickDirectory } from '@/platform/dialogs'

const messages = defineMessages({
	title: {
		id: 'app.settings.modrinth-import.title',
		defaultMessage: 'Import from Modrinth',
	},
	summary: {
		id: 'app.settings.modrinth-import.summary',
		defaultMessage: 'Bring over your instances, worlds, groups, accounts, and launcher settings.',
	},
	choose: {
		id: 'app.settings.modrinth-import.choose',
		defaultMessage: 'Choose Modrinth folder',
	},
	searching: {
		id: 'app.settings.modrinth-import.searching',
		defaultMessage: 'Looking for Modrinth…',
	},
	notFound: {
		id: 'app.settings.modrinth-import.not-found',
		defaultMessage:
			'No installation found automatically. Choose the folder that contains app.db or settings.json.',
	},
	settingsPath: {
		id: 'app.settings.modrinth-import.settings-path',
		defaultMessage: 'Settings folder',
	},
	dataPath: {
		id: 'app.settings.modrinth-import.data-path',
		defaultMessage: 'Game data folder',
	},
	description: {
		id: 'app.settings.modrinth-import.description',
		defaultMessage:
			'Close Modrinth and Minecraft before copying. Voidrinth will open the imported copy after restarting. Both your original Modrinth files and your previous Voidrinth setup are kept; their libraries are not merged.',
	},
	webview: {
		id: 'app.settings.modrinth-import.webview',
		defaultMessage:
			'Web session data stays in Modrinth. Some accounts may ask you to sign in again.',
	},
	confirm: {
		id: 'app.settings.modrinth-import.confirm',
		defaultMessage: 'Copy and restart',
	},
	copying: {
		id: 'app.settings.modrinth-import.copying',
		defaultMessage: 'Copying and verifying files. This may take a while…',
	},
	ready: {
		id: 'app.settings.modrinth-import.ready',
		defaultMessage: 'The copy is ready. If this window stays open, restart Voidrinth to use it.',
	},
	failed: {
		id: 'app.settings.modrinth-import.failed',
		defaultMessage: 'Import did not finish. Both original profiles are unchanged.',
	},
	restart: {
		id: 'app.settings.modrinth-import.restart',
		defaultMessage: 'Restart Voidrinth',
	},
})

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const modal = ref<InstanceType<typeof NewModal>>()
const chosen = ref<ModrinthSource>()
const choosing = ref(false)
const restarting = ref(false)
const ready = ref(false)
const failure = ref('')
const {
	data: detected,
	isLoading,
	refetch,
} = useQuery({
	queryKey: ['modrinth-import', 'detect'],
	queryFn: detectModrinth,
	networkMode: 'always',
	enabled: false,
})
const { mutateAsync: copy, isPending: copying } = useMutation({
	mutationFn: importModrinth,
	networkMode: 'always',
})
const source = computed(() => chosen.value ?? detected.value)
const busy = computed(() => copying.value || restarting.value)

function show(event: MouseEvent) {
	modal.value?.show(event)
	if (!ready.value) void refetch()
}

async function chooseFolder() {
	choosing.value = true
	try {
		const path = await pickDirectory(formatMessage(messages.choose))
		if (path) {
			chosen.value = await inspectModrinth(path)
			failure.value = ''
		}
	} catch (error) {
		handleError(error)
	} finally {
		choosing.value = false
	}
}

async function confirm() {
	if (busy.value) return
	failure.value = ''
	try {
		if (!ready.value && source.value) {
			await copy(source.value.settingsPath)
			ready.value = true
		}
	} catch (error) {
		failure.value = getErrorMessage(error)
		return
	}
	if (!ready.value) return

	try {
		restarting.value = true
		await restartApp()
	} catch (error) {
		handleError(error)
	} finally {
		restarting.value = false
	}
}
</script>

<template>
	<section class="flex flex-col items-start gap-2.5" aria-labelledby="modrinth-import-title">
		<div class="flex flex-col gap-1">
			<h2 id="modrinth-import-title" class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
			</h2>
			<p class="m-0 text-secondary">{{ formatMessage(messages.summary) }}</p>
		</div>
		<Button @click="show">
			<ImportIcon aria-hidden="true" />
			{{ formatMessage(messages.title) }}
		</Button>
	</section>

	<NewModal
		ref="modal"
		:header="formatMessage(messages.title)"
		:disable-close="busy"
		max-width="560px"
	>
		<div class="flex flex-col items-start gap-3">
			<p class="m-0 text-secondary">{{ formatMessage(messages.description) }}</p>
			<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.webview) }}</p>
			<dl v-if="source" class="m-0 flex w-full flex-col gap-1 rounded-xl bg-surface-3 px-3 py-2">
				<dt class="text-sm font-semibold text-secondary">
					{{ formatMessage(messages.settingsPath) }}
				</dt>
				<dd class="m-0 break-all text-sm text-contrast">{{ source.settingsPath }}</dd>
				<template v-if="source.dataPath !== source.settingsPath">
					<dt class="mt-1 text-sm font-semibold text-secondary">
						{{ formatMessage(messages.dataPath) }}
					</dt>
					<dd class="m-0 break-all text-sm text-contrast">{{ source.dataPath }}</dd>
				</template>
			</dl>
			<p v-else class="m-0 text-sm text-secondary" role="status">
				{{ formatMessage(isLoading ? messages.searching : messages.notFound) }}
			</p>
			<Button v-if="!ready" :disabled="busy || choosing" @click="chooseFolder">
				<FolderSearchIcon aria-hidden="true" />
				{{ formatMessage(messages.choose) }}
			</Button>
			<p v-if="copying || ready" class="m-0 text-sm text-contrast" role="status">
				{{ formatMessage(copying ? messages.copying : messages.ready) }}
			</p>
			<Admonition
				v-if="failure"
				class="w-full"
				role="alert"
				type="critical"
				:header="formatMessage(messages.failed)"
			>
				<p class="m-0 break-words text-sm">{{ failure }}</p>
			</Admonition>
		</div>

		<template #actions>
			<div class="flex flex-wrap justify-end gap-2">
				<Button type="outlined" :disabled="busy" @click="modal?.hide()">
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="busy || choosing || !source"
					@click="confirm"
				>
					{{ formatMessage(ready ? messages.restart : messages.confirm) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
