import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  Download,
  RefreshCw,
  ShieldCheck,
  Timer,
  SlidersHorizontal,
  ChevronRight,
} from "lucide-react";
import {
  api,
  blank,
  date,
  exportData,
  fmt,
  message,
  set,
  useUI,
  type Config,
  type Dashboard,
  type Row,
} from "../lib";
import { Button } from "../components/ui/button";
import { Empty } from "../components/common";
import "./quota.css";

type Sample = {
  scope: string;
  source: string;
  object_id: string;
  buc: string;
  calls: number | null;
  cpu: number | null;
  wall: number | null;
  peak: number | null;
  minutes: number | null;
  created: number;
};
type Point = {
  bucket: number;
  requests: number;
  calls: number | null;
  cpu: number | null;
  wall: number | null;
  peak: number | null;
  limits: number;
  deleted: number;
};
interface Report {
  status: {
    state: string;
    age: number | null;
    last: number | null;
    missing: boolean;
    token: string;
    connection: string;
    peak: number | null;
    policy: {
      level: number;
      cap: number;
      delay: number;
      rest: number;
      label: string;
    };
    ramp: number;
    block: {
      scopes: string[];
      until: number;
      review: boolean;
      throttled: boolean;
    };
    samples: Sample[];
  };
  stats: Record<string, number>;
  series: Point[];
  recent: Row | null;
  events: Row[];
  eta: number | null;
  observed: number;
  now: number;
  ttl: number;
  threshold: number;
  window: number;
  retention: number;
  active: Row | null;
  estimate: {
    range: null | { low: number; high: number; confidence: string };
    trends: {
      method: string;
      endpoint: string;
      scope: string;
      delta: number;
      samples: number;
    }[];
  } | null;
}
const windows = [
  [300, "5 phút"],
  [900, "15 phút"],
  [3600, "1 giờ"],
  [21600, "6 giờ"],
  [86400, "24 giờ"],
  [604800, "7 ngày"],
  [2592000, "30 ngày"],
] as const;
const pct = (v: number | null | undefined) => (v == null ? "—" : v + "%");
const duration = (v: number | null) =>
  v === null
    ? "—"
    : [Math.floor(v / 3600), Math.floor(v / 60) % 60, Math.floor(v) % 60]
        .map((x) => String(x).padStart(2, "0"))
        .join(":");
