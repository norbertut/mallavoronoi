// Visor 3D minimo en WebGL2, sin librerias (funciona sin internet).
// Malla en naranja de la marca, sombreado plano calculado en el shader.
// Arrastrar = girar, rueda = acercar, doble clic = encuadrar.
"use strict";

function createViewer(canvas) {
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: true });
  if (!gl) return null;

  const vs = `#version 300 es
    in vec3 aPos;
    uniform mat4 uMVP;
    out vec3 vPos;
    void main() { vPos = aPos; gl_Position = uMVP * vec4(aPos, 1.0); }`;
  const fs = `#version 300 es
    precision highp float;
    in vec3 vPos;
    uniform vec3 uEye;
    out vec4 outColor;
    void main() {
      vec3 n = normalize(cross(dFdx(vPos), dFdy(vPos)));
      vec3 v = normalize(uEye - vPos);
      if (dot(n, v) < 0.0) n = -n;
      vec3 key = normalize(vec3(0.35, -0.45, 0.82));
      float head = max(dot(n, v), 0.0);
      float dif = max(dot(n, key), 0.0);
      float spec = pow(max(dot(reflect(-key, n), v), 0.0), 24.0);
      vec3 base = vec3(1.0, 0.569, 0.302);   // #FF914D
      vec3 col = base * (0.22 + 0.48 * head + 0.40 * dif) + vec3(0.12) * spec;
      outColor = vec4(min(col, vec3(1.0)), 1.0);
    }`;

  function compile(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    return s;
  }
  const prog = gl.createProgram();
  gl.attachShader(prog, compile(gl.VERTEX_SHADER, vs));
  gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  const aPos = gl.getAttribLocation(prog, "aPos");
  const uMVP = gl.getUniformLocation(prog, "uMVP");
  const uEye = gl.getUniformLocation(prog, "uEye");

  const vao = gl.createVertexArray();
  const vbo = gl.createBuffer();
  const ibo = gl.createBuffer();
  let count = 0;
  let radius = 1;
  const cam = { yaw: -0.9, pitch: 0.45, dist: 3 };

  // --- matrices (columna mayor) ---
  function perspective(fovy, aspect, near, far) {
    const f = 1 / Math.tan(fovy / 2), nf = 1 / (near - far);
    return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * nf, -1, 0, 0, 2 * far * near * nf, 0];
  }
  function lookAt(e, t, u) {
    let zx = e[0] - t[0], zy = e[1] - t[1], zz = e[2] - t[2];
    let l = Math.hypot(zx, zy, zz); zx /= l; zy /= l; zz /= l;
    let xx = u[1] * zz - u[2] * zy, xy = u[2] * zx - u[0] * zz, xz = u[0] * zy - u[1] * zx;
    l = Math.hypot(xx, xy, xz); xx /= l; xy /= l; xz /= l;
    const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
    return [xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0,
      -(xx * e[0] + xy * e[1] + xz * e[2]), -(yx * e[0] + yy * e[1] + yz * e[2]), -(zx * e[0] + zy * e[1] + zz * e[2]), 1];
  }
  function mul(a, b) {
    const r = new Array(16);
    for (let c = 0; c < 4; c++)
      for (let row = 0; row < 4; row++)
        r[c * 4 + row] = a[row] * b[c * 4] + a[4 + row] * b[c * 4 + 1] + a[8 + row] * b[c * 4 + 2] + a[12 + row] * b[c * 4 + 3];
    return r;
  }

  let pending = false;
  function draw() {
    pending = false;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!count) return;
    const cp = Math.cos(cam.pitch);
    const eye = [cam.dist * cp * Math.cos(cam.yaw), cam.dist * cp * Math.sin(cam.yaw), cam.dist * Math.sin(cam.pitch)];
    const proj = perspective(0.75, w / h, cam.dist * 0.01, cam.dist + radius * 4);
    const view = lookAt(eye, [0, 0, 0], [0, 0, 1]);
    gl.useProgram(prog);
    gl.uniformMatrix4fv(uMVP, false, new Float32Array(mul(proj, view)));
    gl.uniform3fv(uEye, eye);
    gl.enable(gl.DEPTH_TEST);
    gl.bindVertexArray(vao);
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0);
  }
  function redraw() { if (!pending) { pending = true; requestAnimationFrame(draw); } }

  function frame() { cam.yaw = -0.9; cam.pitch = 0.45; cam.dist = radius * 2.6; redraw(); }

  // Formato del servidor: u32 nv, u32 nf, f32[nv*3], u32[nf*3] (little-endian).
  function load(buffer) {
    const dv = new DataView(buffer);
    const nv = dv.getUint32(0, true), nf = dv.getUint32(4, true);
    const pos = new Float32Array(buffer.slice(8, 8 + nv * 12));
    const idx = new Uint32Array(buffer, 8 + nv * 12, nf * 3);
    // Centrar en el origen (mejor precision y giro alrededor de la pieza).
    const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < pos.length; i += 3)
      for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], pos[i + k]); hi[k] = Math.max(hi[k], pos[i + k]); }
    const c = [0, 1, 2].map(k => (lo[k] + hi[k]) / 2);
    for (let i = 0; i < pos.length; i += 3) for (let k = 0; k < 3; k++) pos[i + k] -= c[k];
    radius = Math.max(1e-6, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2);
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, pos, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    count = nf * 3;
    frame();
  }

  function clear() { count = 0; redraw(); }

  // --- interaccion ---
  let drag = null;
  canvas.addEventListener("pointerdown", e => { drag = { x: e.clientX, y: e.clientY }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", e => {
    if (!drag) return;
    cam.yaw -= (e.clientX - drag.x) * 0.008;
    cam.pitch = Math.max(-1.5, Math.min(1.5, cam.pitch + (e.clientY - drag.y) * 0.008));
    drag = { x: e.clientX, y: e.clientY };
    redraw();
  });
  canvas.addEventListener("pointerup", () => { drag = null; });
  canvas.addEventListener("pointercancel", () => { drag = null; });
  canvas.addEventListener("wheel", e => {
    e.preventDefault();
    cam.dist = Math.max(radius * 0.3, Math.min(radius * 12, cam.dist * Math.exp(e.deltaY * 0.0012)));
    redraw();
  }, { passive: false });
  canvas.addEventListener("dblclick", frame);
  new ResizeObserver(redraw).observe(canvas);

  return { load, clear, redraw };
}
