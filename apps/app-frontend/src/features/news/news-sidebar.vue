<script setup lang="ts">
import { NewspaperIcon } from '@modrinth/assets'
import { ButtonLink, defineMessages, NewsArticleCard, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { watch } from 'vue'

import NewsSourceBadge from './news-source-badge.vue'
import { newsArticlesQueryOptions } from './queries'
import ReleaseNews from './release-news.vue'

const { formatMessage } = useVIntl()
const messages = defineMessages({
	news: {
		id: 'app.news.title',
		defaultMessage: 'News',
	},
	viewAllNews: {
		id: 'app.news.view-all',
		defaultMessage: 'More from Modrinth',
	},
})

const { data: news, error } = useQuery({
	...newsArticlesQueryOptions(),
	select: (articles) => articles.slice(0, 3),
})

watch(error, (error) => {
	if (error) console.error('Failed to fetch news articles', error)
})
</script>

<template>
	<div class="p-4 flex flex-col items-center">
		<h3 class="m-0 mb-4 w-full text-left text-base font-medium text-primary">
			{{ formatMessage(messages.news) }}
		</h3>
		<div class="space-y-4 flex flex-col items-center w-full">
			<ReleaseNews />
			<NewsArticleCard v-for="item in news" :key="item.path" :article="item" class="w-full">
				<template #source><NewsSourceBadge :source="item.source" /></template>
			</NewsArticleCard>
			<ButtonLink
				type="colored"
				color="brand"
				size="xl"
				href="https://modrinth.com/news"
				target="_blank"
				class="my-4"
			>
				<NewspaperIcon />
				{{ formatMessage(messages.viewAllNews) }}
			</ButtonLink>
		</div>
	</div>
</template>
