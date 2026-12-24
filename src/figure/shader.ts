import { MAX_SPOTS, type Spot } from "../stats/spray";
import { SHAPE_IDS, type Rgb, type Scene } from "./scene";

/**
 * The airbrushed figure on grainy paper, from the Paper & Airbrush design system. This is a port of
 * its script in `design/paper/screens/assets/paper-airbrush.js` with the shapes the app uses. Unlike there,
 * paint stays in the room the layout keeps for it, so a figure that fills an area never reaches the text.
 * The light under the pointer is not here: on dark paper it hid the text, and the canvas covers one
 * window of a page only. The app has a soft layer over the whole window instead (`paper.ts`).
 *
 * Everything is measured in CSS pixels from the top left corner.
 */

const VERTEX =
  "attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }";

/** Only the last few ripples are drawn. */
export const MAX_RIPPLES = 5;
/** Seconds after which a ripple can no longer be seen. */
export const RIPPLE_LIFE = 3;

/** The id of the spots, after those of the shapes. */
const SPOTS_ID = Object.keys(SHAPE_IDS).length;

const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 uRes;
uniform float uT, uPx, uMix;
uniform vec4 uPtr;
uniform vec3 uRip[${MAX_RIPPLES}];
uniform vec4 uShapeA, uShapeB, uRoomA, uRoomB;
uniform float uEdgeA, uEdgeB;
uniform vec3 uDetailA, uDetailB;
uniform vec3 uBodyA, uBodyB, uLightA, uLightB, uGround, uGrain;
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

float roundBox(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + r;
  return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r;
}

// How much paint there is at a point: s is the shape, its middle and its size. The detail is the number of
// sheets in a fan and how many have landed, or how far the rings have run.
float shape(vec4 s, vec2 detail, vec2 p, float t) {
  vec2 q = vec2(p.x - s.y, s.z - p.y) / s.w;
  vec2 w = vec2(fbm(q * 1.7 + t * .11), fbm(q * 1.7 + 11. - t * .09)) - .5;
  float d = 0.;
  if (s.x < .5) {
    // Sphere: lit from a side that slowly goes round.
    vec2 e = q + w * .06;
    float r = length(e);
    float lit = clamp(.5 + dot(e, vec2(cos(t * .22 + .7), sin(t * .22 + .7))), 0., 1.);
    d = smoothstep(.505, .49, r) * (.16 + pow(lit, 1.9));
    d = max(d, .42 * exp(-max(r - .5, 0.) * 7.) * lit);
  } else if (s.x < 1.5) {
    // Glow: no edge at all.
    float r = length(q * vec2(.8, 1.) + w * .2);
    d = .95 * exp(-r * r * 2.6);
  } else if (s.x < 2.5) {
    // Halo: a ring that is bright on one side.
    vec2 e = q * vec2(1., .86) + w * .06;
    float r = length(e);
    float lit = .5 + .5 * clamp(dot(e, vec2(cos(t * .22 + 2.2), sin(t * .22 + 2.2))) * 2.4, -1., 1.);
    d = spray(r - .27, .10) * (.55 + .65 * lit) * smoothstep(.62, .5, r);
  } else if (s.x < 3.5) {
    // Ribbons: three bands that hang side by side, each sharp on its left.
    for (int i = 0; i < 3; i++) {
      float k = float(i);
      float x = -.30 + k * .30 + .17 * sin(q.y * 2.3 + k * 1.3 + t * .33) + w.x * .25;
      d = max(d, spray(q.x - x, .13));
    }
  } else if (s.x < 4.5) {
    // Fan: sheets that share one angle and one width, each over the one before. The last comes from above.
    for (int i = 0; i < 8; i++) {
      float k = float(i), land = clamp(detail.y - k, 0., 1.);
      if (k >= detail.x || land <= 0.) break;
      float at = detail.x < 1.5 ? .45 : k / (detail.x - 1.);
      float an = .52 - at * .90 + sin(t * .3 + k) * .03;
      vec2 e = q - vec2(-.20 + at * .39, -.02 - at * .15) - (1. - land) * vec2(.10, .42);
      e = mat2(cos(an), -sin(an), sin(an), cos(an)) * e + w * .035;
      float b = roundBox(e, vec2(.27, .36), .035);
      d = b < 0. ? mix(d, exp(b / .115) * .98 + .10, smoothstep(0., .5, land)) : d;
    }
  } else if (s.x < 5.5) {
    // Stripes: slanted, and gone before the corners.
    float f = fract(dot(q, vec2(.62, .78)) * 2.5 + w.x * .6 - t * .06);
    d = smoothstep(0., .02, f) * pow(1. - f, 1.6) * smoothstep(.95, .2, length(q * vec2(.8, .9)));
  } else if (s.x < 6.5) {
    // Petals: seven of them, which turn.
    float a = atan(q.y, q.x) + t * .09, r = length(q);
    float f = fract(a / 6.28318 * 7. + r * .35 + w.x * .25);
    d = smoothstep(0., .035, f) * pow(1. - f, 1.25)
      * smoothstep(.62, .50, r + w.y * .1) * smoothstep(.02, .2, r);
  } else if (s.x < 7.5) {
    // Dunes: four crests, the near ones over the far ones.
    for (int i = 0; i < 4; i++) {
      float k = float(i);
      float y = .30 - k * .26 + .09 * sin(q.x * (3.2 + k * .7) + k * 2.1 + t * (.28 + k * .05)) + w.y * .22;
      d = y > q.y ? spray(y - q.y, .20 + .03 * k) : d;
    }
  } else if (s.x < 8.5) {
    // Rings: they spread from the middle.
    float f = fract(length(q + w * .12) * 4.2 - t * .16 - detail.y);
    d = smoothstep(0., .03, f) * pow(1. - f, 1.7) * smoothstep(1.02, .25, length(q));
  } else {
    // Curtains: folds that hang from above and fade downwards.
    float f = fract(q.x * 2.6 + w.x * 1.5 + sin(q.y * 1.4 + t * .2) * .35);
    d = smoothstep(0., .03, f) * pow(1. - f, 1.5) * smoothstep(-.75, .35, q.y + w.y * .6);
  }
  return d;
}

