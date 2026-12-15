/* Vendored, unchanged: the core script of the Paper & Airbrush design system (namespace PaperAirbrush),
 * copied from its components/bundle.js on 2026-12-15. Keymind code does not edit this file; figure.js
 * mounts it. Its own comments are in Russian, as the system was written. */
/* @ds-bundle: {"format":4,"namespace":"PaperAirbrush","components":[{"name":"Paper"},{"name":"TimeOfDaySky"},{"name":"Slide"},{"name":"Marker"},{"name":"Button"},{"name":"RowList"},{"name":"AnswerOptions"},{"name":"UnderlineInput"},{"name":"StoryBar"},{"name":"GlassCard"}]} */
// Paper & Airbrush — переносимое ядро стиля: кремовая бумага с зерном, фигура аэрографом, два цвета,
// краска перетекает между сценами, палец притягивает её, касание пускает рябь, под текстом краска расступается.
// Без зависимостей: один классический скрипт, кладёт всё в window.PaperAirbrush.
(function () {
  "use strict";

  var VERTEX = "attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }";

  var FRAGMENT = [
    "#ifdef GL_FRAGMENT_PRECISION_HIGH",
    "precision highp float;",
    "#else",
    "precision mediump float;",
    "#endif",
    "uniform vec2 uRes, uMouse;",
    "uniform vec2 uZA, uZB;",
    "uniform float uT, uPx, uMix, uPtr;",
    "uniform vec3 uRip[5];",
    "uniform vec4 uA, uB;",
    "uniform vec3 uA1, uA2, uB1, uB2;",
    "uniform vec3 uG;",
    "float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }",
    "float noise(vec2 p) {",
    "  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);",
    "  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);",
    "}",
    "float fbm(vec2 p) { return .55 * noise(p) + .3 * noise(p * 2.03 + 7.1) + .15 * noise(p * 4.1 + 3.7); }",
    "float spray(float d, float len) { return smoothstep(-.004, .006, d) * exp(-max(d, 0.) / len); }",
    "float roundBox(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }",
    "float shape(vec4 s, vec2 p, float t) {",
    "  vec2 q = (p - s.yz) / s.w;",
    "  vec2 w = vec2(fbm(q * 1.7 + t * .11), fbm(q * 1.7 + 11. - t * .09)) - .5;",
    "  float id = s.x, d = 0.;",
    "  if (id < .5) {",
    "    for (int i = 0; i < 4; i++) {",
    "      float k = float(i);",
    "      float y = .30 - k * .26 + .09 * sin(q.x * (3.2 + k * .7) + k * 2.1 + t * (.28 + k * .05)) + w.y * .22;",
    "      d = y > q.y ? spray(y - q.y, .20 + .03 * k) : d;",
    "    }",
    "  } else if (id < 1.5) {",
    "    vec2 e = q + w * .06; float r = length(e);",
    "    float lit = clamp(.5 + dot(e, vec2(cos(t * .22 + .7), sin(t * .22 + .7))), 0., 1.);",
    "    d = smoothstep(.505, .49, r) * (.16 + 1.0 * pow(lit, 1.9));",
    "    d = max(d, .42 * exp(-max(r - .5, 0.) * 7.) * lit);",
    "  } else if (id < 2.5) {",
    "    for (int i = 0; i < 3; i++) {",
    "      float k = float(i);",
    "      float x = -.30 + k * .30 + .17 * sin(q.y * 2.3 + k * 1.3 + t * .33) + w.x * .25;",
    "      d = max(d, spray(q.x - x, .13));",
    "    }",
    "  } else if (id < 3.5) {",
    "    for (int i = 0; i < 4; i++) {",
    "      float k = float(i), an = .52 - k * .30 + sin(t * .3 + k) * .03;",
    "      vec2 e = mat2(cos(an), -sin(an), sin(an), cos(an)) * (q - vec2(-.20 + k * .13, -.02 - k * .05)) + w * .035;",
    "      float b = roundBox(e, vec2(.27, .36), .035);",
    "      d = b < 0. ? exp(b / .115) * .98 + .10 : d;",
    "    }",
    "  } else if (id < 4.5) {",
    "    float r = length(q + w * .12) * 4.2 - t * .16;",
    "    float f = fract(r);",
    "    d = smoothstep(0., .03, f) * pow(1. - f, 1.7) * smoothstep(1.02, .25, length(q));",
    "  } else if (id < 5.5) {",
    "    float x = q.x * 2.6 + w.x * 1.5 + sin(q.y * 1.4 + t * .2) * .35;",
    "    float f = fract(x);",
    "    d = smoothstep(0., .03, f) * pow(1. - f, 1.5) * smoothstep(-.75, .35, q.y + w.y * .6);",
    "  } else if (id < 6.5) {",
    "    float a = atan(q.y, q.x) + t * .09, r = length(q);",
    "    float f = fract(a / 6.28318 * 7. + r * .35 + w.x * .25);",
    "    d = smoothstep(0., .035, f) * pow(1. - f, 1.25) * smoothstep(.62, .50, r + w.y * .1) * smoothstep(.02, .2, r);",
    "  } else if (id < 7.5) {",
    "    float x = dot(q, vec2(.62, .78)) * 2.5 + w.x * .6 - t * .06;",
    "    float f = fract(x);",
    "    d = smoothstep(0., .02, f) * pow(1. - f, 1.6) * smoothstep(.95, .2, length(q * vec2(.8, .9)));",
    "  } else if (id < 8.5) {",
    "    float r = length(q * vec2(.8, 1.) + w * .2);",
    "    d = .95 * exp(-r * r * 2.6);",
    "  } else {",
    "    vec2 e = q * vec2(1., .86) + w * .06; float r = length(e);",
    "    float lit = .5 + .5 * clamp(dot(e, vec2(cos(t * .22 + 2.2), sin(t * .22 + 2.2))) * 2.4, -1., 1.);",
    "    d = spray(r - .27, .10) * (.55 + .65 * lit) * smoothstep(.62, .5, r);",
    "  }",
    "  return d;",
    "}",
    "float clear(vec2 z, float y, float n) { return 1. - .80 * smoothstep(.15, -.02, abs(y - z.x) - z.y + n); }",
    "void main() {",
    "  vec2 p = (gl_FragCoord.xy - .5 * uRes) / uRes.x;",
    "  vec2 cell = floor(gl_FragCoord.xy / max(uPx * .8, 1.));",
    "  float g = hash(cell), g2 = hash(floor(cell / 2.) + 91.7);",
    "  float light = 0.;",
    "  vec2 v = p - uMouse; float f = exp(-dot(v, v) * 15.) * uPtr;",
    "  vec2 q = p - v * f * .62 + vec2(-v.y, v.x) * f * .55;",
    "  for (int i = 0; i < 5; i++) {",
    "    vec3 r = uRip[i]; if (r.z < 0.) continue;",
    "    vec2 e = p - r.xy; float l = length(e), x = l - r.z * .95;",
    "    float w = sin(x * 46.) * exp(-x * x * 130.) * exp(-r.z * 1.5);",
    "    q -= e / max(l, .001) * w * .055; light += w * .20;",
    "  }",
    "  float zn = (fbm(p * 5. + 2.) - .5) * .12;",
    "  float d = shape(uA, q, uT) * clear(uZA, p.y, zn); vec3 c1 = uA1, c2 = uA2;",
    "  if (uMix > 0.) {",
    "    float n = fbm(q * 2.2 + 4.) * .8 + g * .14;",
    "    float k = smoothstep(n - .22, n + .22, uMix * 1.5 - .25);",
    "    d = mix(d, shape(uB, q, uT) * clear(uZB, p.y, zn), k); c1 = mix(c1, uB1, k); c2 = mix(c2, uB2, k);",
    "  }",
    "  d += f * .30 + light;",
    "  float gr = mix(g, g2, .3);",
    "  float e = clamp(d + (gr - .5) * .20, 0., 1.4);",
    "  e = mix(e, smoothstep(gr - .42, gr + .42, d), .42);",
    "  vec3 col = uG;",
    "  col = mix(col, mix(uG, c1, .50), smoothstep(.03, .34, e));",
    "  col = mix(col, c1, smoothstep(.26, .66, e));",
    "  col = mix(col, c2, smoothstep(.62, 1.02, e));",
    "  col = mix(col, vec3(1., .985, .94), clamp(f * f * .62 + max(light, 0.) * .9, 0., .8));",
    "  col += (g - .5) * .050 + (g2 - .5) * .022;",
    "  gl_FragColor = vec4(col, 1.);",
    "}"
  ].join("\n");

  var UNIFORMS = ["uRes", "uMouse", "uT", "uPx", "uMix", "uPtr", "uRip", "uA", "uB", "uZA", "uZB", "uA1", "uA2", "uB1", "uB2", "uG"];

  /** Фигуры шейдера по именам. ribbons уходят за край по вертикали — для фона экрана их лучше не брать. */
  var FIGURES = { dunes: 0, sphere: 1, ribbons: 2, fan: 3, rings: 4, curtains: 5, petals: 6, stripes: 7, glow: 8, halo: 9 };

  /** Пары красок [основная, светлая]. Порядок важен: первая — тело мазка, вторая — самое плотное место. */
  var PAINTS = {
    amber: ["#EDAE49", "#F7D58B"],
    blue: ["#7FA8FF", "#B7D0FF"],
    lilac: ["#B79BF5", "#E2C2FF"],
    coral: ["#FF7A59", "#FFB45E"],
    teal: ["#5CC7B5", "#B8E8CF"],
    right: ["#86DB84", "#C9F0A0"],
    wrong: ["#FF7B5C", "#FFAE7A"],
    rightNight: ["#2F6B3A", "#5CB86A"],
    wrongNight: ["#8A3A28", "#D4573A"]
  };

  var GROUND = { light: "#F6EFE3", dark: "#16110D" };

  var HEX = /^#([0-9a-f]{6})$/i;
  function rgb(hex) {
    var m = HEX.exec(String(hex).trim());
    if (!m) return [0.965, 0.937, 0.89];
    var n = parseInt(m[1], 16);
    return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
  }

  /**
   * Низкий уровень: шейдер на холсте. null — WebGL нет.
   * draw({time, from, to, mix, pointer:{x,y,on}, ripples:[[x,y,age]], ground}), где сцена — {bg:[shape,x,y,size], colors:[a,b], zone:[cy,halfH]}
   * в координатах шейдера: x ∈ [-.5, .5], y вверх, единица — ширина холста.
   */
  function createShader(canvas, maxDpr) {
    maxDpr = maxDpr || 2;
    var gl = canvas.getContext("webgl", { antialias: false, alpha: false, powerPreference: "high-performance" });
    if (!gl) return null;
    var u = {};
    var dpr = 1;
    var lost = false;

    function init() {
      function compile(type, source) {
        var sh = gl.createShader(type);
        gl.shaderSource(sh, source);
        gl.compileShader(sh);
        if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh) || "shader");
        return sh;
      }
      var program = gl.createProgram();
      gl.attachShader(program, compile(gl.VERTEX_SHADER, VERTEX));
      gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) || "link");
      gl.useProgram(program);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      var a = gl.getAttribLocation(program, "a");
      gl.enableVertexAttribArray(a);
      gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
      UNIFORMS.forEach(function (name) {
        u[name] = gl.getUniformLocation(program, name);
      });
    }

    try {
      init();
    } catch (err) {
      console.warn("Paper: шейдер выключен", err);
      return null;
    }

    function onLost(e) {
      e.preventDefault();
      lost = true;
    }
    function onRestored() {
      try {
        init();
        lost = false;
        resize();
      } catch (e) {
        lost = true;
      }
    }
    canvas.addEventListener("webglcontextlost", onLost);
    canvas.addEventListener("webglcontextrestored", onRestored);

    function resize() {
      dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
      var rect = canvas.getBoundingClientRect();
      canvas.width = Math.max(1, Math.round(rect.width * dpr));
      canvas.height = Math.max(1, Math.round(rect.height * dpr));
      gl.viewport(0, 0, canvas.width, canvas.height);
    }

    function draw(f) {
      if (lost) return;
      var ripples = new Float32Array(15).fill(-1);
      f.ripples.slice(-5).forEach(function (r, i) {
        ripples.set(r, i * 3);
      });
      gl.uniform2f(u.uRes, canvas.width, canvas.height);
      gl.uniform1f(u.uPx, dpr);
      gl.uniform1f(u.uT, f.time);
      gl.uniform2f(u.uMouse, f.pointer.x, f.pointer.y);
      gl.uniform1f(u.uPtr, f.pointer.on);
      gl.uniform3fv(u.uRip, ripples);
      gl.uniform2fv(u.uZA, f.from.zone);
      gl.uniform2fv(u.uZB, f.to.zone);
      gl.uniform4fv(u.uA, f.from.bg);
      gl.uniform4fv(u.uB, f.to.bg);
      gl.uniform1f(u.uMix, f.mix);
      gl.uniform3fv(u.uA1, rgb(f.from.colors[0]));
      gl.uniform3fv(u.uA2, rgb(f.from.colors[1]));
      gl.uniform3fv(u.uB1, rgb(f.to.colors[0]));
      gl.uniform3fv(u.uB2, rgb(f.to.colors[1]));
      gl.uniform3fv(u.uG, rgb(f.ground || GROUND.light));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    resize();
    return {
      resize: resize,
      draw: draw,
      dispose: function () {
        canvas.removeEventListener("webglcontextlost", onLost);
        canvas.removeEventListener("webglcontextrestored", onRestored);
      }
    };
  }

  var MORPH = 1.1;
  function now() {
    return performance.now() / 1000;
  }
  function ease(x) {
    return x < 0 ? 0 : x > 1 ? 1 : x * x * (3 - 2 * x);
  }

  /**
   * Бумага на холсте. scene: {shape, x (доля ширины), y (px от верха холста), size (диаметр, px), colors:[a,b]}.
   * Опции: morphKey, clear (селектор или элемент — под ним краска расступается), ground ("auto" — берёт --ground со страницы),
   * maxDpr (1.5), reduceMotion (по умолчанию — из настроек системы).
   */
  function mountPaper(canvas, opts) {
    opts = opts || {};
    var reduce =
      opts.reduceMotion != null
        ? !!opts.reduceMotion
        : !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    var state = { from: opts.scene, to: opts.scene, began: -100, key: opts.morphKey || "" };
    var clearTarget = opts.clear || null;
    var groundOpt = opts.ground || "auto";

    var sh = createShader(canvas, opts.maxDpr || 1.5);
    if (!sh) {
      // Без WebGL — мягкое пятно на CSS, чтобы экран не остался пустым.
      var flat = function (s) {
        var r = Math.round((s.size / 2) * 1.3);
        canvas.style.background =
          "radial-gradient(circle " + r + "px at " + s.x * 100 + "% " + s.y + "px, " + s.colors[1] + " 0%, " + s.colors[0] + " 45%, transparent 100%)";
      };
      flat(opts.scene);
      return {
        update: function (s) {
          flat(s);
        },
        setClear: function () {},
        setGround: function () {},
        destroy: function () {},
        webgl: false
      };
    }

    var size = { w: 1, h: 1, left: 0, top: 0 };
    function measure() {
      var r = canvas.getBoundingClientRect();
      size.w = r.width || 1;
      size.h = r.height || 1;
      size.left = r.left;
      size.top = r.top;
      sh.resize();
    }
    var observer = new ResizeObserver(measure);
    observer.observe(canvas);
    measure();

    var pointer = { x: 0, y: 0, tx: 0, ty: 0, on: 0, ton: 0 };
    var ripples = [];
    function toGl(cx, cy) {
      return [(cx - size.left - size.w / 2) / size.w, -(cy - size.top - size.h / 2) / size.w];
    }
    function onDown(e) {
      if (!e.isPrimary) return;
      var p = toGl(e.clientX, e.clientY);
      if (!reduce) ripples.push({ x: p[0], y: p[1], t: now() });
      if (pointer.on < 0.02) {
        pointer.x = p[0];
        pointer.y = p[1];
      }
      pointer.tx = p[0];
      pointer.ty = p[1];
      pointer.ton = 1;
    }
    function onMove(e) {
      if (!e.isPrimary) return;
      var p = toGl(e.clientX, e.clientY);
      if (pointer.on < 0.02) {
        pointer.x = p[0];
        pointer.y = p[1];
      }
      pointer.tx = p[0];
      pointer.ty = p[1];
      if (e.pointerType === "mouse" || e.buttons) pointer.ton = 1;
    }
    function onUp(e) {
      if (e.pointerType !== "mouse") pointer.ton = 0;
    }
    function onLeave() {
      pointer.ton = 0;
    }
    window.addEventListener("pointerdown", onDown, { passive: true });
    window.addEventListener("pointermove", onMove, { passive: true });
    window.addEventListener("pointerup", onUp, { passive: true });
    window.addEventListener("pointercancel", onUp, { passive: true });
    document.documentElement.addEventListener("pointerleave", onLeave);

    // Раз в полсекунды сверяем полосу «под текстом» и цвет бумаги — дёшево и успевает за раскладкой и темой.
    var zone = [9, 0];
    var ground = GROUND.light;
    var checkedAt = -1;
    function check(t) {
      if (t - checkedAt < 0.5) return;
      checkedAt = t;
      var box = typeof clearTarget === "string" ? document.querySelector(clearTarget) : clearTarget;
      if (box) {
        var r = box.getBoundingClientRect();
        var top = r.top - size.top;
        zone = [(size.h / 2 - top - r.height / 2) / size.w, r.height / 2 / size.w];
      } else {
        zone = [9, 0];
      }
      if (groundOpt === "auto") {
        var g = getComputedStyle(canvas).getPropertyValue("--ground").trim();
        ground = HEX.test(g) ? g : GROUND.light;
      } else {
        ground = groundOpt;
      }
    }
    function toScene(p) {
      return { bg: [p.shape, p.x - 0.5, (size.h / 2 - p.y) / size.w, p.size / size.w], colors: p.colors, zone: zone };
    }

    var raf = 0;
    var last = now();
    var odd = false;
    function frame() {
      raf = requestAnimationFrame(frame);
      if (document.hidden) return;
      var t = now();
      var dt = Math.min(Math.max(t - last, 0), 0.1);
      last = t;
      check(t);
      var age = t - state.began;
      pointer.x += (pointer.tx - pointer.x) * (1 - Math.exp(-dt * 7));
      pointer.y += (pointer.ty - pointer.y) * (1 - Math.exp(-dt * 7));
      pointer.on += (pointer.ton - pointer.on) * (1 - Math.exp(-dt * 4));
      while (ripples.length && t - ripples[0].t > 3) ripples.shift();
      // В покое краска еле дышит: хватает 30 кадров в секунду.
      var calm = age > MORPH + 0.2 && ripples.length === 0 && pointer.on < 0.01 && pointer.ton === 0;
      odd = !odd;
      if (calm && odd) return;
      sh.draw({
        time: reduce ? 20 : (t % 3600) + 20,
        from: toScene(state.from),
        to: toScene(state.to),
        mix: reduce ? 1 : ease(age / MORPH),
        pointer: { x: pointer.x, y: pointer.y, on: reduce ? 0 : pointer.on },
        ripples: ripples.map(function (r) {
          return [r.x, r.y, t - r.t];
        }),
        ground: ground
      });
    }
    raf = requestAnimationFrame(frame);

    return {
      webgl: true,
      /** Новый morphKey — краска перетекает в новую сцену (1.1 с). Тот же ключ — фигура просто встаёт на новое место. */
      update: function (scene, morphKey) {
        if (morphKey != null && morphKey !== state.key) {
          state.from = state.to;
          state.began = now();
          state.key = morphKey;
        } else if (now() - state.began > MORPH) {
          state.from = scene;
        }
        state.to = scene;
      },
      /** Пустить рябь из точки экрана (например, из нажатой кнопки ответа). */
      ripple: function (clientX, clientY) {
        if (reduce) return;
        var p = toGl(clientX, clientY);
        ripples.push({ x: p[0], y: p[1], t: now() });
      },
      setClear: function (target) {
        clearTarget = target;
        checkedAt = -1;
      },
      setGround: function (g) {
        groundOpt = g;
        checkedAt = -1;
      },
      destroy: function () {
        cancelAnimationFrame(raf);
        observer.disconnect();
        window.removeEventListener("pointerdown", onDown);
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        window.removeEventListener("pointercancel", onUp);
        document.documentElement.removeEventListener("pointerleave", onLeave);
        sh.dispose();
      }
    };
  }

  // ---------- Небо по времени суток ----------

  function hm(hours, minutes) {
    return hours * 60 + (minutes || 0);
  }
  // Опорные точки: x — % ширины, y — px от верха, size — диаметр; colors — блик, тело, край.
  var SKY_KEYS = [
    { at: hm(0), x: 80, y: 190, size: 280, colors: ["#F3F6FF", "#B7D0FF", "#7FA8FF"], moon: 1, accent: "#7FA8FF" },
    { at: hm(4, 30), x: 72, y: 230, size: 270, colors: ["#F3F6FF", "#B7D0FF", "#7FA8FF"], moon: 1, accent: "#7FA8FF" },
    { at: hm(6, 30), x: 0, y: 420, size: 230, colors: ["#FFE9D6", "#FFB79E", "#FFB79E"], moon: 0, accent: "#FFB79E" },
    { at: hm(9), x: 3, y: 330, size: 320, colors: ["#FFE3C8", "#FF9F80", "#FF9F80"], moon: 0, accent: "#FFA58F" },
    { at: hm(13), x: 85, y: 210, size: 300, colors: ["#FFD873", "#FFB14A", "#FFB14A"], moon: 0, accent: "#FFB14A" },
    { at: hm(17), x: 90, y: 260, size: 330, colors: ["#FFD38A", "#FF9F5A", "#FFB14A"], moon: 0, accent: "#FFB14A" },
    { at: hm(19, 30), x: 95, y: 340, size: 380, colors: ["#FFC9A8", "#FF7B5C", "#B79BF5"], moon: 0, accent: "#FFA58F" },
    { at: hm(21, 30), x: 92, y: 400, size: 340, colors: ["#E9B8D8", "#B77BB0", "#7F7FD8"], moon: 0, accent: "#C7A6F2" },
    { at: hm(22, 30), x: 82, y: 200, size: 280, colors: ["#F3F6FF", "#B7D0FF", "#7FA8FF"], moon: 1, accent: "#7FA8FF" },
    { at: hm(24), x: 80, y: 190, size: 280, colors: ["#F3F6FF", "#B7D0FF", "#7FA8FF"], moon: 1, accent: "#7FA8FF" }
  ];
  // Маркер на тёмной бумаге темнее, чтобы светлый текст на нём читался.
  var DARK_ACCENT = { "#7FA8FF": "#3D5A99", "#FFB79E": "#8A4A36", "#FFA58F": "#8A3A28", "#FFB14A": "#7A5418", "#C7A6F2": "#5B4691" };
  var DUSK_FROM = hm(19);
  var DUSK_TO = hm(22, 15);

  function mixHex(a, b, t) {
    var ca = rgb(a);
    var cb = rgb(b);
    return (
      "#" +
      ca
        .map(function (v, i) {
          return Math.round((v + (cb[i] - v) * t) * 255)
            .toString(16)
            .padStart(2, "0");
        })
        .join("")
    ).toUpperCase();
  }

  /** Небо на минуту суток: сцена для mountPaper и цвет маркера для подписи. key меняется на sun / dusk / moon — передайте его как morphKey. */
  function skyScene(minutes, width, dark) {
    var m = ((minutes % 1440) + 1440) % 1440;
    var i = 0;
    while (i < SKY_KEYS.length - 2 && SKY_KEYS[i + 1].at <= m) i++;
    var a = SKY_KEYS[i];
    var b = SKY_KEYS[i + 1];
    var t = ease((m - a.at) / (b.at - a.at));
    var moon = a.moon === b.moon ? a.moon : t < 0.5 ? a.moon : b.moon;
    var accent = t < 0.5 ? a.accent : b.accent;
    if (dark) accent = DARK_ACCENT[accent] || accent;
    var c = [0, 1, 2].map(function (k) {
      return mixHex(a.colors[k], b.colors[k], t);
    });
    var glow = c[0], body = c[1], edge = c[2];
    var size = a.size + (b.size - a.size) * t;
    var x = (a.x + (b.x - a.x) * t) / 100;
    var y = Math.max(size * 0.3, a.y + (b.y - a.y) * t - 70);
    if (m >= DUSK_FROM && m < DUSK_TO) {
      return { shape: 0, x: 0.5, y: 150, size: width * 1.15, colors: [edge, body], key: "dusk", accent: accent };
    }
    if (moon === 1) return { shape: 1, x: x, y: y, size: size, colors: [edge, body], key: "moon", accent: accent };
    return { shape: 1, x: x, y: y, size: size, colors: [body, glow], key: "sun", accent: accent };
  }

  window.PaperAirbrush = {
    createShader: createShader,
    mountPaper: mountPaper,
    skyScene: skyScene,
    FIGURES: FIGURES,
    PAINTS: PAINTS,
    GROUND: GROUND
  };
})();
