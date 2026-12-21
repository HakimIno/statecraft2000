// Bake a fictional relief from the local Chiang Mai study. Run from the repo root.
const fs = require('node:fs');
const side = 1001;
const raw = fs.readFileSync('assets/source/heightmaps/chiang-mai/chiang-mai.r16');
if (raw.length !== side * side * 2) throw new Error('Expected 1001 × 1001 heights');
const h = new Float64Array(side * side);
function smooth(t) {
  t = Math.max(0, Math.min(1, t));
  return t * t * (3 - 2 * t);
}
for (let z = 0; z < side; z++) {
  for (let x = 0; x < side; x++) {
    const i = z * side + x;
    const elevation = Math.max(6, (raw.readUInt16LE(i * 2) - 285) * 0.78);
    // Grade a terrace for each opening town and taper into the foothills.
    const townX = x < 330 ? 80 : 580;
    const townZ = z < 350 ? 100 : 600;
    const distance = Math.hypot(x - townX, z - townZ);
    const terrace = (raw.readUInt16LE((townZ * side + townX) * 2) - 285) * 0.78;
    const land = terrace + (elevation - terrace) * smooth((distance - 32) / 44);
    // Flat river beds in the two reserved southern strips of the bundled scenarios.
    const bank = Math.min(Math.abs(z - 495), Math.abs(z - 995)) - 6;
    const spur = Math.sin(0.047*x + 0.031*z) + 0.55*Math.sin(0.13*x - 0.089*z);
    const ramp = (3.9 + 0.63*spur) * Math.max(0, bank);
    h[i] = Math.min(land, ramp) * smooth(bank / 22);
  }
}
// Limit the grade along either axis so a 35 degree camera never hides one
// ground parcel behind another. Smooth out ridges left by the slope limit.
for (const stride of [1, side]) {
  for (let j = 0; j < side; j++) {
    const base = j * (stride === 1 ? side : 1);
    for (const step of [stride, -stride]) {
      let k = base + (step > 0 ? 0 : (side - 1) * stride);
      for (let n = 1; n < side; n++) {
        k += step;
        h[k] = Math.min(h[k], h[k - step] + 5);
      }
    }
  }
}
for (let pass = 0; pass < 4; pass++) {
  for (const stride of [1, side]) {
    const prev = h.slice();
    for (let i = 0; i < h.length; i++) {
      const c = Math.floor(i / stride) % side;
      h[i] = (prev[c ? i - stride : i] + 2 * prev[i] + prev[c < side - 1 ? i + stride : i]) / 4;
    }
  }
}
const out = Buffer.alloc(raw.length);
h.forEach((v, i) => out.writeUInt16LE(Math.round(v * 10), i * 2));
fs.mkdirSync('assets/runtime/terrain', {recursive: true});
fs.writeFileSync('assets/runtime/terrain/valley.r16', out);
