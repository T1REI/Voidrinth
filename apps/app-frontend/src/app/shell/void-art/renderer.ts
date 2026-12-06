import fragmentSource from './void-art.frag.glsl?raw'
import vertexSource from './void-art.vert.glsl?raw'

function compile(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
	const shader = gl.createShader(type)
	if (!shader) throw new Error('Could not allocate a shader')

	gl.shaderSource(shader, source)
	gl.compileShader(shader)
	if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader

	const message = gl.getShaderInfoLog(shader)
	gl.deleteShader(shader)
	throw new Error(message || 'Void art shader could not be compiled')
}

function link(gl: WebGL2RenderingContext): WebGLProgram {
	const program = gl.createProgram()
	if (!program) throw new Error('Could not allocate a shader program')

	try {
		for (const [type, source] of [
			[gl.VERTEX_SHADER, vertexSource],
			[gl.FRAGMENT_SHADER, fragmentSource],
		] as const) {
			const shader = compile(gl, type, source)
			gl.attachShader(program, shader)
			gl.deleteShader(shader)
		}

		gl.linkProgram(program)
		if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
			throw new Error(gl.getProgramInfoLog(program) || 'Void art could not be linked')
		}
		return program
	} catch (error) {
		gl.deleteProgram(program)
		throw error
	}
}

const trailOffsets = [0, 0.32, 0.64]

function positionOrbs(orbs: Float32Array, time: number, aspect: number) {
	const lane = Math.min(0.98, Math.max(0.44, aspect * 0.34))
	for (let trail = 0; trail < trailOffsets.length; trail++) {
		const t = time - trailOffsets[trail]
		for (let side = 0; side < 2; side++) {
			const direction = side === 0 ? -1 : 1
			const phase = side * 2.38
			const tempo = t * (0.54 + side * 0.065) + 0.72 * Math.sin(t * 0.31 + phase)
			const separation = 0.105 + 0.087 * Math.sin(tempo * 0.84 + phase)
			const x = direction * lane + 0.072 * Math.cos(tempo * 0.79 + phase)
			const y = 0.047 * Math.sin(tempo * 0.72 + phase)
			for (let orb = 0; orb < 3; orb++) {
				const angle = tempo + (orb * Math.PI * 2) / 3
				const distance = separation * (0.77 + orb * 0.15)
				const index = (trail * 6 + side * 3 + orb) * 3
				orbs[index] = x + Math.cos(angle) * distance
				orbs[index + 1] = y + Math.sin(angle) * distance * 0.79
				orbs[index + 2] = 0.091 - orb * 0.014 + 0.013 * Math.sin(angle * 1.6 + phase)
			}
		}
	}
}

const libraryClusters = [
	{ x: -0.35, y: 0.26, size: 1, phase: 0.7 },
	{ x: 0.36, y: 0.3, size: 0.72, phase: 3.1 },
	{ x: 0.31, y: -0.28, size: 1.1, phase: 5.4 },
]

function positionLibraryOrbs(orbs: Float32Array, time: number, aspect: number) {
	for (let trail = 0; trail < trailOffsets.length; trail++) {
		const t = time - trailOffsets[trail]
		for (let group = 0; group < libraryClusters.length; group++) {
			const { x, y, size, phase } = libraryClusters[group]
			const tempo = t * (0.32 + group * 0.045) + 0.72 * Math.sin(t * 0.3 + phase) + phase
			const clusterX = x * aspect + 0.065 * Math.sin(tempo * 0.86)
			const clusterY = y + 0.054 * Math.cos(tempo * 0.72)
			const spread = (1 + Math.sin(tempo * 1.1 + phase)) * 0.5
			const separation = size * (0.022 + 0.122 * spread)
			const radiusScale = 0.64 + 0.58 * spread * spread * (3 - 2 * spread)
			for (let orb = 0; orb < 2; orb++) {
				const angle = tempo + orb * Math.PI
				const index = (trail * 6 + group * 2 + orb) * 3
				orbs[index] = clusterX + separation * Math.cos(angle)
				orbs[index + 1] = clusterY + separation * 0.73 * Math.sin(angle)
				const radius = 0.075 - orb * 0.019 + 0.012 * Math.sin(angle * 1.34)
				orbs[index + 2] = size * radius * radiusScale
			}
		}
	}
}

export type VoidArtVariant = 'welcome' | 'library' | 'splash'

export function createVoidArtRenderer(
	gl: WebGL2RenderingContext,
	mark: HTMLImageElement,
	variant: VoidArtVariant,
) {
	const program = link(gl)
	const vertices = gl.createBuffer()
	const texture = gl.createTexture()
	const geometry = gl.createVertexArray()
	const dispose = () => {
		gl.deleteVertexArray(geometry)
		gl.deleteTexture(texture)
		gl.deleteBuffer(vertices)
		gl.deleteProgram(program)
	}

	if (!vertices || !texture || !geometry) {
		dispose()
		throw new Error('Could not allocate Void art resources')
	}

	gl.useProgram(program)
	gl.bindVertexArray(geometry)
	gl.bindBuffer(gl.ARRAY_BUFFER, vertices)
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
	const position = gl.getAttribLocation(program, 'aPosition')
	gl.enableVertexAttribArray(position)
	gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0)

	gl.bindTexture(gl.TEXTURE_2D, texture)
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
	try {
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, mark)
	} catch (error) {
		dispose()
		throw error
	}

	const size = gl.getUniformLocation(program, 'uSize')
	const cell = gl.getUniformLocation(program, 'uCell')
	const time = gl.getUniformLocation(program, 'uTime')
	const accent = gl.getUniformLocation(program, 'uAccent')
	const orbUniform = gl.getUniformLocation(program, 'uOrbs[0]')
	const orbs = new Float32Array(18 * 3)
	const library = variant === 'library'
	const splash = variant === 'splash'
	const updateOrbs = library ? positionLibraryOrbs : positionOrbs
	gl.uniform1i(gl.getUniformLocation(program, 'uMark'), 0)
	gl.uniform1i(gl.getUniformLocation(program, 'uLibrary'), Number(library))
	gl.uniform1i(gl.getUniformLocation(program, 'uSplash'), Number(splash))

	return {
		setAccent(red: number, green: number, blue: number) {
			gl.uniform3f(accent, red / 255, green / 255, blue / 255)
		},
		resize(width: number, height: number, cssHeight: number) {
			gl.viewport(0, 0, width, height)
			gl.uniform2f(size, width, height)
			const cssCell = library
				? Math.min(9, Math.max(6, cssHeight / 80))
				: Math.max(4, cssHeight / 42)
			gl.uniform1f(cell, (height / cssHeight) * cssCell)
		},
		draw(width: number, height: number, elapsed: number) {
			if (!splash) {
				updateOrbs(orbs, elapsed, width / height)
				gl.uniform3fv(orbUniform, orbs)
			}
			gl.uniform1f(time, elapsed)
			gl.drawArrays(gl.TRIANGLES, 0, 3)
		},
		dispose,
	}
}
