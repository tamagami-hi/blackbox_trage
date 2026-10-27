import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const UI = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO = resolve(UI, "..");
const BINARY = join(REPO, "target", "debug", "blackbox_trage");
const PORT = 18_000 + Math.floor(Math.random() * 1_000);
const ORIGIN = `http://127.0.0.1:${PORT}`;
const SHOTS = process.argv[2] ?? null;
const NAME = "e2e";

const PROFILE = {
  selector: { band: "two", refresh_ms: 50, min_days_to_expiry: 1 },
  margin: {
    entered_budget_paise: 50_000_000,
    authoritative_source: "entered_budget",
    increase_with_realised_profit: false,
    decrease_with_realised_loss: false,
    refresh_seconds: 0,
    pad_percent: 120,
  },
  watcher: {
    heartbeat_ms: 50,
    entry_gate_paise: 120_000,
    safety_buffer_paise: 15_000,
    entry_slippage_paise: 25_000,
    exit_slippage_paise: 25_000,
    entry_gate_per_unit_paise: 0,
    safety_buffer_per_unit_paise: 0,
    entry_slippage_per_unit_paise: 0,
    exit_slippage_per_unit_paise: 0,
    long_boxes: true,
    short_boxes: true,
    duplication: "highest_expected_net",
    quantity_aware: true,
    depth_pad_percent: 10,
  },
  execution: {
    lot_multiplier: 1,
    carry_overnight: false,
    close_by_ist_minute: 915,
    confirmation_poll_percent: 80,
    rewind_percent: 10,
    order_stream_tail_ms: 30000,
    retry_percent: 90,
    retry_attempts: 1,
    buy_first_dispatch: true,
    leg_gap_ms: 0,
    order_type: "limit",
    aggressive_limit_ticks: 0,
    validity: "day",
    product: "margin",
  },
  exits: {
    convergence_floor_paise: 20_000,
    convergence_percent: 20,
    profit_capture_percent: 75,
    minimum_capture_percent: 75,
    minimum_exit_net_paise: 60_000,
    minimum_exit_net_per_unit_paise: 0,
    floor: "realisable_net",
    expiry_safety_minutes: 45,
    minimum_hold_ms: 2000,
  },
};

const results = [];
const check = (name, passed, detail = "") => {
  results.push({ name, passed });
  console.log(`${passed ? "PASS" : "FAIL"}  ${name}${detail === "" ? "" : `  (${detail})`}`);
};

const engines = [];

function boot(home) {
  const log = openSync(join(home, "engine.log"), "a");
  const env = {
    PATH: process.env.PATH ?? "",
    HOME: process.env.HOME ?? "",
    BLACKBOX_HOME: home,
    BLACKBOX_HTTP_ADDR: `127.0.0.1:${PORT}`,
  };
  const engine = spawn(BINARY, [], { env, stdio: ["ignore", log, log] });
  engine.on("error", (error) => check(`the engine could not run: ${error.message}`, false));
  engines.push(engine);
  return engine;
}

async function until(probe, what, limitMs = 20_000) {
  const started = Date.now();
  while (Date.now() - started < limitMs) {
    try {
      if (await probe()) return;
    } catch {
      await new Promise((settle) => setTimeout(settle, 200));
      continue;
    }
    await new Promise((settle) => setTimeout(settle, 200));
  }
  throw new Error(`timed out waiting for ${what}`);
}

