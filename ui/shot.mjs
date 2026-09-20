import { chromium } from "playwright";

const target = process.argv[2] ?? "http://127.0.0.1:8231/";
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1920, height: 1200 } });

const problems = [];
page.on("console", (message) => {
  if (message.type() === "error") problems.push(message.text());
});
page.on("pageerror", (error) => problems.push(String(error)));

await page.goto(target, { waitUntil: "load" });
await page.waitForTimeout(3500);

const seen = await page.evaluate(() => {
  const text = (selector) =>
    [...document.querySelectorAll(selector)].map((node) => node.textContent?.trim() ?? "");
  return {
    panels: text(".panel h2"),
    pills: text(".pill"),
    stages: [...document.querySelectorAll(".flow g[data-stage]")].map((node) => ({
      id: node.getAttribute("data-stage"),
      status: node.getAttribute("data-status"),
    })),
    notBuilt: document.querySelectorAll(".value.not-built").length,
    waiting: document.querySelectorAll(".value.waiting").length,
    switches: [...document.querySelectorAll(".toggle")].map((node) => ({
      label: node.getAttribute("aria-label"),
      disabled: node.disabled,
    })),
    scrollW: document.documentElement.scrollWidth,
    clientW: document.documentElement.clientWidth,
  };
});

console.log(`panels (${seen.panels.length}): ${seen.panels.join(" | ")}`);
console.log(`pills: ${seen.pills.join(" ")}`);
console.log(`stages: ${seen.stages.map((s) => `${s.id}=${s.status}`).join(" ")}`);
console.log(`not-built cells: ${seen.notBuilt}, waiting cells: ${seen.waiting}`);
console.log("switches:");
for (const s of seen.switches) console.log(`   ${s.label} disabled=${s.disabled}`);
console.log(`overflow: scrollW=${seen.scrollW} clientW=${seen.clientW} ${seen.scrollW > seen.clientW ? "OVERFLOW" : "none"}`);
console.log(`console errors: ${problems.length === 0 ? "none" : problems.join(" | ")}`);

await page.screenshot({ path: "/tmp/console-1920.png", fullPage: true });
await page.setViewportSize({ width: 1280, height: 900 });
await page.waitForTimeout(400);
await page.screenshot({ path: "/tmp/console-1280.png", fullPage: true });
await browser.close();
