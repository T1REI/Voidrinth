#version 300 es
precision highp float;

uniform vec2 uSize;
uniform float uCell;
uniform float uTime;
uniform sampler2D uMark;
uniform vec3 uAccent;
uniform vec3 uOrbs[18];
uniform bool uLibrary;
uniform bool uSplash;
out vec4 color;

float hash(vec2 p) {
	p = fract(p * vec2(0.1031, 0.11369));
	p += dot(p, p.yx + 19.19);
	return fract(p.x * p.y);
}

float box(vec2 p, vec2 halfSize) {
	vec2 d = abs(p) - halfSize;
	return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
}

float glyph(vec2 p, float density, float seed) {
	float dotMark = length(p) - 0.13;
	float colon = length(vec2(p.x, abs(p.y) - 0.23)) - 0.10;
	float plus = min(box(p, vec2(0.36, 0.09)), box(p, vec2(0.09, 0.42)));
	vec2 diagonal = vec2(p.x + p.y, p.x - p.y) * 0.7071;
	float cross = min(box(diagonal, vec2(0.38, 0.08)), box(diagonal, vec2(0.08, 0.38)));
	float bar = box(vec2(abs(p.x + 0.24 * p.y) - 0.16, p.y), vec2(0.06, 0.41));
	float rung = box(vec2(p.x, abs(p.y) - 0.15), vec2(0.35, 0.055));
	float number = min(bar, rung);

	float grade = density + 0.24 * (seed - 0.5);
	if (grade < 0.22) return dotMark;
	if (grade < 0.40) return colon;
	if (grade < 0.63) return seed > 0.5 ? cross : plus;
	return seed > 0.26 ? number : plus;
}

float roundUnion(float a, float b) {
	float blend = max(0.065 - abs(a - b), 0.0);
	return min(a, b) - blend * blend / 0.26;
}

float orbField(vec2 p, int offset) {
	float distanceToEdge = 1.0;
	for (int i = 0; i < 6; i++) {
		vec3 orb = uOrbs[offset + i];
		vec2 relative = p - orb.xy;
		float warp = sin(relative.x * 29.0 + uTime * 0.72 + float(i))
			* sin(relative.y * 21.0 - uTime * 0.61) * 0.009;
		distanceToEdge = roundUnion(distanceToEdge, length(relative) - orb.z + warp);
	}
	return distanceToEdge;
}

void main() {
	vec2 pixels = gl_FragCoord.xy - uSize * 0.5;
	vec2 cell = floor(pixels / uCell);
	vec2 cellCenter = (cell + 0.5) * uCell;
	vec2 p = cellCenter / uSize.y;
	vec2 point = pixels / uSize.y;
	vec2 local = (pixels - cellCenter) / uCell;
	float seed = hash(cell + 80.0);

	float aspect = uSize.x / uSize.y;
	float markWidth = uSplash ? 0.96 : (uLibrary ? min(0.40, aspect * 0.45) : 0.87);
	vec2 markPosition = p / markWidth;
	vec2 markUV = markPosition + 0.5;
	vec4 mark = texture(uMark, vec2(markUV.x, 1.0 - markUV.y));
	float inside = step(max(abs(markPosition.x), abs(markPosition.y)), 0.5);
	float coverage = mark.a * inside;
	float lightRamp = clamp(0.54 + p.y * 0.85 - p.x * 0.44, 0.0, 1.0);
	float shimmer = exp(-18.0 * abs(p.x - p.y * 0.62 - 0.52 * sin(uTime * 0.39)));
	float markLight = clamp(lightRamp + 0.14 * shimmer + 0.12 * seed, 0.0, 1.0);
	float antialias = 0.65 / uCell;
	vec3 dimAccent = uAccent * 0.66;
	vec3 brightAccent = mix(uAccent, vec3(1.0), 0.24);
	vec3 markColor = mix(dimAccent, brightAccent, markLight);

	if (uSplash) {
		float ink = glyph(local, coverage * (0.62 + 0.38 * markLight), seed);
		float stroke = 1.0 - smoothstep(-antialias, antialias, ink);
		float alpha = coverage * stroke * (0.78 + 0.22 * markLight);
		color = vec4(markColor * alpha, alpha);
		return;
	}

	float orb = orbField(p, 0);
	float previous = orbField(p, 6);
	float earlier = orbField(p, 12);
	float body = 1.0 - smoothstep(-0.018, 0.020, orb);
	float rim = exp(-58.0 * abs(orb));
	float wake = max(0.0, (1.0 - smoothstep(-0.025, 0.014, previous)) - body) * 0.24;
	wake += max(0.0, (1.0 - smoothstep(-0.026, 0.01, earlier)) - body) * 0.10;
	float depth = smoothstep(0.0, 0.1, -orb);
	float facingLight = 0.5 + 0.5 * sin(p.x * 10.5 + p.y * 13.0 + uTime * 0.42);
	float orbLight = 0.20 + 0.36 * facingLight * depth + 0.33 * rim;
	float fade = (1.0 - smoothstep(uLibrary ? 0.37 : 0.32, 0.49, abs(p.y))) *
		smoothstep(0.0, 0.14, aspect * 0.5 - abs(p.x));
	float clearCenter = uLibrary ? smoothstep(aspect * 0.13, aspect * 0.25, abs(p.x))
		: smoothstep(0.30, 0.51, abs(p.x));
	float field = (body * orbLight + rim * 0.14 + wake) * fade * clearCenter;
	float dust = step(0.95, seed) * fade * clearCenter * 0.14;
	float ink = glyph(local, max(coverage * markLight, body * orbLight), seed);
	float stroke = 1.0 - smoothstep(-antialias, antialias, ink);
	float bloom = exp(-11.0 * max(ink, 0.0));
	float scatter = 0.035 * fade * clearCenter * exp(-22.0 * max(orbField(point, 0), 0.0));

	vec3 fieldColor = mix(dimAccent, uAccent, facingLight);
	float markAlpha = coverage * ((0.55 + markLight * 0.45) * stroke + 0.18 * bloom);
	float fieldAlpha = (field + dust) * (stroke * 0.76 + bloom * 0.24) + scatter;
	if (uLibrary) {
		markAlpha *= 0.33;
		fieldAlpha *= 0.62;
	}
	float alpha = clamp(markAlpha + fieldAlpha, 0.0, 1.0);
	vec3 rgb = (markColor * markAlpha + fieldColor * fieldAlpha) / max(0.001, markAlpha + fieldAlpha);
	color = vec4(rgb * alpha, alpha);
}