const healthy = () => until(async () => (await fetch(`${ORIGIN}/health`)).ok, "/health");
const json = async (path, init) => (await fetch(`${ORIGIN}${path}`, init)).json();
const post = (path, body) =>
  fetch(`${ORIGIN}${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

async function stop(engine) {
  if (engine.pid === undefined || engine.exitCode !== null || engine.signalCode !== null) return;
  const exited = new Promise((settle) => engine.once("exit", settle));
  engine.kill("SIGTERM");
  await exited;
}

async function go(page, name) {
  if (name !== "Engine master control" && (await page.getByRole("button", { name }).count()) === 0) {
    await page.locator(".nav").getByRole("button", { name: "box arbitrage", exact: true }).click();
  }
  await page.getByRole("button", { name }).click();
}

async function shot(page, name) {
  if (SHOTS !== null) {
    mkdirSync(SHOTS, { recursive: true });
    await page.screenshot({ path: join(SHOTS, `${name}.png`), fullPage: true });
  }
}

async function saveAndApply(page) {
  await go(page, "Trade controls");
  await page.locator("#profile-name").selectOption(NAME);
  const gate = page.getByRole("textbox", { name: "entry gate", exact: true });
  await gate.waitFor();
  check("controls are locked until edits are enabled", await gate.isDisabled());
  await page.getByRole("button", { name: "enable edits off" }).click();
  await gate.fill("1300");
  await page.waitForTimeout(1_500);
  check("a half-typed draft survives the stream", (await gate.inputValue()) === "1300");
  await page.getByRole("button", { name: "save and apply" }).click();
  await page.getByText("active r2").waitFor({ timeout: 5_000 });
  check("one save puts the revision in force, read back from the engine's stream", true);
  await page.getByRole("button", { name: "enable edits off" }).waitFor({ timeout: 5_000 });
  check("saving locks the controls again", await gate.isDisabled());
  const active = await json(`/api/profiles/${NAME}`);
  check(
    "the applied revision carries the edit",
    active.profile.watcher.entry_gate_paise === 130_000,
    `entry_gate_paise=${active.profile.watcher.entry_gate_paise}`,
  );
  await shot(page, "trade-applied");
}

async function reconnect(page, engine, home) {
  await stop(engine);
  await page.getByText(/reconnecting|engine unavailable/).first().waitFor({ timeout: 10_000 });
  check("a dead engine reads as disconnected, not live", true);
  boot(home);
  await healthy();
  const state = await json("/api/state");
  check(
    "the applied revision survives a restart",
    state.profiles_view.active_revision === 2,
    `active r${state.profiles_view.active_revision}`,
  );
  const next = { ...PROFILE, watcher: { ...PROFILE.watcher, heartbeat_ms: 60 } };
  const third = await (await post(`/api/profiles/${NAME}`, next)).json();
  await post(`/api/profiles/${NAME}/apply`, {
    revision: third.revision,
    expected_active_revision: 2,
  });
  await page.getByText(`active r${third.revision}`).waitFor({ timeout: 15_000 });
  check("the console reconnects by itself and follows the new stream", true);
  const gate = page.getByRole("textbox", { name: "entry gate", exact: true });
  check("the stream never writes the draft", (await gate.inputValue()) === "1300");
  const conflict = await post(`/api/profiles/${NAME}/apply`, {
    revision: 1,
    expected_active_revision: 2,
  });
  check("a stale expected revision is a conflict, not last-writer-wins", conflict.status === 409);
}

const measure = (page) =>
  page.evaluate(() => {
    const box = (title) =>
      [...document.querySelectorAll(".panel h2")]
        .find((node) => node.textContent === title)
        ?.getBoundingClientRect() ?? null;
    return {
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      entry: box("Universe and selector"),
      flow: box("Engine flow"),
      profile: box("Profile"),
      run: box("Run"),
    };
  });

async function wide(page) {
  const layout = await measure(page);
  check(
    "controls on the left, the engine flow on the right",
    layout.entry !== null && layout.flow !== null && layout.flow.left > layout.entry.right,
  );
  check(
    "the profile and the run switches share a row",
    layout.profile !== null && layout.run !== null && layout.run.left > layout.profile.right &&
      Math.abs(layout.run.top - layout.profile.top) < 2,
  );
  check("no horizontal scroll at 1600px", layout.overflow <= 0, `overflow ${layout.overflow}px`);
  const nodes = await page.locator(".runtime-node").evaluateAll((all) =>
    all.map((node) => node.getAttribute("data-state")),
  );
  check(
    "the engine flow draws all twelve nodes with a state from the engine",
    nodes.length === 12 && nodes.every((state) => state !== null && state !== ""),
    nodes.join(" "),
  );
}

async function algorithmsPanel(page, home) {
  await page.getByRole("button", { name: "Engine master control" }).click();
  await page.waitForTimeout(300);
  const placed = await page.evaluate(() => {
    const box = (title) => {
      const heading = [...document.querySelectorAll(".panel h2")].find((node) => node.textContent === title);
      return heading?.closest(".panel")?.getBoundingClientRect() ?? null;
    };
    return { latency: box("Latency"), algorithms: box("Algorithms") };
  });
  check(
    "the algorithms panel fills the space beside Latency",
    placed.latency !== null && placed.algorithms !== null &&
      placed.algorithms.left >= placed.latency.right && Math.abs(placed.algorithms.top - placed.latency.top) < 2,
  );
  await shot(page, "master-1600");
  const card = page.getByRole("article", { name: "box arbitrage" });
  const settings = () => JSON.parse(readFileSync(join(home, "data", "settings.json"), "utf8"));
  await card.getByRole("radio", { name: "live" }).click();
  await until(async () => (await card.getAttribute("data-effective")) === "armed", "box arbitrage armed");
  check(
    "live with Live Trading off is armed and still paper, and the choice is written",
    settings().algorithms.box_arbitrage.mode === "live" && settings().live_trading === false,
  );
  await card.getByRole("radio", { name: "paper" }).click();
  await until(async () => (await card.getAttribute("data-effective")) === "paper", "box arbitrage paper");
  check("paper again is written back", settings().algorithms.box_arbitrage.mode === "paper");
}

async function tablesWithin(page, where) {
  const found = await page.locator(".scroll-table").evaluateAll((all) => {
    const width = document.documentElement.clientWidth;
    return {
      count: all.length,
      outside: all.filter((node) => {
        const box = node.getBoundingClientRect();
        return box.left < -0.5 || box.right > width + 0.5;
      }).length,
    };
  });
  check(
    `every table on ${where} stays within the screen at 375px`,
    found.count > 0 && found.outside === 0,
    `${found.outside} of ${found.count} outside`,
  );
}

async function labelsClear(page, where) {
  const overlapping = await page.locator(".facts dt").evaluateAll((all) =>
    all
      .filter((label) => {
        const value = label.nextElementSibling;
        if (value === null || value.tagName !== "DD") return false;
        const text = (node) => {
          const range = document.createRange();
          range.selectNodeContents(node);
          return range.getBoundingClientRect();
        };
        const a = text(label);
        const b = text(value);
        if (a.width === 0 || b.width === 0) return false;
        const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        return across > 1 && down > 1;
      })
      .map((label) => label.textContent),
  );
  check(
    `no label runs under its value on ${where}`,
    overlapping.length === 0,
    overlapping.slice(0, 3).join(", ") || "none",
  );
}

async function everyPageClear(page, width) {
  for (const name of ["Engine master control", "Trade controls", "Trade telemetry"]) {
    await go(page, name);
    await page.waitForTimeout(300);
    await labelsClear(page, `${name.toLowerCase()} at ${width}px`);
  }
  await go(page, "Trade controls");
  await page.waitForTimeout(300);
}

async function narrow(page) {
  await page.setViewportSize({ width: 375, height: 812 });
  await page.waitForTimeout(300);
  const found = await measure(page);
  const layout = { overflow: found.overflow, controls: found.entry?.top ?? null, live: found.flow?.top ?? null };
  check("no horizontal scroll at 375px", layout.overflow <= 0, `overflow ${layout.overflow}px`);
  check(
    "controls stack above the engine flow",
    layout.controls !== null && layout.live !== null && layout.controls < layout.live,
  );
  await tablesWithin(page, "trade controls");
  await shot(page, "trade-375");
  await page.getByRole("button", { name: "Engine master control" }).click();
  await page.waitForTimeout(300);
  const master = await measure(page);
  check("no horizontal scroll on the master page at 375px", master.overflow <= 0, `overflow ${master.overflow}px`);
  const flows = await page.locator(".runtime-flow").count();
  check("the engine flow lives on Trade Controls only, never on the master page", flows === 0, `${flows} drawn`);
  await tablesWithin(page, "the master page");
  await shot(page, "master-375");
}

async function reducedMotion(browser) {
  const durations = async (reduce) => {
    const page = await browser.newPage({ reducedMotion: reduce ? "reduce" : "no-preference" });
    await page.goto(ORIGIN);
    await go(page, "Trade controls");
    await page.getByRole("button", { name: "explain engine run" }).first().click();
    const seen = await page.evaluate(() =>
      [...document.querySelectorAll("*")]
        .map((node) => getComputedStyle(node))
        .filter((style) => style.animationName !== "none")
        .map((style) => parseFloat(style.animationDuration)),
    );
    await page.close();
    return seen;
  };
  const moving = await durations(false);
  const still = await durations(true);
  check("something animates when motion is allowed", moving.some((seconds) => seconds > 0.01));
  check(
    "nothing animates under prefers-reduced-motion",
    still.every((seconds) => seconds <= 0.001),
    `${still.length} animated element(s)`,
  );
}

async function main() {
  if (!existsSync(BINARY) || !existsSync(join(UI, "dist", "index.html"))) {
    throw new Error("build first: cargo build, then npm run build in ui/");
  }
  const home = mkdtempSync(join(tmpdir(), "blackbox-e2e-"));
  let browser = null;
  try {
    mkdirSync(join(home, "ui"));
    symlinkSync(join(UI, "dist"), join(home, "ui", "dist"));
    const engine = boot(home);
    browser = await chromium.launch();
    await healthy();
    const saved = await (await post(`/api/profiles/${NAME}`, PROFILE)).json();
    check("a first revision saves without activating", saved.revision === 1 && saved.activated === false);
    const applied = await post(`/api/profiles/${NAME}/apply`, {
      revision: 1,
      expected_active_revision: null,
    });
    check("revision 1 applies", applied.ok);
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    await page.goto(ORIGIN);
    await saveAndApply(page);
    await reconnect(page, engine, home);
    await wide(page);
    await everyPageClear(page, 1600);
    await algorithmsPanel(page, home);
    await page.setViewportSize({ width: 1024, height: 900 });
    await everyPageClear(page, 1024);
    await page.setViewportSize({ width: 1600, height: 1000 });
    await narrow(page);
    await everyPageClear(page, 375);
    await reducedMotion(browser);
  } catch (error) {
    check(String(error), false);
    const log = join(home, "engine.log");
    if (existsSync(log)) {
      console.log(readFileSync(log, "utf8").split("\n").slice(-20).join("\n"));
    }
  } finally {
    try {
      if (browser !== null) await browser.close();
    } finally {
      for (const engine of engines) await stop(engine);
      rmSync(home, { recursive: true, force: true });
    }
  }
  const failed = results.filter((entry) => !entry.passed).length;
  console.log(`\n${results.length - failed} passed, ${failed} failed`);
  process.exit(failed === 0 ? 0 : 1);
}

await main();
