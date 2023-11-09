#!/usr/bin/env node
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";

const require = createRequire(import.meta.url);
let playwright;
try {
  playwright = await import("playwright");
} catch {
  playwright = require("/Users/aneeshkrishna/.local/share/dev-toolkit/npm/lib/node_modules/playwright/index.js");
}

const { chromium } = playwright;

const BASE_URL = process.env.RW_URL || "http://127.0.0.1:8791/";
const CAPTURES_DIR = process.env.RW_CAPTURES_DIR || path.resolve("docs/captures");
fs.mkdirSync(CAPTURES_DIR, { recursive: true });

async function launchBrowser() {
  const opts = {
    headless: true,
    args: ["--no-sandbox"],
  };
  try {
    return await chromium.launch({
      ...opts,
      executablePath: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    });
  } catch {
    return await chromium.launch(opts);
  }
}

async function waitForStatusDone(page, needle, timeoutMs = 45000) {
  await page.waitForFunction(
    (expected) => {
      const st = document.getElementById("status-text")?.textContent || "";
      const pill = document.getElementById("verifier-pill")?.textContent || "";
      return !pill.includes("RUNNING") && st.includes(expected);
    },
    needle,
    { timeout: timeoutMs },
  );
}

async function canvasHasInk(page, selector) {
  return page.evaluate((sel) => {
    const c = document.querySelector(sel);
    if (!c || c.width === 0 || c.height === 0) return false;
    const ctx = c.getContext("2d");
    if (!ctx) return false;
    const data = ctx.getImageData(0, 0, Math.min(c.width, 320), Math.min(c.height, 180)).data;
    let nonZero = 0;
    for (let i = 3; i < data.length; i += 4) {
      if (data[i] > 0) nonZero++;
    }
    return nonZero > 50;
  }, selector);
}

async function run() {
  const browser = await launchBrowser();
  const context = await browser.newContext({ viewport: { width: 1440, height: 920 } });
  const page = await context.newPage();

  const consoleErrors = [];
  const pageErrors = [];
  const failedUrls = [];

  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });
  page.on("response", (resp) => {
    if (resp.status() >= 400) failedUrls.push(`${resp.status()} ${resp.url()}`);
  });

  await page.goto(BASE_URL, { waitUntil: "networkidle" });
  await waitForStatusDone(page, "Connected to Runway Weave", 30000);

  // Trigger Queue & Respite, Studio Deep Analytics, and Wake Conflicts & CO2
  await page.click("#btn-load-analytics");
  await waitForStatusDone(page, "Analytics loaded:");
  await page.click("#btn-load-studio-deep");
  await waitForStatusDone(page, "Deep Studio Analytics loaded");
  await page.click("#btn-load-conflicts");
  await waitForStatusDone(page, "Conflicts & emissions loaded:");

  const airportInk = await canvasHasInk(page, "#airport-canvas");
  const ganttInk = await canvasHasInk(page, "#gantt-canvas");
  const queueInk = await canvasHasInk(page, "#queue-canvas");
  const respiteInk = await canvasHasInk(page, "#respite-canvas");
  if (!airportInk || !ganttInk || !queueInk || !respiteInk) {
    throw new Error(
      `Expected live canvases to draw pixels (airport=${airportInk}, gantt=${ganttInk}, queue=${queueInk}, respite=${respiteInk})`,
    );
  }
  const browserAuditOk = await page.evaluate(() =>
    (document.body.innerText || "").includes("6/6 CHECKS OK"),
  );
  if (!browserAuditOk) {
    throw new Error("Expected Browser Golden Audit SLA badge to show 6/6 CHECKS OK");
  }

  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForTimeout(150);
  await page.screenshot({ path: path.join(CAPTURES_DIR, "01-operations-studio.png"), fullPage: false });

  // Tab 2: Counterfactual & Portfolio + Compare 6 + Hedging + Diff + Ablation
  await page.click("#btn-portfolio-demo");
  await waitForStatusDone(page, "both_locally_legal=true");
  await page.click("#btn-compare-all");
  await waitForStatusDone(page, "Compared 6 policies");
  await page.click("#btn-run-hedging");
  await waitForStatusDone(page, "Progressive Hedging verified:");
  await page.click("#btn-run-diff");
  await waitForStatusDone(page, "Plan diff audited:");
  await page.click("#btn-run-ablation");
  await waitForStatusDone(page, "Ablation & VSS complete:");
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForTimeout(150);
  await page.screenshot({ path: path.join(CAPTURES_DIR, "02-portfolio-compare.png"), fullPage: false });

  // Tab 3: Passenger Banks & Tails
  await page.click('[data-tab="pax-tails"]');
  await page.waitForTimeout(300);

  // Tab 4: Playbook, Bags & Rules (exercise every deep subsystem audit button)
  await page.click('[data-tab="playbook-ops"]');
  await page.click("#btn-run-playbook");
  await waitForStatusDone(page, "Playbook & Dual Gap loaded:");
  await page.click("#btn-audit-braking-bags");
  await waitForStatusDone(page, "RET & Baggage Audit complete:");
  await page.click("#btn-run-alley-slots");
  await waitForStatusDone(page, "Alley & Slot Pool audit complete:");
  await page.click("#btn-run-diversions");
  await waitForStatusDone(page, "Diversion & Cascade audit complete:");
  await page.click("#btn-run-holdover-lint");
  await waitForStatusDone(page, "Holdover & Lint audit complete:");
  await page.click("#btn-run-ctot-atfm");
  await waitForStatusDone(page, "CTOT & ATFM verified:");
  await page.click("#btn-run-contingency-micro");
  await waitForStatusDone(page, "Wake platoon & 8-axis audit complete:");
  await page.screenshot({ path: path.join(CAPTURES_DIR, "03-playbook-bags-hot.png"), fullPage: false });

  // Tab 5: Independent Verifier & Audit + Client Golden Self-Test + Briefing + G05 Negative Controls
  await page.click('[data-tab="verifier"]');
  await page.click("#btn-run-client-selftest");
  await waitForStatusDone(page, "Browser Golden Self-Test:");
  await page.click("#btn-gen-briefing");
  await waitForStatusDone(page, "Briefing ready &");
  await page.click("#btn-run-neg-controls");
  await waitForStatusDone(page, "Negative Controls:");
  await page.screenshot({ path: path.join(CAPTURES_DIR, "04-verifier-matrix.png"), fullPage: false });

  // Tab 6: Scenario Authoring
  await page.click('[data-tab="authoring"]');
  await page.click("#btn-load-into-editor");
  await page.click("#btn-validate-authored");
  await page.waitForTimeout(250);

  await browser.close();

  if (consoleErrors.length > 0 || pageErrors.length > 0 || failedUrls.length > 0) {
    console.error("E2E FAILURE:", JSON.stringify({ consoleErrors, pageErrors, failedUrls }, null, 2));
    process.exit(1);
  }

  console.log(
    JSON.stringify(
      {
        status: "PASS",
        airportInk,
        ganttInk,
        queueInk,
        respiteInk,
        consoleErrors: 0,
        pageErrors: 0,
        httpFailures: 0,
        screenshots: [
          "docs/captures/01-operations-studio.png",
          "docs/captures/02-portfolio-compare.png",
          "docs/captures/03-playbook-bags-hot.png",
          "docs/captures/04-verifier-matrix.png",
        ],
      },
      null,
      2,
    ),
  );
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
