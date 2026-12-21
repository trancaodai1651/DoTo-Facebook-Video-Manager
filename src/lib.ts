import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
export const hostedWeb =
  typeof window !== "undefined" &&
  window.location.origin === "https://trancaodai1651.github.io";
export const localWeb =
  typeof window !== "undefined" &&
  (window.location.origin === "http://127.0.0.1:14731" || hostedWeb) &&
  !("__TAURI_INTERNALS__" in window);
const browserSession = localWeb ? crypto.randomUUID() : "";
const endpoint = hostedWeb ? "http://127.0.0.1:14731/ipc" : "/ipc";
const ipcHeaders = {
  "Content-Type": "application/json",
  "X-DoTo-IPC": "1",
  "X-DoTo-Session": browserSession,
};
let pair: (() => Promise<void>) | undefined;
let pairing: Promise<void> | undefined;
let sessionStarted = false;
if (hostedWeb) {
  const ticket = new URLSearchParams(location.hash.slice(1)).get("pair");
  if (location.hash)
    history.replaceState(null, "", location.pathname + location.search);
  if (ticket) {
    // Delay the request until the first dashboard load so permission failures reach the UI.
    pair = () =>
      fetch(endpoint, {
        method: "POST",
        headers: ipcHeaders,
        body: JSON.stringify({ op: "pair", arg: { ticket } }),
      }).then(async (response) => {
        if (!response.ok) throw new Error(String(await response.json()));
      });
  }
}
if (localWeb) {
  window.addEventListener("pageshow", (event) => {
    if (event.persisted) location.reload();
  });
  window.addEventListener("pagehide", () => {
    void fetch(endpoint, {
      method: "POST",
      keepalive: true,
      headers: ipcHeaders,
      body: JSON.stringify({ op: "endSession", arg: {} }),
    }).catch(() => undefined);
  });
}
export function errorText(value: unknown, code = "DOTO-CLIENT") {
  const text = value instanceof Error ? value.message : String(value);
  return /^\[DOTO-[A-Z0-9-]+\]/.test(text) ? text : `[${code}] ${text}`;
}
export async function api<T = unknown>(op: string, arg: unknown = {}): Promise<T> {
  try {
    return await request<T>(op, arg);
  } catch (error) {
    throw errorText(error);
  }
}
async function request<T>(
  op: string,
  arg: unknown = {},
): Promise<T> {
  if (!localWeb) return invoke<T>("command", { op, arg });
  if (pair) {
    pairing ??= pair();
    try {
      await pairing;
      pair = undefined;
    } finally {
      pairing = undefined;
    }
  }
  const response = await fetch(endpoint, {
    method: "POST",
    headers: ipcHeaders,
    body: JSON.stringify({
      op,
      arg: op === "dashboard" ? { start: !sessionStarted } : arg,
    }),
    cache: "no-store",
  });
  const data: unknown = await response.json().catch(() => {
    throw `[DOTO-WEB-HTTP] Máy chủ cục bộ trả về HTTP ${response.status}.`;
  });
  if (!response.ok) throw new Error(String(data));
  if (op === "dashboard") sessionStarted = true;
  if (
    [
      "connect",
      "forget",
      "scan",
      "scanControl",
      "confirm",
      "control",
      "settings",
      "checkPost",
      "retryChangedPost",
      "verify",
      "checkLimit",
      "inspectExpiry",
      "profileImport",
    ].includes(op)
  )
    window.dispatchEvent(new Event("doto-change"));
  return data as T;
}
export type Row = Record<string, number | string | null>;
export interface Scan extends Row {
  id: number;
  status: string;
  page: string;
  name: string;
  page_id: string;
  created: number;
  found: number;
  eligible: number;
  start: string;
  end: string;
}
export interface Page extends Row {
  id: string;
  ref: string;
  name: string;
  account: string;
  available: number;
}
export interface Queue extends Row {
  id: number;
  position: number;
  total: number;
  success: number;
  failed: number;
  review: number;
  pending: number;
  skipped: number;
  due: number;
  status: string;
}
export interface Config {
  theme: string;
  notify: boolean;
  limit: number;
  buffer: number;
  rest: number;
  retries: number;
  delay: number;
  thresholds: number[];
  mode: string;
  resume: number;
  cooldown: number;
  recovery_limit: number;
  auto_recover: boolean;
  retention: number;
  tiers: number[][];
}
export interface Dashboard {
  desktopOpen?: boolean;
  diagnostic?: boolean;
  pages: Page[];
  accounts: Row[];
  scans: Scan[];
  queues: Queue[];
  busy: boolean;
  config: Config;
  usage: Row | null;
  summary: Record<string, number>;
}
export interface Filter {
  outside?: boolean;
  query: string;
  kind: string;
  eligible: boolean;
  only: boolean;
  sort: string;
  asc: boolean;
}
export const blank: Filter = {
  query: "",
  kind: "",
  eligible: false,
  only: false,
  sort: "published",
  asc: false,
};
interface UI {
  tab: number;
  page: string;
  scan: number;
  selected: string[];
  filter: Filter;
  toast: string;
  set: (patch: Partial<UI>) => void;
}
export const useUI = create<UI>((set) => ({
  tab: 0,
  page: "",
  scan: 0,
  selected: [],
  filter: blank,
  toast: "",
  set,
}));
export const set = useUI.getState().set;
let timer: ReturnType<typeof setTimeout>;
export function message(text: unknown) {
  set({ toast: String(text) });
  clearTimeout(timer);
  timer = setTimeout(() => set({ toast: "" }), 6000);
}
export function openScan(scan: Scan, tab = 4) {
  if (scan.id !== useUI.getState().scan) set({ selected: [], filter: blank });
  set({ scan: scan.id, page: scan.page, tab });
}
export const date = (ts: unknown) =>
  ts
    ? new Date(Number(ts) * 1000).toLocaleString("vi-VN", {
        timeZone: "Asia/Ho_Chi_Minh",
      })
    : "—";