// 1 well inside the room, 0 on its edge and outside. The noise only moves the edge inwards.
float inside(vec4 room, float edge, vec2 p) {
  float deep = -roundBox(p - room.xy, room.zw, min(edge, min(room.z, room.w)));
  return deep <= 0. ? 0. : smoothstep(0., 1., (deep - edge * .45 * fbm(p * .012 + 3.)) / edge);
}

// The paint of one figure at a point that was at p before the pointer and the ripples moved it to q.
float figure(vec4 s, vec3 detail, vec4 room, float edge, vec2 p, vec2 q) {
  float in1 = inside(room, edge, p);
  // Most of the paper is outside, and there is nothing to work out there.
  return in1 > 0. ? in1 * detail.z * shape(s, detail.xy, q, uT) : 0.;
}

// Paint under the weak keys of a keyboard, in CSS pixels. Spots that meet add up and never pass 1.
float spots(vec2 p) {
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
  vec2 p = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uPx;
  float wide = uRes.x / uPx;
  vec2 cell = floor(gl_FragCoord.xy / max(uPx * .8, 1.));
  float g = hash(cell), g2 = hash(floor(cell / 2.) + 91.7);

  // The paint leans to the pointer and turns a little around it. Both are measured in figures and not
  // in windows, so the paint gives way by a fifteenth of the figure.
  vec2 v = (p - uPtr.xy) / uPtr.w;
  float f = exp(-dot(v, v) * 6.) * uPtr.z;
  vec2 q = p + (vec2(v.y, -v.x) * .36 - v * .40) * f * uPtr.w;

  // A press sends a ripple. It fades out above the lower edge, which a scrolled page shows.
  float light = 0., edge = smoothstep(0., 160. * uPx, gl_FragCoord.y);
  for (int i = 0; i < ${MAX_RIPPLES}; i++) {
    vec3 r = uRip[i];
    if (r.z < 0.) continue;
    vec2 e = p - r.xy;
    float l = length(e), x = l / wide - r.z * .95;
    float w = sin(x * 46.) * exp(-x * x * 130.) * exp(-r.z * 1.5) * edge;
    q -= e / max(l, 1.) * w * .055 * wide;
    light += w * .20;
  }

  float d = uShapeA.x > ${SPOTS_ID}. - .5 ? spots(p) : figure(uShapeA, uDetailA, uRoomA, uEdgeA, p, q);
  vec3 body = uBodyA, bright = uLightA;
  if (uMix > 0.) {
    // One figure flows into the next in patches, as if new paint covered the old.
    float n = fbm(q / wide * 2.2 + 4.) * .8 + g * .14;
    float k = smoothstep(n - .22, n + .22, uMix * 1.5 - .25);
    d = mix(d, figure(uShapeB, uDetailB, uRoomB, uEdgeB, p, q), k);
    body = mix(body, uBodyB, k);
    bright = mix(bright, uLightB, k);
  }
  d += light;
  // The paint lands in grains: dense where there is much of it, single dots at the edge.
  float gr = mix(g, g2, .3);
  float e = clamp(d + (gr - .5) * .20, 0., 1.4);
  e = mix(e, smoothstep(gr - .42, gr + .42, d), .42);
  vec3 col = uGround;
  // Bare paper has the same grain on every screen, so the tile below the canvas never has to change.
  vec3 dust = mix(uGrain, body, smoothstep(0., .04, abs(d)));
  col = mix(col, mix(uGround, dust, .50), smoothstep(.03, .34, e));
  col = mix(col, body, smoothstep(.26, .66, e));
  col = mix(col, bright, smoothstep(.62, 1.02, e));
  col = mix(col, vec3(1., .985, .94), clamp(light, 0., 1.) * .35);
  col += (g - .5) * .050 + (g2 - .5) * .022;
  gl_FragColor = vec4(col, 1.);
}
`;

const UNIFORMS = [
  "uRes",
  "uT",
  "uPx",
  "uMix",
  "uPtr",
  "uRip",
  "uShapeA",
  "uShapeB",
  "uRoomA",
  "uRoomB",
  "uEdgeA",
  "uEdgeB",
  "uDetailA",
  "uDetailB",
  "uBodyA",
  "uBodyB",
  "uLightA",
  "uLightB",
  "uGround",
  "uGrain",
  "uSpot",
] as const;
type Uniform = (typeof UNIFORMS)[number];

/** A figure in its place, with its paint. */
export interface Painted extends Scene {
  /**
   * A fan: its sheets and how many have landed. Rings: 0 and how far they have run. The last number is
   * how much of the paint is there.
   */
  detail: [number, number, number];
  body: Rgb;
  light: Rgb;
}

export interface Frame {
  /** Seconds. The light goes round with it. */
  time: number;
  figure: Painted;
  /** The figure this one flows into, and how far it has come, from 0 to 1. */
  next?: { figure: Painted; mix: number };
  ground: Rgb;
  /** The dots of bare paper. */
  grain: Rgb;
  /** `on` from 0 to 1 is how much the paint leans to it, and `reach` how far around it. */
  pointer: { x: number; y: number; on: number; reach: number };
  /** x, y and the age in seconds. */
  ripples: [number, number, number][];
  /** Drawn in place of the figure, for a keyboard. */
  spots?: readonly Spot[];
}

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
      const { pointer, figure } = frame;
      const next = frame.next?.figure ?? figure;
      gl.uniform1f(at.uMix, frame.next?.mix ?? 0);
      gl.uniform4f(at.uPtr, pointer.x, pointer.y, pointer.on, pointer.reach);
      gl.uniform3fv(at.uRip, ripples);
      gl.uniform4fv(
        at.uShapeA,
        frame.spots ? [SPOTS_ID, 0, 0, 1] : figure.shape,
      );
      gl.uniform4fv(at.uRoomA, figure.room);
      gl.uniform1f(at.uEdgeA, figure.edge);
      gl.uniform3fv(at.uDetailA, figure.detail);
      gl.uniform3fv(at.uBodyA, figure.body);
      gl.uniform3fv(at.uLightA, figure.light);
      gl.uniform4fv(at.uShapeB, next.shape);
      gl.uniform4fv(at.uRoomB, next.room);
      gl.uniform1f(at.uEdgeB, next.edge);
      gl.uniform3fv(at.uDetailB, next.detail);
      gl.uniform3fv(at.uBodyB, next.body);
      gl.uniform3fv(at.uLightB, next.light);
      if (frame.spots) {
        const spots = new Float32Array(MAX_SPOTS * 4);
        frame.spots
          .slice(0, MAX_SPOTS)
          .forEach(({ x, y, radius, density }, i) =>
            spots.set([x, y, radius, density], i * 4),
          );
        gl.uniform4fv(at.uSpot, spots);
      }
      gl.uniform3fv(at.uGround, frame.ground);
      gl.uniform3fv(at.uGrain, frame.grain);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      return true;
    },
  };
}
