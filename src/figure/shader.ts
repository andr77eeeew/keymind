import { MAX_SPOTS, type Spot } from "../stats/spray";
import type { Rgb } from "./scene";

/**
 * The airbrushed figure on grainy paper, from the Paper & Airbrush design system. This is a port of
 * its script in `design/paper/screens/assets/paper-airbrush.js` with the three shapes the app uses,
 * and without the change from one scene to another, which the app does not have. The light under the
 * pointer is not here either: on dark paper it hid the text, and the canvas covers one window of a page
 * only. The app has a soft layer over the whole window instead (`paper.ts`).
 */

const VERTEX =
  "attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }";

/** Only the last few ripples are drawn. */
export const MAX_RIPPLES = 5;
/** Seconds after which a ripple can no longer be seen. */
export const RIPPLE_LIFE = 3;

const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 uRes, uMouse;
uniform float uT, uPx, uPtr;
uniform vec3 uRip[${MAX_RIPPLES}];
uniform vec4 uShape;
uniform vec3 uBody, uLight, uGround;
uniform vec4 uSpot[${MAX_SPOTS}];

float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * .1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
             mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
  return .55 * noise(p) + .3 * noise(p * 2.03 + 7.1) + .15 * noise(p * 4.1 + 3.7);
}
float spray(float d, float len) {
  return smoothstep(-.004, .006, d) * exp(-max(d, 0.) / len);
}

// How much paint there is at a point: s is the shape, its middle and its size.
float shape(vec4 s, vec2 p, float t) {
  vec2 q = (p - s.yz) / s.w;
  vec2 w = vec2(fbm(q * 1.7 + t * .11), fbm(q * 1.7 + 11. - t * .09)) - .5;
  if (s.x < .5) {
    // Sphere: lit from a side that slowly goes round.
    vec2 e = q + w * .06;
    float r = length(e);
    float lit = clamp(.5 + dot(e, vec2(cos(t * .22 + .7), sin(t * .22 + .7))), 0., 1.);
    float d = smoothstep(.505, .49, r) * (.16 + 1.0 * pow(lit, 1.9));
    return max(d, .42 * exp(-max(r - .5, 0.) * 7.) * lit);
  }
  if (s.x < 1.5) {
    // Glow: no edge at all.
    float r = length(q * vec2(.8, 1.) + w * .2);
    return .95 * exp(-r * r * 2.6);
  }
  // Halo: a ring that is bright on one side.
  vec2 e = q * vec2(1., .86) + w * .06;
  float r = length(e);
  float lit = .5 + .5 * clamp(dot(e, vec2(cos(t * .22 + 2.2), sin(t * .22 + 2.2))) * 2.4, -1., 1.);
  return spray(r - .27, .10) * (.55 + .65 * lit) * smoothstep(.62, .5, r);
}

// Paint under the weak keys of a keyboard, in CSS pixels. Spots that meet add up and never pass 1.
float spots() {
  vec2 p = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uPx;
  p += (vec2(fbm(p * .02), fbm(p * .02 + 9.)) - .5) * 26.;
  float bare = 1.;
  for (int i = 0; i < ${MAX_SPOTS}; i++) {
    vec4 o = uSpot[i];
    if (o.w <= 0.) break;
    vec2 e = (p - o.xy) / o.z;
    bare *= 1. - o.w * exp(-dot(e, e) * 1.5);
  }
  return 1. - bare;
}