export const presets = [
  "Hôm nay",
  "Hôm qua",
  "7 ngày gần nhất",
  "30 ngày gần nhất",
  "90 ngày gần nhất",
  "6 tháng gần nhất",
  "1 năm gần nhất",
  "Tùy chỉnh",
  "Toàn thời gian",
];
export function range(i: number, t = Date.now()) {
  const d = new Date(t + 25200000),
    iso = (a: Date) => a.toISOString().slice(0, 10);
  if (i === 8) return ["", ""];
  if (i === 1) d.setUTCDate(d.getUTCDate() - 1);
  const end = iso(d);
  if (i >= 2 && i <= 4) d.setUTCDate(d.getUTCDate() - [6, 29, 89][i - 2]);
  if (i === 5 || i === 6) {
    const day = d.getUTCDate();
    d.setUTCDate(1);
    d.setUTCMonth(d.getUTCMonth() - (i === 5 ? 6 : 12));
    const last = new Date(
      Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 0),
    ).getUTCDate();
    d.setUTCDate(Math.min(day, last) + 1);
  }
  return [iso(d), end];
}
export function targets(selected: string[], eligible: number) {
  return selected.length || eligible;
}
export function pick(selected: string[], ids: string[], on: boolean) {
  const a = new Set(selected);
  ids.forEach((id) => (on ? a.add(id) : a.delete(id)));
  return [...a];
}
export const vn: Record<string, string> = {
  Running: "Đang chạy",
  Pending: "Đang chờ",
  Draft: "Kế hoạch",
  Paused: "Tạm dừng",
  WaitingToken: "Chờ Token mới",
  WaitingRateLimit: "Chờ hạn mức",
  WaitingNetwork: "Chờ mạng",
  Partial: "Một phần",
  Cancelled: "Đã hủy",
  Completed: "Hoàn tất",
  CompletedWithErrors: "Có lỗi",
  Failed: "Thất bại",
  NeedsReview: "Cần kiểm tra",
  PermissionDenied: "Thiếu quyền",
  Success: "Đã xóa bài",
  Skipped: "Bỏ qua",
  Sending: "Đang gửi",
  Video: "Video",
  Reel: "Reels",
  LiveEnded: "Live đã kết thúc",
  Live: "Live chưa rõ trạng thái",
  Post: "Bài hỗn hợp",
};
export const fmt = (n: unknown) => Number(n || 0).toLocaleString("vi-VN");
export async function exportData(
  report: string,
  format: string,
  options: object = {},
) {
  try {
    const v = await api<Row>("export", { report, format, ...options });
    message("Đã lưu " + v.count + " dòng tại " + v.path);
  } catch (e) {
    message(e);
  }
}
