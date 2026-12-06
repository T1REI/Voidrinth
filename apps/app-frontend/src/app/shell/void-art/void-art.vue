<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'

import markUrl from '@/assets/voidrinth.svg?url'
import { useTheme } from '@/composables/use-theme'
import { debugStartup } from '@/helpers/startup-debug'

import { createVoidArtRenderer, type VoidArtVariant } from './renderer'

const props = withDefaults(defineProps<{ variant?: VoidArtVariant }>(), { variant: 'welcome' })
const canvas = ref<HTMLCanvasElement | null>(null)
const rendered = ref(false)
const theme = useTheme()
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)')

let context: WebGL2RenderingContext | null = null
let renderer: ReturnType<typeof createVoidArtRenderer> | undefined
let mark: HTMLImageElement | undefined
let element: HTMLCanvasElement | undefined
let intersection: IntersectionObserver | undefined
let resize: ResizeObserver | undefined
let visible = false
let frame = 0
let previousFrame = 0
let elapsed = 1.8
let cssWidth = 0
let cssHeight = 0
let unmounted = false

function stop() {
	cancelAnimationFrame(frame)
	frame = 0
	previousFrame = 0
}

function draw(now: number) {
	frame = 0
	if (!renderer || !element || !visible || document.hidden || !cssHeight || !cssWidth) return

	const pixelBudget = props.variant === 'library' ? 360_000 : 150_000
	const scale = Math.min(devicePixelRatio, 1.5, Math.sqrt(pixelBudget / (cssWidth * cssHeight)))
	const width = Math.max(1, Math.round(cssWidth * scale))
	const height = Math.max(1, Math.round(cssHeight * scale))
	if (element.width !== width || element.height !== height || !rendered.value) {
		element.width = width
		element.height = height
		renderer.resize(width, height, cssHeight)
	}

	if (previousFrame && !reducedMotion.matches) {
		elapsed += Math.min((now - previousFrame) / 1000, 0.05)
	}
	renderer.draw(width, height, reducedMotion.matches ? 1.8 : elapsed)
	if (props.variant === 'splash' && !rendered.value) {
		debugStartup('Splash WebGL frame rendered', { width, height })
	}
	rendered.value = true
	previousFrame = now
	if (!reducedMotion.matches) frame = requestAnimationFrame(draw)
}

function refresh() {
	stop()
	if (renderer && visible && !document.hidden) frame = requestAnimationFrame(draw)
}

function resetRenderer() {
	stop()
	renderer?.dispose()
	renderer = undefined
	rendered.value = false
}

function applyAccent() {
	if (!renderer || !element) return
	const channels = getComputedStyle(element)
		.color.match(/[\d.]+/g)
		?.map(Number)
	if (channels && channels.length >= 3) {
		renderer.setAccent(channels[0], channels[1], channels[2])
	}
	refresh()
}

function initialize() {
	if (unmounted || !theme.advancedRendering || !mark || !element || renderer || !visible) return

	try {
		context ??= element.getContext('webgl2', {
			alpha: true,
			antialias: false,
			depth: false,
			stencil: false,
			premultipliedAlpha: true,
			powerPreference: 'low-power',
		})
		if (!context || context.isContextLost()) return
		renderer = createVoidArtRenderer(context, mark, props.variant)
		applyAccent()
	} catch (error) {
		console.warn('Void art is unavailable:', error)
	}
}

function onContextLost(event: Event) {
	event.preventDefault()
	resetRenderer()
}

watch(
	() => theme.advancedRendering,
	(enabled) => {
		if (enabled) initialize()
		else resetRenderer()
	},
)

watch(() => theme.active, applyAccent, { flush: 'post' })

onMounted(async () => {
	if (!canvas.value) return
	element = canvas.value
	resize = new ResizeObserver(([entry]) => {
		cssWidth = entry.contentRect.width
		cssHeight = entry.contentRect.height
		refresh()
	})
	resize.observe(element)
	intersection = new IntersectionObserver(([entry]) => {
		visible = entry.isIntersecting
		initialize()
		refresh()
	})
	intersection.observe(element)
	document.addEventListener('visibilitychange', refresh)
	reducedMotion.addEventListener('change', refresh)
	element.addEventListener('webglcontextlost', onContextLost)
	element.addEventListener('webglcontextrestored', initialize)

	const image = new Image()
	image.src = markUrl
	try {
		await image.decode()
		mark = image
		initialize()
	} catch {
		return
	}
})

onUnmounted(() => {
	unmounted = true
	resetRenderer()
	intersection?.disconnect()
	resize?.disconnect()
	document.removeEventListener('visibilitychange', refresh)
	reducedMotion.removeEventListener('change', refresh)
	element?.removeEventListener('webglcontextlost', onContextLost)
	element?.removeEventListener('webglcontextrestored', initialize)
	context?.getExtension('WEBGL_lose_context')?.loseContext()
})
</script>

<template>
	<div
		class="void-art"
		:class="{ 'void-art-library': variant === 'library', 'void-art-splash': variant === 'splash' }"
		aria-hidden="true"
	>
		<span v-show="!rendered" class="fallback-mark" :style="{ maskImage: `url(${markUrl})` }" />
		<canvas ref="canvas" :class="{ rendered }" />
	</div>
</template>

<style scoped>
.void-art {
	position: relative;
	display: grid;
	width: 100%;
	place-items: center;
	isolation: isolate;
	pointer-events: none;
	color: var(--color-brand);
}

.void-art::before {
	position: absolute;
	inset: 4% 12%;
	z-index: -1;
	background: radial-gradient(ellipse, var(--color-brand-highlight), transparent 70%);
	content: '';
}

.void-art-library {
	position: absolute;
	inset: 9rem 0 auto;
	z-index: -1;
	height: max(0px, calc(100vh - var(--top-bar-height) - 9rem));
}

.void-art-library::before {
	content: none;
}

.void-art-splash {
	width: clamp(9rem, 25vmin, 13rem);
	aspect-ratio: 1;
}

.void-art-splash::before {
	content: none;
}

.void-art-splash .fallback-mark {
	height: 96%;
}

.void-art-splash canvas {
	position: absolute;
	inset: 0;
	background: transparent;
}

.void-art-library .fallback-mark {
	height: 40%;
	opacity: 0.13;
}

.fallback-mark {
	height: 87%;
	max-width: 100%;
	position: absolute;
	aspect-ratio: 1;
	mask: center / contain no-repeat;
	background: var(--loading-bar-gradient);
}

canvas {
	display: block;
	width: 100%;
	height: 100%;
	min-height: 0;
	opacity: 0;
}

canvas.rendered {
	opacity: 1;
}
</style>
