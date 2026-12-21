import { chromium } from "playwright";

const endpoint = "http://127.0.0.1:9366";
const until = Date.now() + 30_000;
while (Date.now() < until) {
  try {
    const response = await fetch(`${endpoint}/json/version`, { signal: AbortSignal.timeout(1000) });
    if (response.ok) break;
  } catch {
    // Wait for this runner's WebView2 instance to finish starting.
  }
  await new Promise((resolve) => setTimeout(resolve, 350));
}
const browser = await chromium.connectOverCDP(endpoint, { timeout: 6000 });
const context = browser.contexts()[0];
const page = context.pages()[0] ?? (await context.waitForEvent("page", { timeout: 10_000 }));
const update = page.locator(".access-release");
await update.getByText("DoTo 1.1.6", { exact: true }).waitFor({ timeout: 60_000 });
const button = update.getByRole("button", { name: "Cập nhật", exact: true });
await button.click().catch((error) => {
  if (browser.isConnected() && !page.isClosed()) throw error;
});
console.log("Clicked Cập nhật for public release 1.1.6");
if (!page.isClosed() && browser.isConnected()) {
  await page.waitForEvent("close", { timeout: 100_000 }).catch(async (error) => {
    if (browser.isConnected() && !page.isClosed()) {
      console.error("Updater status:", await update.innerText().catch(() => "unavailable"));
      throw error;
    }
  });
}
process.exit(0);
