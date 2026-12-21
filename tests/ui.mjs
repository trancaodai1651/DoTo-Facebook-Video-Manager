import { chromium } from "playwright";
import { preview } from "vite";
import assert from "node:assert/strict";
const server = await preview({
  preview: { host: "127.0.0.1", port: 4192, strictPort: true },
});
let browser;
try {
  browser = await chromium.launch({ headless: true, args: ["--disable-gpu"] });
  const p = await browser.newPage({ viewport: { width: 1330, height: 850 } });
  p.setDefaultTimeout(5000);
  const errors = [];
  p.on("pageerror", (e) => {
    errors.push(String(e));
    console.log(String(e));
  });
  await p.addInitScript(() => {
    const page = {
      id: "42",
      ref: "user:1:42",
      name: "DoTo Studio",
      available: 1,
      account: "user:1",
      owner: "QA",
    };
    const scan = {
      id: 3,
      page: page.ref,
      name: page.name,
      page_id: "42",
      created: 1787777000,
      status: "Completed",
      found: 200,
      eligible: 200,
      pages_read: 4,
      calls: 4,
      start: "2022-01-01",
      end: "2024-01-01",
      outside: 2,
      outside_saved: 2,
      before_start: 1,
      duplicates: 0,
    };
    const items = Array.from({ length: 200 }, (_, i) => ({
      post: "42_" + i,
      kind: "Video",
      title: "Video " + i,
      description: "Mô tả " + i,
      ok: 1,
      video: String(900 + i),
      published: 1787777000,
      thumb: "",
    }));
    window.calls = [];
    const callbacks = [];
    let dashboardChanged;
    let connectedPage;
    let skippedUpdate = false;
    let access = { status: "signed_out", username: null };
    window.__TAURI_INTERNALS__ = {
      transformCallback: (callback) => callbacks.push(callback) - 1,
      invoke: async (cmd, { op, arg, handler }) => {
        if (cmd === "plugin:event|listen")
          dashboardChanged = callbacks[handler];
        if (cmd.startsWith("plugin:")) return 1;
        window.calls.push(op);
        if (op === "accessStatus") return access;
        if (op === "accessLogin") {
          if (arg.username !== "fixture" || arg.password !== "test-only-password")
            throw new Error("Sai fixture đăng nhập");
          access = { status: "active", username: "fixture" };
          return access;
        }
        if (op === "checkUpdate")
          return skippedUpdate ? null : { tag: "v9.0.0", version: "9.0.0", automatic: true };
        if (op === "installUpdate" || op === "skipUpdate") {
          if (arg.tag !== "v9.0.0") throw new Error("Sai tag cập nhật");
          if (op === "skipUpdate") skippedUpdate = true;
          return null;
        }
        if (op === "connect") {
          if (
            arg.kind !== "page" ||
            arg.page !== "88" ||
            arg.token !== "fixture-token" ||
            arg.save
          ) {
            throw new Error("Thông tin kết nối fixture không hợp lệ");
          }
          connectedPage = {
            ...page,
            id: "88",
            ref: "page:88:88",
            name: "Page mới",
          };
          dashboardChanged({});
          return { pages: 1, page: connectedPage.ref };
        }
        if (op === "scan") {
          if (arg.page !== connectedPage?.ref)
            throw new Error("Sai Fanpage khi quét");
          if (arg.scope !== "range" || arg.start !== "2022-01-01" || arg.end !== "2024-01-01" || arg.includeOutside !== false)
            throw new Error("Sai khoảng quét");
          return 4;
        }
        if (op === "dashboard")
          return {
            pages: connectedPage ? [page, connectedPage] : [page],
            scans: [scan],
            queues: [],
            accounts: [],
            summary: {
              pages: 1,
              found: 200,
              pending: 0,
              active: 0,
              success: 0,
              review: 0,
              failed: 0,
            },
            config: {
              theme: "light",
              limit: 50,
              buffer: 1,
              rest: 60,
              retries: 5,
              delay: 3,
              thresholds: [50, 70, 80, 85],
              mode: "automatic",
              resume: 75,
              auto_recover: true,
              recovery_limit: 5,
              cooldown: 300,
              retention: 90,
              tiers: [
                [5, 30, 120],
                [10, 15, 300],
                [20, 5, 600],
                [10, 10, 180],
              ],
              notify: true,
            },
            busy: false,
          };
        if (op === "quota") {
          const now = Math.floor(Date.now() / 1000),
            mode =
              arg.window === 300
                ? "UNKNOWN"
                : arg.window === 900
                  ? "COOLDOWN"
                  : "FRESH";
          const peak =
            mode === "UNKNOWN" ? null : mode === "COOLDOWN" ? 87 : 72;
          return {
            status: {
              state: mode,
              token: "VALID",
              connection: "ONLINE",
              peak,
              policy: {
                level: peak === null ? -1 : peak === 87 ? 4 : 2,
                delay: 10,
                cap: peak === 87 ? 0 : 15,
                rest: 300,
                label: "Cảnh báo",
              },
              last: peak ? now - 12 : null,
              age: peak ? 12 : null,
              missing: !peak,
              block: {
                scopes: peak === 87 ? ["app:*"] : [],
                until: peak === 87 ? now + 360 : 0,
                review: false,
                throttled: false,
              },
              samples: peak
                ? [
                    {
                      source: "x-app-usage",
                      scope: "app:*",
                      calls: 45,
                      cpu: peak,
                      wall: 33,
                      peak,
                      created: now - 12,
                    },
                  ]
                : [],
            },
            window: arg.window,
            now,
            ttl: 120,
            threshold: 85,
            observed: 4,
            retention: 90,
            events: [],
            eta: 620,
            stats: {
              http: 218,
              session: 43,
              d7: 218,
              h24: 134,
              h1: 86,
              m5: 11,
              reads: 121,
              writes: 97,
              retries: 4,
              success: 210,
              failed: 8,
              limits: 2,
              pauses: 2,
              subrequests: 218,
            },
            recent: { created: now - 12, token_kind: "Page" },
            series: peak
              ? Array.from({ length: 46 }, (_, i) => ({
                  bucket: now - ((45 - i) * arg.window) / 60,
                  requests: 5 + (i % 4),
                  calls: Math.round(22 + i / 2),
                  cpu: Math.round(47 + Math.sin(i / 4) * 8 + i / 2),
                  wall: 15 + (i % 5),
                  peak: Math.round(47 + Math.sin(i / 4) * 8 + i / 2),
                  limits: 0,
                  deleted: i % 3,
                }))
              : [],
          };
        }
        if (op === "checkLimit") return { cached: true, status: { peak: 72 } };
        if (op === "list") {
          const source = arg.outside ? items.slice(0, 2) : items;
          const v = source.filter(
            (x) =>
              x.title.includes(arg.query) &&
              (!arg.only || arg.selected.includes(x.post)),
          );
          return {
            items: v,
            summary: {
              total: v.length,
              eligible: v.length,
              visible: v.filter((x) => arg.selected.includes(x.post)).length,
            },
          };
        }
        if (op === "ids") return (arg.outside ? items.slice(0, 2) : items).map((x) => x.post);
        if (op === "prepare")
          return {
            job: 1,
            name: page.name,
            page: "42",
            scan: 3,
            created: scan.created,
            filters: arg,
            selected: !!arg.selected.length,
            total: arg.selected.length || (arg.outside ? 2 : 200),
            sizes: arg.selected.length ? [arg.selected.length] : arg.outside ? [2] : [49, 49, 49, 49, 4],
          };
        if (op === "confirm") {
          if (arg.post !== true || arg.acceptChanged !== true || "phrase" in arg) {
            throw new Error("Thiếu xác nhận xóa theo Post ID");
          }
          return null;
        }
        if (op === "queues") return [{ id: 8, job: 7, name: page.name, position: 1,
          total: 1, skipped: 1, failed: 0, review: 0, pending: 0, success: 0, status: "CompletedWithErrors" }];
        if (op === "retryChangedPost") {
          if (arg.queue !== 8 || arg.post !== "42_0" || arg.postConsent !== true) {
            throw new Error("Xác nhận lại sai bài hoặc sai hàng");
          }
          return null;
        }
        if (op === "detail" && arg.queue === 8) return [{ ...items[0], position: 1,
          status: "Skipped", error: "[DOTO-POST-CHANGED] Đã thay đổi ngày đăng.", can_retry_changed: 1 }];
        if (op === "detail")
          return items
            .slice(0, 5)
            .map((x) => ({ ...x, position: 1, status: "Draft" }));
        return [];
      },
    };
  });
  await p.goto(server.resolvedUrls.local[0]);
  await p.getByRole("heading", { name: "Đăng nhập DoTo" }).waitFor();
  await p.getByLabel("Tên đăng nhập").fill("fixture");
  await p.getByLabel("Mật khẩu", { exact: true }).fill("test-only-password");
  await p.getByRole("button", { name: "Hiện mật khẩu" }).click();
  assert.equal(await p.getByLabel("Mật khẩu", { exact: true }).getAttribute("type"), "text");
  await p.getByRole("button", { name: "Ẩn mật khẩu" }).click();
  assert.equal(await p.getByLabel("Mật khẩu", { exact: true }).getAttribute("type"), "password");
  await p.screenshot({ path: ".work/login.png", animations: "disabled" });
  await p.getByRole("button", { name: "Đăng nhập", exact: true }).click();
  const update = p.getByRole("region", { name: "Cập nhật DoTo" });
  await update.getByText("Đã có DoTo 9.0.0").waitFor();
  await update.getByRole("button", { name: "Cập nhật", exact: true }).click();
  await p.waitForFunction(() => window.calls.includes("installUpdate"));
  await update.getByRole("button", { name: "Bỏ qua phiên bản này" }).click();
  await update.waitFor({ state: "hidden" });
  assert((await p.evaluate(() => window.calls)).includes("skipUpdate"));
  const click = (name) =>
    p.getByRole("button", { name, exact: true }).first().click();
  await p.locator(".hero").waitFor();
  await p.screenshot({ path: ".work/home.png" });
  for (let i = 1; i <= 9; i++) {
    await p.locator(".nav").nth(i).click();
    await p.locator("article section,article .skeleton").first().waitFor();
  }
  await p.locator(".nav").nth(10).click();
  await p.locator(".chart").waitFor();
  await p.screenshot({ path: ".work/quota.png" });
  assert.equal(await p.locator(".qpeak strong").innerText(), "72%");
  await click("Kiểm tra hạn mức API");
  assert.equal(
    (await p.evaluate(() => window.calls)).filter((x) => x === "checkLimit")
      .length,
    1,
  );
  await click("5 phút");
  await p
    .getByText("Meta chưa cung cấp dữ liệu hạn mức cho yêu cầu này.", {
      exact: false,
    })
    .waitFor();
  assert.equal(await p.locator(".qpeak strong").innerText(), "—");
  await click("15 phút");
  await p.getByText("Đã dừng gửi lệnh xóa.", { exact: false }).waitFor();
  assert(await p.getByRole("button", { name: "Làm mới hạn mức" }).isDisabled());
  await p.locator(".nav").nth(9).click();
  await p.locator("select").first().selectOption("custom");
  await p.getByText("Giây/bài").waitFor();
  await p.locator(".nav").nth(4).click();
  await p.locator(".videorow").first().waitFor();
  await click("Ngoài kỳ · 2");
  await p.getByText("2 kết quả · 2 hợp lệ").waitFor();
  await click("Xóa toàn bộ 2 bài ngoài kỳ theo bộ lọc");
  assert(await p.getByRole("heading", { name: "Xóa 2 bài chứa video?" }).isVisible());
  await click("Hủy");
  await p.getByLabel("Chọn 42_0", { exact: true }).check();
  await click("Xóa 1 bài đã chọn");
  assert(await p.getByRole("heading", { name: "Xóa 1 bài chứa video?" }).isVisible());
  await click("Hủy");
  await click("Trong kỳ · 200");
  await p.locator(".videorow").first().waitFor();
  assert((await p.locator(".videorow").count()) < 50);
  await p.screenshot({ path: ".work/videos.png" });
  await click("Xóa toàn bộ 200 bài trong phạm vi hiện tại");
  assert(
    await p.getByText("49 + 49 + 49 + 49 + 4", { exact: false }).isVisible(),
  );
  await click("Hủy");
  assert(!(await p.evaluate(() => window.calls)).includes("confirm"));
  await p.getByLabel("Chọn 42_0", { exact: true }).click();
  await p
    .getByLabel("Chọn 42_2", { exact: true })
    .click({ modifiers: ["Shift"] });
  await p.getByText("Xóa 3 bài đã chọn").waitFor();
  await p.locator(".search").fill("Video 5");
  await p.getByText("Xem toàn bộ lựa chọn").waitFor();
  assert(await p.getByText("Xóa 3 bài đã chọn").isDisabled());
  await click("Xem toàn bộ lựa chọn");
  await click("Xóa 3 bài đã chọn");
  assert.equal(await p.locator("dialog input:not([type=checkbox])").count(), 0);
  assert(await p.getByText("Xóa 3 bài viết", { exact: true }).isDisabled());
  await p.locator("dialog input[type=checkbox]").check();
  await click("Xóa 3 bài viết");
  await p.getByText("Tiến độ xử lý bài viết").waitFor();
  assert.equal(
    (await p.evaluate(() => window.calls)).filter((x) => x === "confirm")
      .length,
    1,
  );
  await click("Chi tiết");
  await click("Xóa dù bài đã thay đổi");
  await click("Xác nhận xóa bài này");
  await p.getByText("Đã đưa bài vào hàng đợi.").waitFor();
  await p.getByTitle("Đóng", { exact: true }).click();
  await p.locator(".nav").nth(1).click();
  await p.getByLabel("Page ID").fill(" 88 ");
  const pageToken = p.getByLabel("Page Access Token");
  assert.equal(await pageToken.getAttribute("type"), "password");
  await pageToken.fill("fixture-token");
  await pageToken.press("Enter");
  await p.getByRole("heading", { name: "Phạm vi quét" }).waitFor();
  await p
    .getByRole("option", { name: "Page mới · 88 · QA" })
    .waitFor({ state: "attached" });
  assert.equal(await p.getByLabel("Fanpage").inputValue(), "page:88:88");
  assert(!(await p.evaluate(() => window.calls)).includes("scan"));
  await p.getByLabel("Khoảng thời gian").selectOption("7");
  await p.getByLabel("Từ ngày").fill("2022-01-01");
  await p.getByLabel("Đến hết ngày").fill("2024-01-01");
  assert(!(await p.getByLabel("Lưu thêm video ngoài kỳ trong một tab riêng").isChecked()));
  await click("Quét khoảng đã chọn");
  await p.waitForFunction(() => window.calls.includes("scan"));
  assert.equal(
    await p.getByRole("status").innerText(),
    "Kết nối thành công · 1 Fanpage",
  );
  assert.deepEqual(errors, []);
  console.log(
    "UI PASS · 11 routes, quota, virtual list, post confirmation, direct Page Token connection and scan",
  );
} finally {
  await browser?.close();
  await server.close();
}
