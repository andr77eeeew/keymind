// The shader of the lab: the one of Paper & Airbrush (screens/assets/paper-airbrush.js, by the same
// author, MIT) with what the choices on this page need:
//   - paint stays inside a box, the room the layout keeps for the figure, and ends in a sprayed edge.
//     The script clears a band across the whole width, by 80%, which is not enough for text;
//   - the light under the pointer is measured in pixels, not in widths of the window, and has a strength;
//   - the fan has any number of sheets, and the last one can be on its way down;
//   - spots: paint under the weak keys of a keyboard.
// Everything is in CSS pixels from the top left corner, so the page can hand over its own boxes.
const FIGURES = { sphere: 1, halo: 9, petals: 6, fan: 3, rings: 4, glow: 8, ribbons: 2, dunes: 0, curtains: 5, stripes: 7, none: 20, spots: 10 };
const MAX_SPOTS = 24;

const VERTEX = 'attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }';
const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 uRes, uTotal;
uniform float uDpr, uT, uMix, uLight, uLightOn;
uniform vec4 uPtr;
uniform vec3 uRip[5];
uniform vec4 uA, uB, uBoxA, uBoxB, uOptA, uOptB;
uniform vec3 uA1, uA2, uB1, uB2, uG;
uniform vec4 uSpot[${MAX_SPOTS}];
// The script measures in widths of the window; this is the window it was drawn for.
const float WIDE = 1100.;

float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) { return .55 * noise(p) + .3 * noise(p * 2.03 + 7.1) + .15 * noise(p * 4.1 + 3.7); }
float spray(float d, float len) { return smoothstep(-.004, .006, d) * exp(-max(d, 0.) / len); }
float roundBox(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }

// s: figure, middle and size. opt: softness of the edge, its radius, how much paint, and a number of
// its own: the sheets that lie in a fan, or how far the rings have spread.
float shape(vec4 s, vec4 opt, float total, vec2 P, float t) {
  vec2 q = vec2(P.x - s.y, s.z - P.y) / s.w;
  vec2 w = vec2(fbm(q * 1.7 + t * .11), fbm(q * 1.7 + 11. - t * .09)) - .5;
  float id = s.x, d = 0.;
  if (id < .5) {
    for (int i = 0; i < 4; i++) {
      float k = float(i);
      float y = .30 - k * .26 + .09 * sin(q.x * (3.2 + k * .7) + k * 2.1 + t * (.28 + k * .05)) + w.y * .22;
      d = y > q.y ? spray(y - q.y, .20 + .03 * k) : d;
    }
  } else if (id < 1.5) {
    vec2 e = q + w * .06; float r = length(e);
    float lit = clamp(.5 + dot(e, vec2(cos(t * .22 + .7), sin(t * .22 + .7))), 0., 1.);
    d = smoothstep(.505, .49, r) * (.16 + pow(lit, 1.9));
    d = max(d, .42 * exp(-max(r - .5, 0.) * 7.) * lit);
  } else if (id < 2.5) {
    for (int i = 0; i < 3; i++) {
      float k = float(i);
      float x = -.30 + k * .30 + .17 * sin(q.y * 2.3 + k * 1.3 + t * .33) + w.x * .25;
      d = max(d, spray(q.x - x, .13));
    }
  } else if (id < 3.5) {
    // Four sheets are the fan of the script. Any other number shares the same angle and width.
    float gaps = max(total - 1., 1.);
    for (int i = 0; i < 8; i++) {
      float k = float(i);
      if (k >= total) break;
      float land = clamp(opt.w - k, 0., 1.);
      if (land <= 0.) break;
      float at = total < 1.5 ? .45 : k / gaps;
      float an = .52 - at * .90 + sin(t * .3 + k) * .03;
      vec2 c = vec2(-.20 + at * .39, -.02 - at * .15) + (1. - land) * vec2(.10, .42);
      vec2 e = mat2(cos(an), -sin(an), sin(an), cos(an)) * (q - c) + w * .035;
      float b = roundBox(e, vec2(.27, .36), .035);
      d = b < 0. ? mix(d, exp(b / .115) * .98 + .10, smoothstep(0., .5, land)) : d;
    }
  } else if (id < 4.5) {
    float r = length(q + w * .12) * 4.2 - t * .16 - opt.w;
    float f = fract(r);
    d = smoothstep(0., .03, f) * pow(1. - f, 1.7) * smoothstep(1.02, .25, length(q));
  } else if (id < 5.5) {
    float x = q.x * 2.6 + w.x * 1.5 + sin(q.y * 1.4 + t * .2) * .35;
    float f = fract(x);
    d = smoothstep(0., .03, f) * pow(1. - f, 1.5) * smoothstep(-.75, .35, q.y + w.y * .6);
  } else if (id < 6.5) {
    float a = atan(q.y, q.x) + t * .09, r = length(q);
    float f = fract(a / 6.28318 * 7. + r * .35 + w.x * .25);
    d = smoothstep(0., .035, f) * pow(1. - f, 1.25) * smoothstep(.62, .50, r + w.y * .1) * smoothstep(.02, .2, r);
  } else if (id < 7.5) {
    float x = dot(q, vec2(.62, .78)) * 2.5 + w.x * .6 - t * .06;
    float f = fract(x);
    d = smoothstep(0., .02, f) * pow(1. - f, 1.6) * smoothstep(.95, .2, length(q * vec2(.8, .9)));
  } else if (id < 8.5) {
    float r = length(q * vec2(.8, 1.) + w * .2);
    d = .95 * exp(-r * r * 2.6);
  } else if (id < 9.5) {
    vec2 e = q * vec2(1., .86) + w * .06; float r = length(e);
    float lit = .5 + .5 * clamp(dot(e, vec2(cos(t * .22 + 2.2), sin(t * .22 + 2.2))) * 2.4, -1., 1.);
    d = spray(r - .27, .10) * (.55 + .65 * lit) * smoothstep(.62, .5, r);
  } else if (id < 10.5) {
    float bare = 1.;
    vec2 wob = (vec2(fbm(P * .02), fbm(P * .02 + 9.)) - .5) * 26.;
    for (int i = 0; i < ${MAX_SPOTS}; i++) {
      vec4 o = uSpot[i];
      if (o.w <= 0.) break;
      vec2 e = (P + wob - o.xy) / o.z;
      bare *= 1. - o.w * exp(-dot(e, e) * 1.5);
    }
    d = 1. - bare;
  }
  return d * opt.z;
}