const noData = "Meta chưa cung cấp dữ liệu hạn mức cho yêu cầu này.";
const states: Record<string, string> = {
  FRESH: "Còn mới",
  STALE: "Đã cũ",
  UNKNOWN: "Chưa xác định",
  THROTTLED: "Đang bị giới hạn",
  COOLDOWN: "Tạm dừng tự động",
  RECOVERING: "Đang phục hồi",
  TOKEN_EXPIRED: "Token hết hạn",
  PERMISSION_DENIED: "Thiếu quyền",
  NeedsReview: "Cần kiểm tra",
  VALID: "Hợp lệ",
  ONLINE: "Đã kết nối",
  OFFLINE: "Mất kết nối",
  Recovered: "Đã phục hồi",
  Paused: "Tự động tạm dừng",
  Slow: "Giảm tốc",
};
function useReport(
  page: string,
  window = 3600,
  total?: number,
  endpoint = "post",
) {
  const q = useQuery({
    queryKey: ["quota", page, window, total, endpoint],
    queryFn: () => api<Report>("quota", { page, window, total, endpoint }),
  });
  const { data: r, refetch } = q;
  useEffect(() => {
    if (!r?.status) return;
    const dates = [
      (r.status.last || 0) + r.ttl + 1,
      r.status.block.until,
    ].filter((t) => t > r.now);
    if (!dates.length) return;
    const timer = setTimeout(
      () => void refetch(),
      Math.min(2147483000, (Math.min(...dates) - r.now) * 1000 + 300),
    );
    return () => clearTimeout(timer);
  }, [r, refetch]);
  return q;
}
function countdownValue(until: number) {
  return Math.max(0, until - Math.floor(Date.now() / 1000));
}
function Countdown({ until }: { until: number }) {
  const [left, update] = useState(() => countdownValue(until));
  useEffect(() => {
    update(countdownValue(until));
    if (!countdownValue(until)) return;
    const id = setInterval(() => {
      const n = countdownValue(until);
      update(n);
      if (!n) clearInterval(id);
    }, 1000);
    return () => clearInterval(id);
  }, [until]);
  return <b>{duration(left)}</b>;
}
function high(
  r: Report,
  key: "peak" | "cpu" | "wall" | "calls",
  source?: string,
) {
  const values = r.status.samples
    .filter(
      (a) => r.now - a.created <= r.ttl && (!source || source === a.source),
    )
    .map((a) => a[key])
    .filter((v): v is number => v != null);
  return values.length ? Math.max(...values) : null;
}
function Level({ r }: { r: Report }) {
  const s = r.status;
  const text =
    s.block.scopes.length ||
    ["TOKEN_EXPIRED", "PERMISSION_DENIED"].includes(s.state)
      ? states[s.state]
      : s.state === "FRESH"
        ? s.policy.label
        : states[s.state];
  return (
    <span
      className={"qlevel q" + (s.block.throttled ? 5 : s.policy.level)}
      title={s.state}
    >
      <i />
      {text}
    </span>
  );
}
function Check({
  page,
  r,
  compact = false,
}: {
  page: string;
  r: Report;
  compact?: boolean;
}) {
  const [loading, busy] = useState(false),
    [cool, wait] = useState(false);
  const check = async (force: boolean) => {
    if (loading || cool) return;
    busy(true);
    try {
      const result = await api<{ cached: boolean; status: Report["status"] }>(
        "checkLimit",
        { page, force, endpoint: r.active ? "post" : undefined },
      );
      message(
        result.status?.missing || result.status?.peak == null
          ? noData
          : (result.cached ? "Dữ liệu đã lưu" : "Đã cập nhật") +
              " · " +
              pct(result.status.peak),
      );
    } catch (e) {
      message(e);
    } finally {
      busy(false);
      wait(true);
      setTimeout(() => wait(false), force ? 15000 : 1300);
    }
  };
  const disabled = !page || loading || cool || r.status.block.until > r.now;
  return (
    <div className="row">
      <Button size="sm" disabled={disabled} onClick={() => check(false)}>
        <ShieldCheck />
        {loading
          ? "Đang kiểm tra…"
          : compact
            ? "Kiểm tra hạn mức"
            : "Kiểm tra hạn mức API"}
      </Button>
      <Button
        variant="outline"
        size="icon"
        title="Làm mới bằng một GET tối thiểu"
        aria-label="Làm mới hạn mức"
        disabled={disabled}
        onClick={() => check(true)}
      >
        <RefreshCw />
      </Button>
    </div>
  );
}
function Recovery({ r }: { r: Report }) {
  const b = r.status.block;
  if (!b.scopes.length) return null;
  return (
    <div className="warning">
      {r.status.peak !== null &&
        "Mức sử dụng gần nhất " + pct(r.status.peak) + ". "}
      Đã dừng gửi lệnh xóa. {b.review ? "Cần kiểm tra thủ công. " : ""}
      {b.until > r.now ? (
        <>
          Kiểm tra lại sau <Countdown until={b.until} /> · {date(b.until)}
        </>
      ) : (
        "Đang chờ dữ liệu mới dưới ngưỡng phục hồi."
      )}
      <small>Phạm vi {b.scopes.join(" · ")}</small>
    </div>
  );
}
const lines = [
  ["calls", "Lượt gọi", "#337be6"],
  ["cpu", "CPU", "#16a086"],
  ["wall", "Tổng thời gian", "#a276df"],
  ["peak", "Cao nhất", "#ed852b"],
] as const;
function Chart({ r }: { r: Report }) {
  const [hover, inspect] = useState<Point>();
  const data = r.series;
  if (!data.length) return <Empty>Chưa có request trong khoảng đã chọn</Empty>;
  const max = Math.max(1, ...data.map((v) => v.requests));
  const x = (p: Point) =>
    42 +
    Math.max(0, Math.min(1, (p.bucket - r.now + r.window) / r.window)) * 760;
  const time = (v: number) =>
    new Date(v * 1000).toLocaleString("vi-VN", {
      timeZone: "Asia/Ho_Chi_Minh",
      ...(r.window > 86400
        ? { day: "2-digit", month: "2-digit" }
        : { hour: "2-digit", minute: "2-digit" }),
    });
  const point = hover && data.includes(hover) ? hover : data[data.length - 1];
  return (
    <>
      <div className="row wrap qlegend">
        {lines.map(([k, l, color]) => (
          <span key={k}>
            <i style={{ background: color }} />
            {l} {pct(point[k])}
          </span>
        ))}
      </div>
      <svg
        viewBox="0 0 830 238"
        className="chart"
        role="img"
        aria-label="Biểu đồ mức sử dụng và số yêu cầu"
        onMouseLeave={() => inspect(undefined)}
      >
        {[0, 50, 100].map((v) => (
          <g key={v}>
            <text x={0} y={125 - v}>
              {v}%
            </text>
            <path d={"M42 " + (121 - v) + "H809"} stroke="var(--border)" />
          </g>
        ))}
        {lines.map(([key, , color]) => (
          <g key={key}>
            {data.map((p, i) => {
              const v = p[key],
                prev = data[i - 1];
              if (v == null) return null;
              const y = 121 - Math.min(100, v);
              return (
                <g key={p.bucket}>
                  {prev &&
                    prev[key] != null &&
                    p.bucket - prev.bucket <= r.window / 50 && (
                      <line
                        x1={x(prev)}
                        x2={x(p)}
                        y1={121 - Math.min(100, prev[key]!)}
                        y2={y}
                        stroke={color}
                        strokeWidth="2"
                      />
                    )}
                  <circle cx={x(p)} cy={y} r="3" fill={color} />
                </g>
              );
            })}
          </g>
        ))}
        {data.map((p) => (
          <g key={p.bucket} onMouseEnter={() => inspect(p)}>
            <rect
              x={x(p) - 4}
              y={199 - (54 * p.requests) / max}
              width={8}
              height={(54 * p.requests) / max}
              rx={2}
              fill="#7dabe8"
            />
            <rect
              x={x(p) - 4}
              y={199 - (54 * p.deleted) / max}
              width={8}
              height={(54 * p.deleted) / max}
              rx={2}
              fill="#19957c"
            />
            {p.limits > 0 && (
              <path
                d={"M" + x(p) + " 12V202"}
                stroke="#e1394c"
                strokeDasharray="4 3"
              />
            )}
            <rect x={x(p) - 6} y="4" width="12" height="199" fill="transparent">
              <title>{date(p.bucket) + " · " + p.requests + " HTTP"}</title>
            </rect>
          </g>
        ))}
        {[0, 0.25, 0.5, 0.75, 1].map((f) => (
          <text key={f} x={44 + 750 * f} y="223" textAnchor="middle">
            {time(r.now - r.window * (1 - f))}
          </text>
        ))}
      </svg>
      <div className="row wrap qlegend">
        <small>{date(point.bucket)}</small>
        <span>
          <i style={{ background: "#7dabe8" }} />
          {point.requests} HTTP
        </span>
        <span>
          <i style={{ background: "#19957c" }} />
          {point.deleted} bài đã xóa
        </span>
        <span>
          <i style={{ background: "#e1394c" }} />
          {point.limits} lần giới hạn
        </span>
      </div>
    </>
  );
}
function Forecast({ r }: { r: Report }) {
  const p = r.status.policy,
    e = r.estimate?.range;
  return (
    <>
      <div className="stats">
        {[
          ["Nhóm thực thi", p.cap ? p.cap + " bài" : "Đang dừng"],
          ["Nhịp dự kiến", p.cap ? p.delay + " giây/bài" : "—"],
          ["Nghỉ giữa nhóm", p.rest + " giây"],
          ["Thời lượng dự kiến", duration(r.eta)],
        ].map(([l, v]) => (
          <div key={l}>
            <small>{l}</small>
            <strong>{v}</strong>
          </div>
        ))}
      </div>
      <small>
        Đánh giá theo chính sách nội bộ · {states[r.status.state]} ·{" "}
        {r.status.policy.label} · Kiểm tra lại{" "}
        {r.status.block.until
          ? date(r.status.block.until)
          : r.status.last
            ? date(r.status.last + r.ttl)
            : "khi nhận phản hồi tiếp theo"}
      </small>
      {r.eta !== null && (
        <small>
          Dự kiến kết thúc lúc {date(r.now + r.eta)} nếu tốc độ ổn định, chưa
          gồm thời gian mạng và lần chờ mới.
        </small>
      )}
      {e ? (
        <small>
          Dự báo đến ngưỡng nội bộ khoảng {e.low}–{e.high} bài · độ tin cậy{" "}
          {e.confidence}. Đây là xu hướng EWMA, không phải quota Meta.
        </small>
      ) : (
        <small>Chưa đủ dữ liệu để ước tính số video còn có thể xử lý.</small>
      )}
      {r.estimate?.trends.map((t) => (
        <small key={t.scope + t.method + t.endpoint}>
          {t.method} · {t.endpoint} · {t.scope} · EWMA {t.delta.toFixed(2)} điểm
          %/yêu cầu · {t.samples} mẫu
        </small>
      ))}
    </>
  );
}
export function ScanUsage({ page, total }: { page: string; total: number }) {
  const { data: r } = useReport(page, 3600, total);
  if (!r?.status) return null;
  return (
    <div className="stack qscan">
      <div className="row between">
        <div className="row">
          <Level r={r} />
          <b>API {pct(r.status.peak)}</b>
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => set({ tab: 10, page })}
        >
          Hạn mức Meta API
          <ChevronRight />
        </Button>
      </div>
      <Recovery r={r} />
      <Forecast r={r} />
    </div>
  );
}
export function Monitor({ d }: { d: Dashboard }) {
  const ref = useUI((v) => v.page);
  const q =
    d.queues.find((v) =>
      ["WaitingRateLimit", "Running", "WaitingNetwork"].includes(v.status),
    ) ?? d.queues.find((v) => v.pending);
  const page = String(q?.page_ref || ref || d.pages[0]?.ref || "");
  const { data: r } = useReport(page);
  if (!r?.status) return null;
  const { status: s } = r,
    p = s.policy;
  return (
    <section className="card monitor">
      <div className="row between wrap">
        <div className="row">
          <Level r={r} />
          <b>{q?.name || "Meta API"}</b>
          <span>
            API {pct(s.peak)} · CPU {pct(high(r, "cpu"))} · Tổng{" "}
            {pct(high(r, "wall"))}
          </span>
        </div>
        <div className="row">
          <Check page={page} r={r} compact />
          <Button
            variant="outline"
            size="icon"
            title="Xem chi tiết"
            onClick={() => set({ page, tab: 10 })}
          >
            <Activity />
          </Button>
          <Button
            variant="outline"
            size="icon"
            title="Xuất báo cáo API"
            onClick={() => exportData("usage", "csv")}
          >
            <Download />
          </Button>
        </div>
      </div>
      <small>
        {r.observed} DELETE trong 60 giây · {p.delay} giây/bài · Nhóm{" "}
        {r.active?.group_no || "—"} ({r.active?.group_done || 0}/{p.cap || "—"})
        · Ước tính {duration(r.eta)} · Cập nhật {date(r.recent?.created)}
      </small>
      {r.active && (
        <small>
          Đã xử lý {Number(r.active.total) - Number(r.active.remaining)}/
          {r.active.total} · Còn {r.active.remaining} bài
        </small>
      )}
      <Recovery r={r} />
    </section>
  );
}
const statLabels: Record<string, string> = {
  session: "Phiên hiện tại",
  m5: "5 phút",
  h1: "1 giờ",
  h24: "24 giờ",
  d7: "7 ngày",
  http: "HTTP",
  subrequests: "Thao tác API",
  reads: "GET",
  writes: "DELETE",
  retries: "Thử lại",
  success: "Thành công",
  failed: "Thất bại",
  limits: "Bị giới hạn",
  pauses: "Tự tạm dừng",
};
export function Quota({ d }: { d: Dashboard }) {
  const ref = useUI((v) => v.page);
  const page =
    d.pages.find((p) => p.ref === ref) ??
    d.pages.find((p) => p.available) ??
    d.pages[0];
  const [window, choose] = useState(3600);
  const q = useReport(page?.ref || "", window);
  const r = q.data;
  if (q.error) return <div className="warning">{String(q.error)}</div>;
  if (!r?.status) return <div className="skeleton" />;
  const s = r.status;
  const values = [
    ["Lượt gọi", high(r, "calls")],
    ["CPU", high(r, "cpu")],
    ["Tổng thời gian", high(r, "wall")],
    ["Ứng dụng", high(r, "peak", "x-app-usage")],
    ["Business use case", high(r, "peak", "x-business-use-case-usage")],
    ["Fanpage", high(r, "peak", "x-page-usage")],
  ] as const;
  return (
    <>
      <div className="row between wrap">
        <select
          aria-label="Fanpage theo dõi"
          value={page?.ref || ""}
          onChange={(e) =>
            set({ page: e.target.value, scan: 0, selected: [], filter: blank })
          }
        >
          {!page && <option value="">Chưa có Fanpage</option>}
          {d.pages.map((p) => (
            <option key={p.ref} value={p.ref}>
              {p.name} · {p.id} · {p.owner}
            </option>
          ))}
        </select>
        <div className="row">
          <Check page={page?.available ? page.ref : ""} r={r} />
          <Button
            variant="outline"
            size="icon"
            title="Cài đặt hạn mức"
            onClick={() => set({ tab: 9 })}
          >
            <SlidersHorizontal />
          </Button>
        </div>
      </div>
      <section className="card stack">
        <div className="row between wrap">
          <div>
            <h2>{page?.name || "Hạn mức ứng dụng"}</h2>
            <small>
              Page ID {page?.id || "—"} · App ID chưa xác định ·{" "}
              {r.recent?.token_kind || "Page"} Token ·{" "}
              {page?.available ? states[s.token] : "Chưa kết nối"} ·{" "}
              {states[s.connection]} · v27.0
            </small>
          </div>
          <Level r={r} />
        </div>
        <div className="qsummary">
          <div className={"qpeak q" + (s.block.throttled ? 5 : s.policy.level)}>
            <small>Mức bảo vệ cao nhất</small>
            <strong>{pct(s.peak)}</strong>
            <small>
              {s.peak === null
                ? "Chưa có dữ liệu mới"
                : "Cách ngưỡng dừng " +
                  Math.max(0, r.threshold - s.peak) +
                  " điểm %"}
            </small>
          </div>
          <div className="qmeters">
            {values.map(([l, v]) => (
              <div key={l}>
                <div className="row between">
                  <small>{l}</small>
                  <b>{pct(v)}</b>
                </div>
                {v !== null ? (
                  <progress max={100} value={v} />
                ) : (
                  <div className="qempty" />
                )}
              </div>
            ))}
          </div>
        </div>
        <div className="row between wrap">
          <small>
            {s.state} ·{" "}
            {s.age === null
              ? "Chưa có mẫu"
              : date(s.last) + " · " + fmt(s.age) + " giây trước"}{" "}
            · Cache {r.ttl} giây
          </small>
          <small>Phục hồi dự kiến {date(s.block.until)}</small>
        </div>
        {(s.missing || s.peak === null) && (
          <div className="note">
            <ShieldCheck />
            {noData} {!s.block.scopes.length && "Áp dụng tốc độ thận trọng."}
          </div>
        )}
        <Recovery r={r} />
        {!!s.samples.length && (
          <details>
            <summary>Chi tiết phạm vi · {s.samples.length}</summary>
            <div className="overflow-auto">
              <table>
                <thead>
                  <tr>
                    {[
                      "Nguồn",
                      "Phạm vi",
                      "Lượt gọi",
                      "CPU",
                      "Thời gian",
                      "Hồi phục",
                      "Nhận lúc",
                    ].map((v) => (
                      <th key={v}>{v}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {s.samples.map((v) => (
                    <tr key={v.scope}>
                      <td>{v.source}</td>
                      <td>{v.scope}</td>
                      <td>{pct(v.calls)}</td>
                      <td>{pct(v.cpu)}</td>
                      <td>{pct(v.wall)}</td>
                      <td>{v.minutes == null ? "—" : v.minutes + " phút"}</td>
                      <td>{date(v.created)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </details>
        )}
      </section>
      <section className="card stack">
        <div className="row between wrap">
          <h2>Hoạt động theo thời gian</h2>
          <div className="tabs range">
            {windows.map(([w, l]) => (
              <button
                key={w}
                className={w === window ? "chosen" : ""}
                onClick={() => choose(w)}
              >
                {l}
              </button>
            ))}
          </div>
        </div>
        <Chart r={r} />
      </section>
      <section className="card stack">
        <div className="row between">
          <h2>Yêu cầu do DoTo thực hiện</h2>
          <Button
            variant="outline"
            size="sm"
            onClick={() => exportData("usage", "csv")}
          >
            <Download />
            Xuất toàn bộ CSV
          </Button>
        </div>
        <div className="stats qstats">
          {Object.entries(statLabels).map(([key, l]) => (
            <div key={key}>
              <small>{l}</small>
              <b>{fmt(r.stats[key])}</b>
            </div>
          ))}
        </div>
        <small>
          Thống kê trong {r.retention} ngày lưu chi tiết. Thao tác API tính
          riêng từng lệnh con. Số request không biểu thị quota còn lại.
        </small>
      </section>
      <section className="card stack">
        <div className="row">
          <Timer />
          <h2>Ước tính xử lý</h2>
        </div>
        <Forecast r={r} />
      </section>
      <section className="card">
        <div className="row between">
          <h2>Nhật ký điều tiết</h2>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => exportData("events", "xlsx")}
          >
            <Download />
            Xuất toàn bộ XLSX
          </Button>
        </div>
        {r.events.length ? (
          r.events.map((e, i) => (
            <div key={i} className="line">
              <strong>{states[String(e.event)] || e.event}</strong>
              <small>
                {e.scope} · {date(e.created)}
              </small>
            </div>
          ))
        ) : (
          <Empty>Chưa có sự kiện điều tiết</Empty>
        )}
      </section>
    </>
  );
}
export function RateSettings({
  c,
  update,
}: {
  c: Config;
  update: (v: Config) => void;
}) {
  return (
    <>
      <div className="row between">
        <h2>Meta API · Điều tiết hạn mức</h2>
        <Button
          size="sm"
          variant="outline"
          onClick={() =>
            api<Config>("defaults")
              .then((v) => update({ ...v, theme: c.theme }))
              .catch(message)
          }
        >
          Khôi phục mặc định
        </Button>
      </div>
      <div className="fields">
        <label>
          Chế độ
          <select
            value={c.mode}
            onChange={(e) => update({ ...c, mode: e.target.value })}
          >
            <option value="automatic">Automatic · Khuyến nghị</option>
            <option value="conservative">Conservative · Thận trọng</option>
            <option value="custom">Custom · Tùy chỉnh</option>
          </select>
        </label>
        {(
          [
            ["resume", "Tiếp tục dưới (%)"],
            ["cooldown", "Chờ tối thiểu (giây)"],
            ["recovery_limit", "Số lần phục hồi"],
            ["retention", "Lưu chi tiết (ngày)"],
          ] as const
        ).map(([k, l]) => (
          <label key={k}>
            {l}
            <input
              type="number"
              value={c[k]}
              onChange={(e) => update({ ...c, [k]: +e.target.value })}
            />
          </label>
        ))}
      </div>
      <label className="check">
        <input
          type="checkbox"
          checked={c.auto_recover}
          onChange={(e) => update({ ...c, auto_recover: e.target.checked })}
        />
        Tự kiểm tra và tiếp tục khi đủ điều kiện phục hồi
      </label>
      {c.mode === "custom" && (
        <div className="overflow-auto">
          <table>
            <thead>
              <tr>
                <th>Giai đoạn</th>
                <th>Giây/bài</th>
                <th>Bài/nhóm</th>
                <th>Nghỉ nhóm (giây)</th>
              </tr>
            </thead>
            <tbody>
              {c.tiers.map((t, i) => (
                <tr key={i}>
                  <td>{["Giảm tốc", "Cảnh báo", "Hạn chế", "Chưa rõ"][i]}</td>
                  {t.map((v, j) => (
                    <td key={j}>
                      <input
                        type="number"
                        value={v}
                        onChange={(e) =>
                          update({
                            ...c,
                            tiers: c.tiers.map((a, b) =>
                              b === i
                                ? a.map((x, y) =>
                                    y === j ? +e.target.value : x,
                                  )
                                : a,
                            ),
                          })
                        }
                      />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <small>
        Không thể rút ngắn thời gian chờ bắt buộc từ Meta. Mức sử dụng cao hơn
        chỉ có thể giảm tốc hoặc giảm kích thước nhóm.
      </small>
    </>
  );
}