void main() {
  vec2 p = (gl_FragCoord.xy - .5 * uRes) / uRes.x;
  vec2 cell = floor(gl_FragCoord.xy / max(uPx * .8, 1.));
  float g = hash(cell), g2 = hash(floor(cell / 2.) + 91.7);

  // The paint leans to the pointer and turns a little around it. Both are measured in figures and not
  // in windows, so the paint gives way by a fifteenth of the figure and stays in its room.
  vec2 v = (p - uMouse) / uShape.w;
  float f = exp(-dot(v, v) * 6.) * uPtr;
  vec2 q = p + (vec2(-v.y, v.x) * .36 - v * .40) * f * uShape.w;

  // A press sends a ripple. It fades out above the lower edge, which a scrolled page shows.
  float light = 0., edge = smoothstep(0., 160. * uPx, gl_FragCoord.y);
  for (int i = 0; i < ${MAX_RIPPLES}; i++) {
    vec3 r = uRip[i];
    if (r.z < 0.) continue;
    vec2 e = p - r.xy;
    float l = length(e), x = l - r.z * .95;
    float w = sin(x * 46.) * exp(-x * x * 130.) * exp(-r.z * 1.5) * edge;
    q -= e / max(l, .001) * w * .055;
    light += w * .20;
  }

  float d = (uShape.x > 2.5 ? spots() : shape(uShape, q, uT)) + light;
  // The paint lands in grains: dense where there is much of it, single dots at the edge.
  float gr = mix(g, g2, .3);
  float e = clamp(d + (gr - .5) * .20, 0., 1.4);
  e = mix(e, smoothstep(gr - .42, gr + .42, d), .42);
  vec3 col = uGround;
  col = mix(col, mix(uGround, uBody, .50), smoothstep(.03, .34, e));
  col = mix(col, uBody, smoothstep(.26, .66, e));
  col = mix(col, uLight, smoothstep(.62, 1.02, e));
  col = mix(col, vec3(1., .985, .94), clamp(light, 0., 1.) * .35);
  col += (g - .5) * .050 + (g2 - .5) * .022;
  gl_FragColor = vec4(col, 1.);
}
`;

const UNIFORMS = [
  "uRes",
  "uMouse",
  "uT",
  "uPx",
  "uPtr",
  "uRip",
  "uShape",
  "uBody",
  "uLight",
  "uGround",
  "uSpot",
] as const;
type Uniform = (typeof UNIFORMS)[number];

export interface Frame {
  /** Seconds. The light goes round with it. */
  time: number;
  /** From `placeFigure`. */
  shape: [number, number, number, number];
  body: Rgb;
  light: Rgb;
  ground: Rgb;
  /** In the units of the shader. `on` from 0 to 1 is how much the paint leans to it. */
  pointer: { x: number; y: number; on: number };
  /** x, y and the age in seconds. */
  ripples: [number, number, number][];
  /** Drawn in place of the shape, for a keyboard. */
  spots?: readonly Spot[];
}

/** The id of the spots, after those of the shapes in `scene.ts`. */
const SPOTS_ID = 3;

export interface Shader {
  /** Sets the size of the canvas in device pixels. It also clears it, so a draw has to follow. */
  resize(width: number, height: number, dpr: number): void;
  /** False while the context is lost, and then nothing was drawn. */
  draw(frame: Frame): boolean;
}

/** A shader that does not compile shows when the program is linked. */
function attach(
  gl: WebGLRenderingContext,
  program: WebGLProgram,
  type: number,
  source: string,
): void {
  const shader = gl.createShader(type);
  if (shader) {
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
}

/** The shader on a canvas, or null without WebGL. `restored` runs when a lost context comes back. */
export function createShader(
  canvas: HTMLCanvasElement,
  restored: () => void,
): Shader | null {
  const gl = canvas.getContext("webgl", {
    antialias: false,
    alpha: false,
    depth: false,
    // A background is no reason to wake the big graphics card of a laptop.
    powerPreference: "low-power",
  });
  if (!gl) {
    return null;
  }
  let at: Record<Uniform, WebGLUniformLocation | null>;
  let dpr = 1;
  let lost = false;

  /** False when the driver refuses the program. */
  function init(gl: WebGLRenderingContext): boolean {
    const program = gl.createProgram();
    if (!program) {
      return false;
    }
    attach(gl, program, gl.VERTEX_SHADER, VERTEX);
    attach(gl, program, gl.FRAGMENT_SHADER, FRAGMENT);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      return false;
    }
    gl.useProgram(program);
    // One triangle that covers the canvas.
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 3, -1, -1, 3]),
      gl.STATIC_DRAW,
    );
    const a = gl.getAttribLocation(program, "a");
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    at = Object.fromEntries(
      UNIFORMS.map((name) => [name, gl.getUniformLocation(program, name)]),
    ) as typeof at;
    return true;
  }

  if (!init(gl)) {
    return null;
  }

  canvas.addEventListener("webglcontextlost", (event) => {
    // Without this the browser never gives the context back.
    event.preventDefault();
    lost = true;
  });
  canvas.addEventListener("webglcontextrestored", () => {
    lost = !init(gl);
    if (!lost) {
      restored();
    }
  });

  return {
    resize(width, height, ratio) {
      dpr = ratio;
      canvas.width = Math.max(1, width);
      canvas.height = Math.max(1, height);
    },
    draw(frame) {
      if (lost) {
        return false;
      }
      const ripples = new Float32Array(MAX_RIPPLES * 3).fill(-1);
      frame.ripples
        .slice(-MAX_RIPPLES)
        .forEach((ripple, i) => ripples.set(ripple, i * 3));
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform2f(at.uRes, canvas.width, canvas.height);
      gl.uniform1f(at.uPx, dpr);
      gl.uniform1f(at.uT, frame.time);
      gl.uniform2f(at.uMouse, frame.pointer.x, frame.pointer.y);
      gl.uniform1f(at.uPtr, frame.pointer.on);
      gl.uniform3fv(at.uRip, ripples);
      gl.uniform4fv(at.uShape, frame.spots ? [SPOTS_ID, 0, 0, 1] : frame.shape);
      if (frame.spots) {
        const spots = new Float32Array(MAX_SPOTS * 4);
        frame.spots
          .slice(0, MAX_SPOTS)
          .forEach(({ x, y, radius, density }, i) =>
            spots.set([x, y, radius, density], i * 4),
          );
        gl.uniform4fv(at.uSpot, spots);
      }
      gl.uniform3fv(at.uBody, frame.body);
      gl.uniform3fv(at.uLight, frame.light);
      gl.uniform3fv(at.uGround, frame.ground);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      return true;
    },
  };
}
