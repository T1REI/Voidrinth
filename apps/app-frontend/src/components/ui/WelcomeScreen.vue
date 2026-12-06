<script setup lang="ts">
import { CircleSlashIcon, ImportIcon, PlusIcon } from '@modrinth/assets'
import { Button, defineMessages, IntlFormatted, SplitButton, useVIntl } from '@modrinth/ui'
import { computed, inject, onMounted, onUnmounted, ref } from 'vue'

import VoidArt from '@/app/shell/void-art/void-art.vue'

const showCreationModal = inject<() => void>('showCreationModal')
const showImportModal = inject<() => void>('showImportModal')

const emit = defineEmits<{
	skip: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	welcomeTitle: {
		id: 'app.welcome-screen.title',
		defaultMessage: 'Welcome to Voidrinth',
	},
	welcomeDescription: {
		id: 'app.welcome-screen.description',
		defaultMessage: 'Ready to start playing?',
	},
	createInstance: {
		id: 'app.welcome-screen.create-instance',
		defaultMessage: 'Create an instance',
	},
	moreOptions: {
		id: 'app.welcome-screen.more-options',
		defaultMessage: 'More options',
	},
	skip: {
		id: 'app.welcome-screen.skip',
		defaultMessage: 'Skip',
	},
	quickCreateHint: {
		id: 'app.welcome-screen.quick-create-hint',
		defaultMessage: 'Press <shortcut>N</shortcut> to quick create an instance',
	},
	importPrompt: {
		id: 'app.welcome-screen.import-prompt',
		defaultMessage: 'Escaping another launcher?',
	},
	importFromLauncher: {
		id: 'app.welcome-screen.import-from-launcher',
		defaultMessage: 'Import from launcher',
	},
})

const offline = ref(!navigator.onLine)

const createOptions = computed(() => [
	{
		id: 'skip',
		label: formatMessage(messages.skip),
		icon: CircleSlashIcon,
		action: () => emit('skip'),
	},
])

function handleOffline() {
	offline.value = true
}

function handleOnline() {
	offline.value = false
}

function handleQuickCreate(event: KeyboardEvent) {
	const target = event.target as HTMLElement | null
	if (
		event.key.toLowerCase() !== 'n' ||
		event.repeat ||
		event.metaKey ||
		event.ctrlKey ||
		event.altKey ||
		target?.isContentEditable ||
		['INPUT', 'TEXTAREA', 'SELECT'].includes(target?.tagName ?? '')
	) {
		return
	}

	if (!offline.value) {
		event.preventDefault()
		showCreationModal?.()
	}
}

onMounted(() => {
	window.addEventListener('offline', handleOffline)
	window.addEventListener('online', handleOnline)
	window.addEventListener('keydown', handleQuickCreate)
})

onUnmounted(() => {
	window.removeEventListener('offline', handleOffline)
	window.removeEventListener('online', handleOnline)
	window.removeEventListener('keydown', handleQuickCreate)
})
</script>

<template>
	<div class="welcome-screen flex min-h-full flex-col px-4 pb-6 pt-6 sm:px-6">
		<div class="welcome-main flex grow items-center justify-center">
			<div class="flex w-full flex-col items-center gap-5">
				<VoidArt class="welcome-art" />
				<div class="flex flex-col items-center gap-2">
					<h1
						class="m-0 flex items-center gap-2 text-center text-[clamp(1.5rem,3.5vw,2.75rem)] font-semibold leading-tight tracking-tight text-contrast"
					>
						{{ formatMessage(messages.welcomeTitle) }}
					</h1>
					<p class="m-0 text-center text-base leading-6 text-primary">
						{{ formatMessage(messages.welcomeDescription) }}
					</p>
				</div>
				<div class="flex max-w-full flex-col items-center gap-4">
					<SplitButton
						type="colored"
						color="brand"
						size="lg"
						class="!shadow-none"
						:options="createOptions"
						:menu-label="formatMessage(messages.moreOptions)"
						:primary-disabled="offline"
						@click="showCreationModal?.()"
					>
						<PlusIcon />
						{{ formatMessage(messages.createInstance) }}
					</SplitButton>
					<span
						class="flex flex-wrap justify-center items-center gap-1 text-center text-sm leading-5 text-secondary"
					>
						<IntlFormatted :message-id="messages.quickCreateHint">
							<template #shortcut="{ children }">
								<kbd
									class="inline-flex h-5 min-w-5 items-center justify-center rounded-md border border-solid border-surface-5 bg-button-bg px-1 text-xs font-normal leading-4 text-primary"
								>
									<component :is="() => children" />
								</kbd>
							</template>
						</IntlFormatted>
					</span>
				</div>
			</div>
		</div>
		<div
			class="welcome-import mx-auto flex max-w-full flex-wrap items-center justify-center gap-x-3 gap-y-2 px-3 py-2 text-sm leading-5 text-secondary"
		>
			<span>{{ formatMessage(messages.importPrompt) }}</span>
			<Button size="sm" class="!font-medium" :disabled="offline" @click="showImportModal?.()">
				<ImportIcon />
				{{ formatMessage(messages.importFromLauncher) }}
			</Button>
		</div>
	</div>
</template>

<style scoped>
.welcome-screen {
	gap: clamp(1rem, 4vh, 2.5rem);
	background: radial-gradient(
		ellipse at 50% 30%,
		var(--welcome-ambient, transparent),
		transparent 60%
	);
}

.welcome-art {
	width: min(100%, 38rem);
	height: clamp(8rem, 30vh, 14rem);
}

.welcome-import {
	border-top: 1px solid var(--color-button-border);
}
</style>
