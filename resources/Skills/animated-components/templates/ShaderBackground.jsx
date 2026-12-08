'use client';
/*
 * ShaderBackground — ogl contour-thread background for a hero.
 * Pattern inspired by React Bits "Threads" / "Topography" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation written for the
 * Tensile animated-components skill; see references/LICENSE-react-bits.md.
 *
 * - ogl fullscreen triangle + one fragment shader (no glow, no blur, solid lines)
 * - pointer bends the field (eased, not 1:1)
 * - pauses when offscreen (IntersectionObserver) or the tab is hidden
 * - dpr capped (default 1.5)
 * - prefers-reduced-motion: renders ONE static frame, no loop, no pointer
 * - full cleanup on unmount: rAF, observers, listeners, GL context, canvas
 * - if WebGL is unavailable the CSS ground colour stays (static fallback)
 */
import { useEffect, useRef } from 'react';
import { Renderer, Program, Mesh, Triangle, Color } from 'ogl';
import './ShaderBackground.css';

// Shaders are written once; the prefix adapts them to WebGL2 (GLSL 3.00) or
// WebGL1 (GLSL 1.00 + OES_standard_derivatives) the way three.js does.
const GL2_VERT = '#version 300 es\n#define attribute in\n#define varying out\n';
const GL2_FRAG = '#version 300 es\n#define varying in\nout highp vec4 outColor;\n';
const GL1_FRAG = '#extension GL_OES_standard_derivatives : enable\n#define outColor gl_FragColor\n';

const vertex = /* glsl */ `
attribute vec2 position;
attribute vec2 uv;
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = vec4(position, 0.0, 1.0);
}`;

const fragment = /* glsl */ `
precision highp float;
uniform float uTime;
uniform vec2 uRes;
uniform vec2 uPointer;
uniform vec3 uGround;
uniform vec3 uLine;
uniform vec3 uAccent;
uniform float uDensity;
varying vec2 vUv;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
             mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 5; i++) { v += a * noise(p); p = p * 2.03 + 11.7; a *= 0.5; }
  return v;
}

void main() {
  vec2 p = (gl_FragCoord.xy - 0.5 * uRes) / uRes.y;
  float t = uTime * 0.05;
  vec2 bend = (uPointer - 0.5) * vec2(0.6, -0.4);
  float d = length(p - bend);
  vec2 q = p * 1.35 + vec2(t, -0.6 * t) + bend * 0.35 * exp(-d * 2.0);
  float n = fbm(q + fbm(q * 0.7 - t));
  float f = n * uDensity + p.y * 1.4;
  float band = abs(fract(f) - 0.5);
  float aa = fwidth(f);
  float line = 1.0 - smoothstep(aa * 0.6, aa * 1.6, band);
  float hot = smoothstep(0.5, 0.6, n);
  // thin the ink toward the bottom, where the hero copy sits (no scrim, no blur)
  line *= mix(0.35, 1.0, smoothstep(0.1, 0.7, vUv.y));
  vec3 col = mix(uGround, uLine, line * 0.9);
  col = mix(col, uAccent, line * hot);
  outColor = vec4(col, 1.0);
}`;

const toVec = hex => {
  const c = new Color(hex);
  return [c.r, c.g, c.b];
};

export default function ShaderBackground({
  ground = '#11181c',
  line = '#2e3e48',
  accent = '#e3a33b',
  density = 14,
  speed = 1,
  maxDpr = 1.5,
  className = ''
}) {
  const hostRef = useRef(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return undefined;
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    let renderer;
    try {
      renderer = new Renderer({
        dpr: Math.min(window.devicePixelRatio || 1, maxDpr),
        alpha: false,
        antialias: false,
        powerPreference: 'low-power'
      });
    } catch {
      return undefined; // no WebGL: CSS ground colour is the static fallback
    }
    const { gl } = renderer;
    gl.clearColor(...toVec(ground), 1);
    gl.canvas.setAttribute('aria-hidden', 'true');
    host.appendChild(gl.canvas);

    const gl2 = renderer.isWebgl2;
    if (!gl2) gl.getExtension('OES_standard_derivatives');
    const program = new Program(gl, {
      vertex: (gl2 ? GL2_VERT : '') + vertex,
      fragment: (gl2 ? GL2_FRAG : GL1_FRAG) + fragment,
      uniforms: {
        uTime: { value: 8 },
        uRes: { value: [1, 1] },
        uPointer: { value: [0.5, 0.5] },
        uGround: { value: toVec(ground) },
        uLine: { value: toVec(line) },
        uAccent: { value: toVec(accent) },
        uDensity: { value: density }
      }
    });
    const mesh = new Mesh(gl, { geometry: new Triangle(gl), program });

    const resize = () => {
      const { width, height } = host.getBoundingClientRect();
      renderer.setSize(Math.max(1, width), Math.max(1, height));
      program.uniforms.uRes.value = [gl.canvas.width, gl.canvas.height];
      if (reduce || !running) renderer.render({ scene: mesh });
    };

    const target = [0.5, 0.5];
    const onPointer = e => {
      const r = host.getBoundingClientRect();
      target[0] = (e.clientX - r.left) / r.width;
      target[1] = (e.clientY - r.top) / r.height;
    };

    let raf = 0;
    let running = false;
    let last = performance.now();
    const loop = now => {
      raf = requestAnimationFrame(loop);
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const u = program.uniforms;
      u.uTime.value += dt * speed;
      u.uPointer.value[0] += (target[0] - u.uPointer.value[0]) * 0.06;
      u.uPointer.value[1] += (target[1] - u.uPointer.value[1]) * 0.06;
      renderer.render({ scene: mesh });
    };
    const start = () => {
      if (running || reduce) return;
      running = true;
      last = performance.now();
      raf = requestAnimationFrame(loop);
    };
    const stop = () => {
      running = false;
      cancelAnimationFrame(raf);
    };

    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();

    let visible = true;
    const io = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      if (visible && !document.hidden) start();
      else stop();
    });
    io.observe(host);
    const onVisibility = () => (document.hidden || !visible ? stop() : start());
    document.addEventListener('visibilitychange', onVisibility);
    if (!reduce) window.addEventListener('pointermove', onPointer, { passive: true });

    if (reduce) renderer.render({ scene: mesh });
    else start();

    return () => {
      stop();
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('pointermove', onPointer);
      gl.getExtension('WEBGL_lose_context')?.loseContext();
      gl.canvas.remove();
    };
  }, [ground, line, accent, density, speed, maxDpr]);

  return <div ref={hostRef} className={`shader-bg ${className}`} style={{ backgroundColor: ground }} />;
}
