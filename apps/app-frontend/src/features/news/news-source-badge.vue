<script setup lang="ts">
import { NewspaperIcon } from '@modrinth/assets'

import voidrinthMark from '@/assets/voidrinth.svg?url'

import type { NewsSource } from './queries'

defineProps<{ source: NewsSource }>()

const sources = {
	modrinth: { label: 'Modrinth', class: 'modrinth' },
	voidrinth: { label: 'Voidrinth', class: 'voidrinth' },
} satisfies Record<NewsSource, { label: string; class: string }>
</script>

<template>
	<span class="inline-flex shrink-0 items-center gap-1 text-xs" :class="sources[source].class">
		<NewspaperIcon v-if="source === 'modrinth'" aria-hidden="true" class="size-3" />
		<img v-else :src="voidrinthMark" alt="" class="size-3" />
		{{ sources[source].label }}
	</span>
</template>

<style scoped>
.modrinth {
	color: light-dark(#007757, #49d8a4);
}

.voidrinth {
	color: var(--color-brand);
}
</style>
