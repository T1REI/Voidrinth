<script setup lang="ts">
import { defineMessages, NewModal, NewsArticleCard, useVIntl } from '@modrinth/ui'
import { computed, ref } from 'vue'

import releaseBanner from '@/assets/news/voidrinth-release.png'

import NewsSourceBadge from './news-source-badge.vue'

const messages = defineMessages({
	title: {
		id: 'app.news.voidrinth-release.title',
		defaultMessage: 'Voidrinth is here: a step into the future',
	},
	summary: {
		id: 'app.news.voidrinth-release.summary',
		defaultMessage: 'The first release of our Minecraft launcher for Windows.',
	},
	intro: {
		id: 'app.news.voidrinth-release.intro',
		defaultMessage:
			'Voidrinth 0.1.0 is here. We started with Modrinth App so you can keep the catalog you know, with an ad-free launcher and more ways to play.',
	},
	features: {
		id: 'app.news.voidrinth-release.features',
		defaultMessage:
			'Try the Void theme, use an Ely.by or offline account, or bring your instances and worlds over from Modrinth. Local MCP lets you connect an assistant to manage your library from the tools you already use.',
	},
	next: {
		id: 'app.news.voidrinth-release.next',
		defaultMessage:
			'This is our first step. We plan to keep up with Modrinth App releases and build the next launcher features with the community.',
	},
})

const { formatMessage } = useVIntl()
const modal = ref<InstanceType<typeof NewModal>>()
const article = computed(() => ({
	path: 'voidrinth-release-0.1.0',
	thumbnail: releaseBanner,
	title: formatMessage(messages.title),
	summary: formatMessage(messages.summary),
	date: '2026-12-06T12:00:00Z',
}))

function openArticle() {
	modal.value?.show()
}
</script>

<template>
	<NewsArticleCard :article="article" :open="openArticle">
		<template #source><NewsSourceBadge source="voidrinth" /></template>
	</NewsArticleCard>
	<NewModal ref="modal" :header="article.title" max-width="680px">
		<article class="flex flex-col gap-4 text-primary">
			<img
				:src="releaseBanner"
				alt=""
				width="1600"
				height="900"
				class="block aspect-video h-auto w-full rounded-xl object-cover"
			/>
			<NewsSourceBadge source="voidrinth" />
			<p class="m-0">{{ formatMessage(messages.intro) }}</p>
			<p class="m-0">{{ formatMessage(messages.features) }}</p>
			<p class="m-0">{{ formatMessage(messages.next) }}</p>
		</article>
	</NewModal>
</template>
