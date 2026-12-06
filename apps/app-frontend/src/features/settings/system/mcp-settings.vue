<script setup lang="ts">
import { CopyIcon, RefreshCwIcon, TriangleAlertIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	Input,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, useId, watch } from 'vue'

import {
	getMcpConnection,
	getMcpStatus,
	type McpPreferences,
	saveMcpPreferences,
} from '@/platform/app-lib/mcp/commands'

const { formatMessage, locale } = useVIntl()
const { handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const portId = useId()
const dangerDescriptionId = useId()
const draft = ref<McpPreferences>()
const copied = ref(false)
const key = ['mcp', 'status'] as const

const messages = defineMessages({
	title: { id: 'app.mcp.title', defaultMessage: 'Model Context Protocol' },
	description: {
		id: 'app.mcp.description',
		defaultMessage:
			'Connect a local assistant to Voidrinth. Changes and access to logs require confirmation by default.',
	},
	enabled: { id: 'app.mcp.enabled', defaultMessage: 'Enable local MCP server' },
	dangerMode: { id: 'app.mcp.danger-mode', defaultMessage: 'Danger Mode' },
	dangerHelp: {
		id: 'app.mcp.danger-help',
		defaultMessage:
			'Skip launcher confirmations for all MCP tools. Anyone with the connection token can change files, control the game, or read logs without asking.',
	},
	dangerActive: { id: 'app.mcp.danger-active', defaultMessage: 'Danger Mode is active' },
	packFolder: {
		id: 'app.mcp.pack-folder',
		defaultMessage: 'MCP pack folder for importing and exporting .mrpack files:',
	},
	port: { id: 'app.mcp.port', defaultMessage: 'Local port' },
	save: { id: 'app.mcp.save', defaultMessage: 'Apply settings' },
	copy: { id: 'app.mcp.copy', defaultMessage: 'Copy connection JSON' },
	copied: { id: 'app.mcp.copied', defaultMessage: 'Copied' },
	rotate: { id: 'app.mcp.rotate', defaultMessage: 'Reset connection token' },
	rotateHint: {
		id: 'app.mcp.rotate-hint',
		defaultMessage:
			'After resetting the token, copy the connection JSON again to reconnect your assistant.',
	},
	activity: { id: 'app.mcp.activity', defaultMessage: 'Activity this session' },
	empty: { id: 'app.mcp.empty', defaultMessage: 'No tool calls yet.' },
	loading: { id: 'app.mcp.loading', defaultMessage: 'Loading MCP settings…' },
	retry: { id: 'app.mcp.retry', defaultMessage: 'Could not load MCP settings. Retry' },
	outcome: {
		id: 'app.mcp.outcome',
		defaultMessage:
			'{status, select, awaiting_approval {Awaiting approval} denied {Denied} failed {Failed} blocked {Blocked} other {Completed}}',
	},
})

const status = useQuery({
	queryKey: key,
	queryFn: getMcpStatus,
	networkMode: 'always',
	refetchInterval: (query) => (query.state.data?.endpoint ? 2000 : false),
})
watch(
	status.data,
	(next) => {
		if (next && !draft.value) draft.value = { ...next.preferences }
	},
	{ immediate: true },
)

const save = useMutation({
	mutationFn: ({
		preferences,
		rotate = false,
	}: {
		preferences: McpPreferences
		rotate?: boolean
	}) => saveMcpPreferences(preferences, rotate),
	networkMode: 'always',
	onSuccess: (next) => {
		queryClient.setQueryData(key, next)
		draft.value = { ...next.preferences }
		copied.value = false
	},
	onError: handleError,
})

const port = computed({
	get: () => String(draft.value?.port || ''),
	set: (value) => {
		if (draft.value) draft.value.port = Number(value)
	},
})
const validPort = computed(
	() =>
		draft.value &&
		Number.isInteger(draft.value.port) &&
		draft.value.port >= 1024 &&
		draft.value.port <= 65535,
)
const dirty = computed(
	() => JSON.stringify(draft.value) !== JSON.stringify(status.data.value?.preferences),
)
const copy = useMutation({
	mutationFn: async () =>
		navigator.clipboard.writeText(JSON.stringify(await getMcpConnection(), null, 2)),
	networkMode: 'always',
	onSuccess: () => {
		copied.value = true
	},
	onError: handleError,
})
</script>

<template>
	<div v-if="draft && status.data.value" class="flex flex-col gap-5">
		<div>
			<h2 class="m-0 text-xl font-semibold text-contrast">{{ formatMessage(messages.title) }}</h2>
			<p class="mb-0 mt-2 text-secondary">{{ formatMessage(messages.description) }}</p>
		</div>
		<form class="flex flex-col gap-4" @submit.prevent="save.mutate({ preferences: draft })">
			<label class="flex items-center justify-between gap-4 rounded-xl bg-surface-3 p-3">
				<span class="font-semibold">{{ formatMessage(messages.enabled) }}</span>
				<Toggle v-model="draft.enabled" :disabled="save.isPending.value" />
			</label>
			<div
				class="flex flex-col gap-2 rounded-xl bg-surface-3 p-3"
				:class="{ 'ring-1 ring-red': draft.dangerMode }"
			>
				<label class="flex items-center justify-between gap-4">
					<span class="flex items-center gap-2 font-semibold text-contrast">
						<TriangleAlertIcon class="size-5 text-red" />
						{{ formatMessage(messages.dangerMode) }}
					</span>
					<Toggle
						v-model="draft.dangerMode"
						:aria-describedby="dangerDescriptionId"
						:disabled="save.isPending.value"
					/>
				</label>
				<p :id="dangerDescriptionId" class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.dangerHelp) }}
				</p>
				<div
					v-if="status.data.value.endpoint && status.data.value.preferences.dangerMode"
					class="flex flex-col gap-1 text-sm"
				>
					<span class="font-semibold text-red" role="status">
						{{ formatMessage(messages.dangerActive) }}
					</span>
					<span class="text-secondary">{{ formatMessage(messages.packFolder) }}</span>
					<code class="select-text break-all">{{ status.data.value.packDirectory }}</code>
				</div>
			</div>
			<div class="flex flex-wrap items-end gap-3">
				<div class="flex flex-col gap-1">
					<label :for="portId" class="text-sm font-semibold">{{
						formatMessage(messages.port)
					}}</label>
					<Input :id="portId" v-model="port" inputmode="numeric" :disabled="save.isPending.value" />
				</div>
				<Button
					native-type="submit"
					type="colored"
					color="brand"
					:disabled="
						!validPort || (!dirty && !status.data.value.startupError) || save.isPending.value
					"
				>
					{{ formatMessage(messages.save) }}
				</Button>
			</div>
			<p v-if="status.data.value.startupError" class="m-0 text-red" role="alert">
				{{ status.data.value.startupError }}
			</p>
			<div
				v-if="status.data.value.endpoint"
				class="flex flex-col gap-3 rounded-xl bg-surface-3 p-3"
			>
				<code class="break-all select-text">{{ status.data.value.endpoint }}</code>
				<div class="flex flex-wrap gap-2">
					<Button :disabled="copy.isPending.value" @click="copy.mutate()">
						<CopyIcon />
						{{ formatMessage(copied ? messages.copied : messages.copy) }}
					</Button>
					<Button
						:disabled="save.isPending.value || dirty"
						@click="save.mutate({ preferences: draft, rotate: true })"
					>
						<RefreshCwIcon />
						{{ formatMessage(messages.rotate) }}
					</Button>
				</div>
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.rotateHint) }}</p>
			</div>
		</form>
		<div>
			<h3 class="m-0 text-base text-contrast">{{ formatMessage(messages.activity) }}</h3>
			<p v-if="!status.data.value.history.length" class="mb-0 text-secondary">
				{{ formatMessage(messages.empty) }}
			</p>
			<ul v-else class="max-h-64 list-none space-y-2 overflow-auto p-0">
				<li
					v-for="(entry, index) in status.data.value.history"
					:key="`${entry.at}-${index}`"
					class="flex flex-wrap justify-between gap-2 rounded-lg bg-surface-3 p-2 text-sm"
				>
					<code>{{ entry.tool }}</code>
					<span>{{ formatMessage(messages.outcome, { status: entry.status }) }}</span>
					<time :datetime="entry.at" class="text-secondary">{{
						new Date(entry.at).toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' })
					}}</time>
				</li>
			</ul>
		</div>
	</div>
	<Button v-else-if="status.isError.value" @click="status.refetch()">{{
		formatMessage(messages.retry)
	}}</Button>
	<p v-else role="status">{{ formatMessage(messages.loading) }}</p>
</template>
