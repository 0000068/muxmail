// Node 22.2+. Emit straight RGBA PNGs and uncompressed BGRA+AND-mask ICO
// frames, including small frames for the Windows shell and NSIS.
import { mkdirSync, writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

const dir = new URL("../src-tauri/icons/", import.meta.url);
mkdirSync(dir, { recursive: true });
const save = (name, data) => writeFileSync(new URL(name, dir), data);
const strokes = [
  [7, 10, 16, 17], [16, 17, 25, 10], [7, 10, 7, 22],
  [7, 22, 25, 22], [25, 22, 25, 10], [7, 10, 25, 10],
];
const clamp = (v) => Math.max(0, Math.min(1, v));

function raster(n) {
  const rgba = Buffer.alloc(n * n * 4);
  for (let row = 0; row < n; row++) {
    for (let col = 0; col < n; col++) {
      const x = (col + 0.5) * 32 / n, y = (row + 0.5) * 32 / n;
      const corner = Math.hypot(Math.max(Math.abs(x - 16) - 9, 0), Math.max(Math.abs(y - 16) - 9, 0));
      const alpha = clamp(0.5 + (6 - corner) * n / 32);
      const distance = Math.min(...strokes.map(([a, b, c, d]) => {
        const dx = c - a, dy = d - b;
        const t = clamp(((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy));
        return Math.hypot(x - a - t * dx, y - b - t * dy);
      }));
      const ink = clamp(0.5 + (0.95 - distance) * n / 32);
      const i = (row * n + col) * 4;
      rgba[i] = 25 + 139 * ink;
      rgba[i + 1] = 47 + 197 * ink;
      rgba[i + 2] = 49 + 167 * ink;
      rgba[i + 3] = Math.round(255 * alpha);
    }
  }
  return rgba;
}

function chunk(name, data) {
  const out = Buffer.alloc(data.length + 12);
  out.writeUInt32BE(data.length);
  out.write(name, 4, 4, "ascii");
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, -4)), out.length - 4);
  return out;
}

function png(n) {
  const pixels = raster(n), header = Buffer.alloc(13);
  header.writeUInt32BE(n);
  header.writeUInt32BE(n, 4);
  header.set([8, 6], 8); // 8-bit RGBA
  const stride = n * 4, rows = Buffer.alloc(n * (stride + 1));
  for (let y = 0; y < n; y++) pixels.copy(rows, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", header), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

function icoFrame(n) {
  const pixels = raster(n), maskStride = Math.ceil(n / 32) * 4;
  const frame = Buffer.alloc(40 + pixels.length + maskStride * n);
  frame.writeUInt32LE(40);
  frame.writeInt32LE(n, 4);
  frame.writeInt32LE(2 * n, 8); // XOR bitmap followed by AND mask
  frame.writeUInt16LE(1, 12);
  frame.writeUInt16LE(32, 14);
  frame.writeUInt32LE(pixels.length, 20);
  for (let row = 0; row < n; row++) {
    for (let x = 0; x < n; x++) {
      const src = ((n - 1 - row) * n + x) * 4, dest = 40 + (row * n + x) * 4;
      frame.set([pixels[src + 2], pixels[src + 1], pixels[src], pixels[src + 3]], dest);
      if (pixels[src + 3] === 0) {
        frame[40 + pixels.length + row * maskStride + (x >> 3)] |= 0x80 >> (x % 8);
      }
    }
  }
  return frame;
}

for (const [name, n] of [["32x32", 32], ["128x128", 128], ["128x128@2x", 256], ["icon", 256]]) {
  save(`${name}.png`, png(n));
}
const sizes = [16, 32, 48, 256], table = Buffer.alloc(6 + 16 * sizes.length);
table.writeUInt16LE(1, 2);
table.writeUInt16LE(sizes.length, 4);
let offset = table.length;
const frames = sizes.map((n, i) => {
  const frame = icoFrame(n), entry = 6 + i * 16;
  table.set([n % 256, n % 256], entry);
  table.writeUInt16LE(1, entry + 4);
  table.writeUInt16LE(32, entry + 6);
  table.writeUInt32LE(frame.length, entry + 8);
  table.writeUInt32LE(offset, entry + 12);
  offset += frame.length;
  return frame;
});
save("icon.ico", Buffer.concat([table, ...frames]));