// 1 well inside the box, 0 on its edge and outside. The noise only moves the edge inwards.
float room(vec4 box, vec4 opt, vec2 P) {
  float inside = -roundBox(P - box.xy, box.zw, opt.y);
  return smoothstep(0., 1., (inside - opt.x * .45 * fbm(P * .012 + 3.)) / opt.x);
}

void main() {
  vec2 P = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uDpr;
  vec2 cell = floor(gl_FragCoord.xy / max(uDpr * .8, 1.));
  float g = hash(cell), g2 = hash(floor(cell / 2.) + 91.7);

  // The paint leans to the pointer and turns a little around it.
  vec2 v = P - uPtr.xy;
  float f = exp(-dot(v, v) / (uPtr.w * uPtr.w)) * uPtr.z;
  vec2 Q = P - v * f * .62 + vec2(-v.y, v.x) * f * .55;
  float wave = 0.;
  for (int i = 0; i < 5; i++) {
    vec3 r = uRip[i];
    if (r.z < 0.) continue;
    vec2 e = P - r.xy;
    float l = length(e), x = l / WIDE - r.z * .95;
    float w = sin(x * 46.) * exp(-x * x * 130.) * exp(-r.z * 1.5);
    Q -= e / max(l, 1.) * w * .055 * WIDE;
    wave += w * .20;
  }

  float in1 = room(uBoxA, uOptA, P);
  float d = shape(uA, uOptA, uTotal.x, Q, uT) * in1;
  vec3 c1 = uA1, c2 = uA2;
  if (uMix > 0.) {
    float n = fbm(Q / WIDE * 2.2 + 4.) * .8 + g * .14;
    float k = smoothstep(n - .22, n + .22, uMix * 1.5 - .25);
    float in2 = room(uBoxB, uOptB, P);
    d = mix(d, shape(uB, uOptB, uTotal.y, Q, uT) * in2, k);
    c1 = mix(c1, uB1, k); c2 = mix(c2, uB2, k); in1 = mix(in1, in2, k);
  }

  // Bare paper can carry text, so the light there has the chosen strength, and a ripple is as bright as
  // the light at most. On paint inside the room nobody reads, so both can be brighter.
  float on = in1 * smoothstep(.08, .5, d);
  float s = mix(uLight, max(uLight, uLightOn), on);
  float rs = mix(min(1., uLight * 3.4), 1., on);
  wave *= rs;
  d += f * .30 * s + wave;
  float gr = mix(g, g2, .3);
  float e = clamp(d + (gr - .5) * .20, 0., 1.4);
  e = mix(e, smoothstep(gr - .42, gr + .42, d), .42);
  vec3 col = uG;
  col = mix(col, mix(uG, c1, .50), smoothstep(.03, .34, e));
  col = mix(col, c1, smoothstep(.26, .66, e));
  col = mix(col, c2, smoothstep(.62, 1.02, e));
  col = mix(col, vec3(1., .985, .94), clamp(f * f * .62 * s + max(wave, 0.) * .9, 0., .8));
  col += (g - .5) * .050 + (g2 - .5) * .022;
  gl_FragColor = vec4(col, 1.);
}`;

const UNIFORMS = ['uRes', 'uTotal', 'uDpr', 'uT', 'uMix', 'uLight', 'uLightOn', 'uPtr', 'uRip', 'uA', 'uB', 'uBoxA', 'uBoxB', 'uOptA', 'uOptB', 'uA1', 'uA2', 'uB1', 'uB2', 'uG', 'uSpot'];

const rgb = (hex) => { const n = parseInt(hex.trim().slice(1), 16); return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]; };

// draw({ from, to, mix, ... }): a scene is { shape, box, opt, total, colors }, all worked out by figureAt().
// null without WebGL.
function createShader(canvas, restored = () => {}) {
  const gl = canvas.getContext('webgl', { antialias: false, alpha: false, depth: false, powerPreference: 'low-power' });
  if (!gl) return null;
  let at = {};
  let lost = false;
  const init = () => {
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) console.error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return false;
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(program, 'a');
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    at = Object.fromEntries(UNIFORMS.map((name) => [name, gl.getUniformLocation(program, name)]));
    return true;
  };
  if (!init()) return null;
  canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); lost = true; });
  canvas.addEventListener('webglcontextrestored', () => { lost = !init(); if (!lost) restored(); });

  return {
    gl,
    draw({ width, height, dpr, time = 20, from, to = from, mix = 0, pointer = [0, 0, 0, 150], ripples = [], light = 0, lightOn = 0, ground, spots = [] }) {
      if (lost) return;
      const w = Math.max(1, Math.round(width * dpr));
      const h = Math.max(1, Math.round(height * dpr));
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h);
      const waves = new Float32Array(15).fill(-1);
      ripples.slice(-5).forEach((r, i) => waves.set(r, i * 3));
      const dots = new Float32Array(MAX_SPOTS * 4);
      spots.slice(0, MAX_SPOTS).forEach((s, i) => dots.set(s, i * 4));
      gl.uniform2f(at.uRes, w, h);
      gl.uniform1f(at.uDpr, dpr);
      gl.uniform1f(at.uT, time);
      gl.uniform1f(at.uMix, mix);
      gl.uniform1f(at.uLight, light);
      gl.uniform1f(at.uLightOn, lightOn);
      gl.uniform4fv(at.uPtr, pointer);
      gl.uniform3fv(at.uRip, waves);
      gl.uniform4fv(at.uSpot, dots);
      gl.uniform2f(at.uTotal, from.total, to.total);
      gl.uniform3fv(at.uG, rgb(ground));
      for (const [key, s] of [['A', from], ['B', to]]) {
        gl.uniform4fv(at[`u${key}`], s.shape);
        gl.uniform4fv(at[`uBox${key}`], s.box);
        gl.uniform4fv(at[`uOpt${key}`], s.opt);
        gl.uniform3fv(at[`u${key}1`], rgb(s.colors[0]));
        gl.uniform3fv(at[`u${key}2`], rgb(s.colors[1]));
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}
