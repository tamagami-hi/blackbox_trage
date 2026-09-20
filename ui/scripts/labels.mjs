import { chromium } from "playwright";

const url = process.argv[2] ?? "http://127.0.0.1:8231/";
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1920, height: 1200 } });
await page.goto(url, { waitUntil: "load" });
await page.waitForTimeout(3000);

const out = await page.evaluate(() => {
  const dts = [...document.querySelectorAll(".facts dt")];
  const measured = dts.map((dt) => {
    const probe = document.createElement("span");
    probe.style.cssText =
      "position:absolute;visibility:hidden;white-space:nowrap;font:" +
      getComputedStyle(dt).font;
    probe.textContent = dt.textContent ?? "";
    document.body.appendChild(probe);
    const w = probe.getBoundingClientRect().width;
    probe.remove();
    return { text: dt.textContent, natural: Math.ceil(w), box: Math.round(dt.getBoundingClientRect().width), clipped: w > dt.getBoundingClientRect().width + 0.5 };
  });
  measured.sort((a, b) => b.natural - a.natural);
  return {
    top: measured.slice(0, 8),
    clipped: measured.filter((m) => m.clipped).map((m) => m.text),
    rootFont: getComputedStyle(document.documentElement).fontSize,
  };
});

console.log(`root font-size: ${out.rootFont}`);
console.log("widest labels (natural px vs box px):");
for (const m of out.top) console.log(`   ${String(m.natural).padStart(4)}  box=${String(m.box).padStart(4)}  ${m.clipped ? "CLIPPED" : "ok     "}  ${m.text}`);
console.log(`\nclipped labels: ${out.clipped.length === 0 ? "NONE" : out.clipped.join(" | ")}`);
await browser.close();
