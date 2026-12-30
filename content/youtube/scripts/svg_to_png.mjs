// Convert every generated SVG under content/youtube/**/assets/svg to PNG
// in the sibling assets/png folder. Usage: node svg_to_png.mjs
import { readdir, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");

async function walk(dir) {
  const out = [];
  let entries;
  try {
    entries = await readdir(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const e of entries) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === "node_modules") continue;
      out.push(...(await walk(full)));
    } else if (e.name.endsWith(".svg")) {
      out.push(full);
    }
  }
  return out;
}

const svgs = (await walk(root)).filter((p) => p.includes(`${path.sep}assets${path.sep}svg${path.sep}`));
for (const svgPath of svgs) {
  const pngDir = path.resolve(path.dirname(svgPath), "..", "png");
  await mkdir(pngDir, { recursive: true });
  const outName = path.basename(svgPath).replace(/\.svg$/, ".png");
  const outPath = path.join(pngDir, outName);
  const buf = await readFile(svgPath);
  await sharp(buf, { density: 144 }).png().toFile(outPath);
  console.log("PNG", path.relative(root, outPath));
}
console.log(`converted ${svgs.length} SVG files`);
