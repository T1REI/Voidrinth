import { articles as compiledArticles } from './compiled'

export * from './changelog'

export interface Article {
	html: () => Promise<string>
	title: string
	summary: string
	date: string
	slug: string
	authors: string[]
	unlisted: boolean
	thumbnail: boolean
}

export const articles: Article[] = compiledArticles
