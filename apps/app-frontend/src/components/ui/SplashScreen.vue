<script setup lang="ts">
import { defineMessages, injectLoadingState, useVIntl } from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import VoidArt from '@/app/shell/void-art/void-art.vue'
import { useAppEvent } from '@/composables/use-app-event'
import { debugStartup } from '@/helpers/startup-debug'

const { formatMessage } = useVIntl()
const messages = defineMessages({
	loading: {
		id: 'app.splash.loading',
		defaultMessage: 'Starting Voidrinth…',
	},
	movingAppDirectory: {
		id: 'app.splash.moving-app-directory',
		defaultMessage: 'Moving your app directory...',
	},
})

const loading = injectLoadingState()
const doneLoading = ref(false)
const directoryMoveFraction = ref<number | null>(null)
const progress = computed(() =>
	directoryMoveFraction.value === null
		? undefined
		: Math.round(Math.min(1, Math.max(0, directoryMoveFraction.value)) * 100),
)
const message = computed(() =>
	formatMessage(progress.value === undefined ? messages.loading : messages.movingAppDirectory),
)

const minDisplayMs = 500
const mountedAt = performance.now()
let dismissTimer: ReturnType<typeof setTimeout> | undefined

onMounted(() => debugStartup('Splash mounted'))
onUnmounted(() => clearTimeout(dismissTimer))

function onAfterLeave() {
	debugStartup('Splash fade completed', { displayedMs: performance.now() - mountedAt })
	loading.setEnabled(true)
}

watch(
	[loading.barEnabled, loading.pending],
	([enabled, pending]) => {
		clearTimeout(dismissTimer)
		if (enabled || pending) return

		dismissTimer = setTimeout(
			() => {
				if (!loading.pending.value) doneLoading.value = true
			},
			Math.max(0, minDisplayMs - (performance.now() - mountedAt)),
		)
	},
	{ immediate: true },
)

useAppEvent('loading', (event) => {
	if (event.event.type === 'directory_move') {
		directoryMoveFraction.value = event.fraction ?? null
	}
})
</script>

<template>
	<Transition name="splash-fade" @after-leave="onAfterLeave">
		<div v-if="!doneLoading" class="splash-screen" data-tauri-drag-region>
			<VoidArt class="splash-art" variant="splash" />
			<p class="splash-wordmark">Voidrinth</p>
			<div class="splash-track" role="progressbar" :aria-label="message" :aria-valuenow="progress">
				<div
					class="splash-fill"
					:class="{ 'splash-fill-indeterminate': progress === undefined }"
					:style="progress === undefined ? undefined : { width: progress + '%' }"
				/>
			</div>
			<p class="splash-status" role="status">{{ message }}</p>
		</div>
	</Transition>
</template>

<style scoped>
.splash-screen {
	position: fixed;
	inset: 0;
	z-index: 10000;
	display: flex;
	flex-direction: column;
	align-items: center;
	justify-content: center;
	padding: 1.5rem;
	background:
		radial-gradient(ellipse at center, var(--color-brand-highlight), transparent 60%),
		var(--surface-1);
	color: var(--color-contrast);
}

.splash-art {
	margin-bottom: 0.5rem;
}

.splash-wordmark {
	margin: 0;
	font-size: clamp(1.75rem, 5vmin, 2.5rem);
	font-weight: 650;
	line-height: 1.12;
	letter-spacing: -0.05em;
}

.splash-track {
	width: min(75%, 13rem);
	height: 0.25rem;
	margin-top: 1.25rem;
	overflow: hidden;
	border-radius: 1rem;
	background: var(--surface-4);
}

.splash-fill {
	height: 100%;
	border-radius: inherit;
	background: var(--loading-bar-gradient);
	transition: width 0.2s ease;
}

.splash-fill-indeterminate {
	width: 42%;
	animation: splash-scan 1.8s cubic-bezier(0.5, 0, 0.5, 1) infinite;
}

.splash-status {
	margin: 0.75rem 0 0;
	color: var(--color-secondary);
	font-size: 0.875rem;
	text-align: center;
}

.splash-fade-leave-active {
	transition: opacity 0.25s ease;
}

.splash-fade-leave-to {
	opacity: 0;
}

@keyframes splash-scan {
	from {
		transform: translateX(-105%);
	}
	to {
		transform: translateX(245%);
	}
}

@media (prefers-reduced-motion: reduce) {
	.splash-fade-leave-active,
	.splash-fill {
		transition: none;
	}

	.splash-fill-indeterminate {
		margin-inline: auto;
		animation: none;
	}
}
</style>
