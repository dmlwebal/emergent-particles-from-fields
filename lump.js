// The exact shape of one round lump holding a chosen charge Q, found by letting its
// energy run downhill at fixed charge. Same equations as fields.js, but only the
// distance r from the centre matters, so it takes a fraction of a second.
//   u = matter field, s = Higgs-like field, w = turning rate as felt locally
//   (r^2 w')' = 2 e^2 u^2 w r^2 ;  Q = integral of 2 w u^2
// o.box: the lump sits in a ball of radius n*h filled with an even background of the opposite charge, as in the
// simulation's wrapped-round box, instead of in endless empty space. No electric field then leaves the ball.
(function () {
'use strict';
function tri(a, b, c, d, n) { const x = new Float64Array(n), k = new Float64Array(n); k[0] = c[0] / b[0]; x[0] = d[0] / b[0]; for (let i = 1; i < n; i++) { const m = b[i] - a[i] * k[i - 1]; k[i] = c[i] / m; x[i] = (d[i] - a[i] * x[i - 1]) / m; } for (let i = n - 2; i >= 0; i--) x[i] -= k[i] * x[i + 1]; return x; }
function solve({ f2, g2, e }, Q, from, o = {}) {
  const h = o.h || 0.25, n = o.n || 240, m = Math.sqrt(f2), P = 4 * Math.PI, V = new Float64Array(n), S = new Float64Array(n + 1), r = new Float64Array(n);
  for (let i = 0; i < n; i++) { r[i] = (i + 0.5) * h; V[i] = P * ((i + 1) ** 3 - i ** 3) * h ** 3 / 3; } for (let i = 0; i <= n; i++) S[i] = P * (i * h) ** 2 / h;
  let u, s; if (from) { u = Float64Array.from(from.u); s = Float64Array.from(from.s); } else { const R = Math.max(4.2 / m, (2 * Q / g2) ** 0.25); u = r.map(x => x < R ? Math.sin(Math.PI * x / R) / x * R / 3 : 1e-6); s = r.map(x => 0.5 * (1 + Math.tanh(x - R))); }
  const a = new Float64Array(n), b = new Float64Array(n), c = new Float64Array(n), d = new Float64Array(n); let w, om = 0, last = 1e9, E = 0, it = 0; const tau = o.tau || 1;
  const all = P / 3 * (n * h) ** 3, ball = o.box && e > 0;
  const field = () => { if (ball) { for (let i = 0; i < n; i++) { a[i] = -S[i]; c[i] = i < n - 1 ? -S[i + 1] : 0; b[i] = S[i] + (i < n - 1 ? S[i + 1] : 0) + 2 * e * e * u[i] * u[i] * V[i]; d[i] = e * e * Q / all * V[i]; } w = tri(a, b, c, d, n); om = w[0]; return; }
    for (let i = 0; i < n; i++) { a[i] = -S[i]; c[i] = i < n - 1 ? -S[i + 1] : 0; b[i] = S[i] + (i < n - 1 ? S[i + 1] : P * n * h) + 2 * e * e * u[i] * u[i] * V[i]; d[i] = i < n - 1 ? 0 : P * n * h; } // far edge joins on to 1/r
    w = tri(a, b, c, d, n); let I = 0; for (let i = 0; i < n; i++) I += 2 * w[i] * u[i] * u[i] * V[i]; om = Q / I; for (let i = 0; i < n; i++) w[i] *= om; };
  for (it = 0; it < (o.max || 20000); it++) { field();
    for (let i = 0; i < n; i++) { a[i] = -tau * S[i] / V[i]; c[i] = i < n - 1 ? -tau * S[i + 1] / V[i] : 0; b[i] = 1 + tau * (S[i] + S[i + 1]) / V[i] + tau * f2 * s[i] * s[i]; d[i] = u[i] * (1 + tau * w[i] * w[i]); } const u1 = tri(a, b, c, d, n);
    for (let i = 0; i < n; i++) { b[i] = 1 + tau * (S[i] + (i < n - 1 ? S[i + 1] : 0)) / V[i] + tau * (0.5 * g2 * s[i] * s[i] + 2 * f2 * u1[i] * u1[i]); d[i] = s[i] * (1 + tau * 0.5 * g2); } s = tri(a, b, c, d, n); u = u1;
    if (it % 200 === 199) { field(); E = ball ? 0 : 0.5 * om * Q; if (ball) for (let i = 0; i < n; i++) E += V[i] * (w[i] * u[i]) ** 2 + (i < n - 1 ? S[i + 1] * (w[i + 1] - w[i]) ** 2 / (2 * e * e) : 0); for (let i = 0; i < n; i++) { const du = i < n - 1 ? u[i + 1] - u[i] : -u[i], ds = i < n - 1 ? s[i + 1] - s[i] : 0; E += S[i + 1] * (du * du + 0.5 * ds * ds) + V[i] * (f2 * s[i] * s[i] * u[i] * u[i] + g2 / 8 * (s[i] * s[i] - 1) ** 2); }
      if (Math.abs(E / last - 1) < 1e-8) break; last = E; } }
  let q = 0, R = 0; for (let i = 0; i < n; i++) { q += 2 * w[i] * u[i] * u[i] * V[i]; if (q < 0.9 * Q) R = r[i]; }
  return { u, s, w, h, n, Q, E, om, free: m, perQ: E / Q, R90: R, holds: s[0] < 0.6 && R < 0.6 * n * h, bound: E / Q < m && s[0] < 0.6, it };
}
const api = { solve }; if (typeof module !== 'undefined') module.exports = api; else window.QLump = api;
})();
