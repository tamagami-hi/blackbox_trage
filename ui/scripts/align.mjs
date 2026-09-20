import { chromium } from "playwright";

const url = process.argv[2] ?? "http://127.0.0.1:8231/";
const width = Number(process.argv[3] ?? 1920);
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width, height: 1200 } });
const problems = [];
page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
page.on("pageerror", (e) => problems.push(String(e)));
await page.goto(url, { waitUntil: "load" });
await page.waitForTimeout(3200);

const out = await page.evaluate(() => {
  const grid = document.querySelector(".grid");
  const panels = [...grid.children].map((n) => {
    const r = n.getBoundingClientRect();
    return {
      name: n.querySelector("h2")?.textContent?.trim() ?? "?",
      x: Math.round(r.x), right: Math.round(r.right),
      y: Math.round(r.y), bottom: Math.round(r.bottom),
      w: Math.round(r.width), h: Math.round(r.height),
    };
  });
  const labels = [...document.querySelectorAll(".facts")].map((f) => {
    const dd = f.querySelector("dd");
    return dd ? Math.round(dd.getBoundingClientRect().x) : null;
  }).filter((v) => v !== null);
  return {
    panels,
    labels,
    scrollW: document.documentElement.scrollWidth,
    clientW: document.documentElement.clientWidth,
    flow: (() => {
      const s = document.querySelector(".flow");
      if (!s) return null;
      const r = s.getBoundingClientRect();
      const label = document.querySelector(".flow .node-label");
      return {
        w: Math.round(r.width), h: Math.round(r.height),
        fontPx: label ? getComputedStyle(label).fontSize : "?",
      };
    })(),
  };
});

const rows = {};
for (const p of out.panels) (rows[p.y] ??= []).push(p);
const ys = Object.keys(rows).sort((a, b) => a - b);
console.log(`viewport ${width}`);
let maxRagged = 0;
for (const y of ys) {
  const set = rows[y];
  const bottoms = set.map((s) => s.bottom);
  const ragged = Math.max(...bottoms) - Math.min(...bottoms);
  maxRagged = Math.max(maxRagged, ragged);
  console.log(`  row y=${y}  ragged=${ragged}px  right=${Math.max(...set.map(s=>s.right))}`);
  for (const s of set) console.log(`     ${s.name.padEnd(22)} ${String(s.x).padStart(5)}→${String(s.right).padStart(5)}  h=${s.h}`);
}

const edges = [...new Set(out.panels.flatMap((p) => [p.x, p.right]))].sort((a, b) => a - b);
console.log(`\nvertical edges: ${edges.join(", ")}`);
const lefts = [...new Set(out.panels.map((p) => p.x))].sort((a, b) => a - b);
const rights = [...new Set(out.panels.map((p) => p.right))].sort((a, b) => a - b);
const nearIn = (list, kind) => {
  const bad = [];
  for (let i = 0; i < list.length - 1; i++) {
    const d = list[i + 1] - list[i];
    if (d >= 1 && d <= 30) bad.push(`${list[i]}→${list[i + 1]} (${d}px)`);
  }
  console.log(`  ${kind} edges: ${list.join(", ")}  near-miss: ${bad.length === 0 ? "NONE" : bad.join(", ")}`);
  return bad.length;
};
let bad = 0;
bad += nearIn(lefts, "left ");
bad += nearIn(rights, "right");
const gutters = [...new Set(out.panels.flatMap((p) => rights.filter((r) => r < p.x).map((r) => p.x - r)).filter((d) => d > 0 && d < 40))];
console.log(`  gutter widths in play: ${gutters.sort((a, b) => a - b).join(", ")}px`);
console.log(`accidental near-alignments: ${bad === 0 ? "NONE" : bad}`);
console.log(`max row raggedness: ${maxRagged}px`);
const uniqLabels = [...new Set(out.labels)].sort((a, b) => a - b);
console.log(`facts value-column x positions: ${uniqLabels.join(", ")}`);
console.log(`flow: ${JSON.stringify(out.flow)}`);
console.log(`overflow: ${out.scrollW > out.clientW ? `YES ${out.scrollW}>${out.clientW}` : "none"}`);
console.log(`console errors: ${problems.length === 0 ? "none" : problems.join(" | ")}`);

await page.screenshot({ path: `/tmp/fixed-${width}.png`, fullPage: true });
await browser.close();
