import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  ArrowRight,
  CheckCircle2,
  Clock3,
  Copy,
  Files,
  Flag,
  KeyRound,
  ListVideo,
  Pause,
  Play,
  Plus,
  ScanLine,
  ShieldCheck,
  Trash2,
  TriangleAlert,
  Video,
  XCircle,
} from "lucide-react";
import {
  api,
  blank,
  date,
  errorText,
  fmt,
  localWeb,
  message,
  openScan,
  presets,
  range,
  set,
  useUI,
  type Dashboard,
  type Scan,
} from "../lib";
import { Button } from "../components/ui/button";
import { Badge, Clock, Empty, Modal } from "../components/common";
import { ScanUsage, RateSettings } from "./Quota";
export function Home({ d }: { d: Dashboard }) {
  const a = d.summary,
    last = d.scans[0];
  const metrics = [
    ["Fanpage", a.pages, Flag],
    ["Đã quét", a.found, Video],
    ["Chờ xóa bài", a.pending, Clock3],
    ["Đã xóa bài", a.success, CheckCircle2],
    ["Thất bại", a.failed, XCircle],
    ["Cần kiểm tra", a.review, TriangleAlert],
  ] as const;
  return (
    <>
      <section className="hero">
        <div>
          <div className="eyebrow">QUẢN LÝ NỘI DUNG</div>
          <h1>{a.pages ? "Bắt đầu quét video" : "Kết nối Fanpage đầu tiên"}</h1>
          <p>
            {a.pages
              ? "Chọn khoảng ngày, xem từng bài và xác nhận danh sách trước khi xử lý."
              : "Nhập Page Access Token và Page ID để bắt đầu quét."}
          </p>
          <Button onClick={() => set({ tab: a.pages ? 3 : 1 })}>
            {a.pages ? <ScanLine /> : <Plus />}
            {a.pages ? "Quét video" : "Kết nối Fanpage"}
            <ArrowRight />
          </Button>
        </div>
        <div className="art">
          <div />
          <div />
          <div>
            <Play fill="currentColor" size={48} />
          </div>
        </div>
      </section>
      <div className="metrics">
        {metrics.map(([label, v, Icon], i) => (
          <button
            className={"card metric m" + i}
            key={label}
            onClick={() => set({ tab: i ? (i === 1 ? 6 : 5) : 2 })}
          >
            <Icon size={20} />
            <b>{fmt(v)}</b>
            <small>{label}</small>
          </button>
        ))}
      </div>
      <div className="grid2">
        <section className="card">
          <div className="row between">
            <h2>Lần quét gần đây</h2>
            <Button variant="ghost" size="sm" onClick={() => set({ tab: 6 })}>
              Lịch sử <ArrowRight />
            </Button>
          </div>
          {last ? (
            d.scans.slice(0, 4).map((a) => (
              <button key={a.id} className="line" onClick={() => openScan(a)}>
                <div>
                  <strong>{a.name}</strong>
                  <small>
                    {date(a.created)} · {fmt(a.found)} bài
                  </small>
                </div>
                <Badge value={a.status} />
              </button>
            ))
          ) : (
            <Empty>Chưa có lần quét nào</Empty>
          )}
        </section>
        <section className="card">
          <h2>Hoạt động API</h2>
          <div className="row between mt-5">
            <small>Mức sử dụng cao nhất gần đây</small>
            <strong>
              {d.usage?.peak == null ? "Chưa có header" : d.usage.peak + "%"}
            </strong>
          </div>
          {d.usage?.peak != null && (
            <progress max={100} value={Number(d.usage.peak)} />
          )}
          <small>
            {d.usage
              ? date(d.usage.created)
              : "Dữ liệu sẽ xuất hiện sau lần gọi API đầu tiên."}
          </small>
          <div className="line">
            <span>Hàng đợi đang chạy</span>
            <b>{a.active}</b>
          </div>
          <div className="row between">
            <span>Thời gian tối thiểu theo cấu hình</span>
            <b>
              {a.pending
                ? "≥ " +
                  fmt(
                    Math.ceil(
                      (a.pending * d.config.delay +
                        Math.max(
                          0,
                          d.queues.filter((q) => q.pending).length - 1,
                        ) *
                          d.config.rest) /
                        60,
                    ),
                  ) +
                  " phút"
                : "—"}
            </b>
          </div>
        </section>
      </div>
    </>
  );
}
export function Accounts({ d }: { d: Dashboard }) {
  const [kind, choose] = useState("page"),
    [save, persist] = useState(false),
    [busy, working] = useState(false),
    [replace, change] = useState(""),
    [connectError, setConnectError] = useState(""),
    [remove, ask] = useState(""),
    [id, page] = useState("");
  const token = useRef<HTMLInputElement>(null);
  async function connect(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!token.current || busy || d.busy) return;
    working(true);
    setConnectError("");
    const request = api<{
      pages: number;
      page: string | null;
      resumed_queues?: number;
    }>("connect", {
      kind,
      save,
      page: id.trim(),
      replace,
      token: token.current.value,
    });
    token.current.value = "";
    try {
      const result = await request;
      message(
        result.resumed_queues
          ? `Đã cập nhật Token · ${result.resumed_queues} hàng đợi đã được lên lịch tiếp tục.`
          : "Kết nối thành công · " + result.pages + " Fanpage",
      );
      change("");
      if (result.page && !replace) {
        set({
          tab: 3,
          page: result.page,
          scan: 0,
          selected: [],
          filter: blank,
        });
      } else {
        set({ tab: 2 });
      }
    } catch (e) {
      setConnectError(String(e));
      token.current?.focus();
    } finally {
      working(false);
    }
  }
  return (
    <div className="grid2">
      <form className="card stack" onSubmit={connect}>
        <div className="row">
          <KeyRound />
          <h2>{replace ? "Thay Token · " + replace : "Kết nối Fanpage"}</h2>
        </div>
        <div className="tabs">
          {["user", "page"].map((k) => (
            <button
              key={k}
              type="button"
              disabled={busy || !!replace}
              aria-pressed={kind === k}
              className={kind === k ? "chosen" : ""}
              onClick={() => choose(k)}
            >
              {k === "user" ? "User Access Token" : "Page Access Token"}
            </button>
          ))}
        </div>
        {kind === "page" && (
          <label>
            Page ID
            <input
              inputMode="numeric"
              required
              readOnly={!!replace}
              value={id}
              onChange={(e) => page(e.target.value)}
            />
          </label>
        )}
        <label>
          {kind === "page" ? "Page Access Token" : "User Access Token"}
          <input
            ref={token}
            type="password"
            required
            autoComplete="off"
            spellCheck={false}
          />
        </label>
        {!localWeb && (
          <label className="check">
            <input
              type="checkbox"
              checked={save}
              onChange={(e) => persist(e.target.checked)}
            />
            Lưu Page Token trên thiết bị
          </label>
        )}
        <div className="note">
          <ShieldCheck />
          {save
            ? "Page Token được lưu cho lần mở tiếp theo."
            : "Token chỉ tồn tại trong phiên. Sau khi thoát, cần kết nối lại."}
        </div>
        <div className="row">
          {replace && (
            <Button type="button" variant="outline" onClick={() => { change(""); setConnectError(""); }}>
              Hủy
            </Button>
          )}
          <Button type="submit" disabled={busy || d.busy}>
            {busy ? "Đang kiểm tra…" : replace ? "Kiểm tra và thay Token" : "Kiểm tra và kết nối"}
            <ArrowRight />
          </Button>
        </div>
        {connectError && <div className="warning" role="alert">{connectError}</div>}
        <small>
          Phân quyền theo nhu cầu · pages_show_list để liệt kê,
          pages_read_engagement để đọc, pages_manage_posts để yêu cầu xóa bài.
          Không dán App Secret.
        </small>
      </form>
      <section className="card">
        <h2>Tài khoản đã kết nối</h2>
        {!d.accounts.length && <Empty>Chưa kết nối tài khoản</Empty>}
        {d.accounts.map((a) => (
          <div key={a.id} className="entry">
            <strong>{a.name}</strong>
            <small>
              {a.id} ·{" "}
              {a.saved
                ? "Đã lưu"
                : d.pages.some((p) => p.account === a.id && p.available)
                  ? "Trong phiên"
                  : "Đã ngắt"}
            </small>
            <small>{a.permissions}</small>
            <div className="row">
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  choose(String(a.kind));
                  change(String(a.id));
                  page(String(a.id).split(":")[1]);
                  persist(!localWeb && !!a.saved);
                  setConnectError("");
                }}
              >
                Thay Token
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={d.busy}
                onClick={() => ask(String(a.id))}
              >
                <Trash2 />
                Gỡ Token
              </Button>
            </div>
          </div>
        ))}
      </section>
      {remove && (
        <Modal title="Gỡ Token khỏi máy?" close={() => ask("")}>
          <p>{remove} · Giữ lại lịch sử quét và hàng đợi.</p>
          <Button
            variant="destructive"
            onClick={() =>
              api("forget", { account: remove })
                .then(() => ask(""))
                .catch(message)
            }
          >
            Gỡ Token
          </Button>
        </Modal>
      )}
    </div>
  );
}
function remaining(until: number, timestamp: number) {
  const seconds = Math.max(0, until - timestamp);
  if (!seconds) return "Đã hết hạn";
  const hours = Math.ceil(seconds / 3600);
  if (seconds < 3600) return `Còn ${Math.ceil(seconds / 60)} phút`;
  return hours < 24
    ? `Còn ${hours} giờ`
    : `Còn ${Math.floor(hours / 24)} ngày ${hours % 24} giờ`;
}

export function Pages({ d }: { d: Dashboard }) {
  const [q, search] = useState("");
  const [expiryPage, inspect] = useState("");
  const [checking, setChecking] = useState(false);
  const [timestamp, tick] = useState(() => Math.floor(Date.now() / 1000));
  const debuggerInput = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const timer = setInterval(() => tick(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(timer);
  }, []);
  const list = d.pages.filter((p) =>
    (p.name + p.id).toLowerCase().includes(q.toLowerCase()),
  );
  return (
    <section className="card">
      <div className="row between">
        <input
          className="search"
          placeholder="Tìm theo tên hoặc Page ID"
          value={q}
          onChange={(e) => search(e.target.value)}
        />
        <Button onClick={() => set({ tab: 1 })}>
          <Plus />
          Kết nối
        </Button>
      </div>
      {list.map((p) => (
        <div className="line" key={p.ref}>
          <div className="row">
            <div className="tile">
              <Flag />
            </div>
            <div>
              <strong>{p.name}</strong>
              <small>
                {p.id} · {p.owner} · {p.available ? "Đã kết nối" : "Cần Token"}
              </small>
              {!!p.available && (
                <small>
                  {p.token_valid === 0
                    ? "Meta báo Token không hợp lệ"
                    : typeof p.expires === "number"
                      ? p.expires === 0
                        ? "Meta không đặt mốc hết hạn Token"
                        : `Token · ${remaining(p.expires, timestamp)} · ${date(p.expires)}`
                      : "Chưa có mốc hết hạn Token"}
                  {p.token_valid !== 0 &&
                    typeof p.data_expires === "number" && (
                      <>
                        <br />
                        Quyền truy cập dữ liệu ·{" "}
                        {remaining(p.data_expires, timestamp)} ·{" "}
                        {date(p.data_expires)}
                      </>
                    )}
                </small>
              )}
            </div>
          </div>
          <div className="row">
            <Button
              size="sm"
              variant="outline"
              disabled={!p.available || d.busy}
              onClick={() => inspect(p.ref)}
            >
              Xem hạn Token
            </Button>
            <Button
              variant="ghost"
              onClick={() =>
                set({
                  tab: 10,
                  page: p.ref,
                  scan: 0,
                  selected: [],
                  filter: blank,
                })
              }
            >
              Hạn mức API
            </Button>
            <Button
              variant="outline"
              disabled={!p.available || d.busy}
              onClick={() =>
                api("verify", { page: p.ref })
                  .then(() =>
                    message("Token hợp lệ và đọc được published_posts"),
                  )
                  .catch(message)
              }
            >
              Kiểm tra Token
            </Button>
            <Button
              disabled={!p.available}
              onClick={() =>
                set({
                  page: p.ref,
                  tab: 3,
                  scan: 0,
                  selected: [],
                  filter: blank,
                })
              }
            >
              <ScanLine />
              Quét video
            </Button>
          </div>
        </div>
      ))}
      {!list.length && <Empty>Không có Fanpage phù hợp</Empty>}
      {expiryPage && (
        <Modal
          title="Thời hạn Page Token"
          close={() => {
            if (!checking) inspect("");
          }}
        >
          <p>
            Nhập App Access Token hoặc User Access Token của nhà phát triển
            thuộc cùng ứng dụng Meta đã cấp Page Token. Meta dùng quyền này để
            trả thông tin hết hạn.
          </p>
          <label>
            Token xác minh
            <input ref={debuggerInput} type="password" autoComplete="off" />
          </label>
          <Button
            disabled={checking}
            onClick={async () => {
              if (!debuggerInput.current) return;
              const secret = debuggerInput.current.value;
              debuggerInput.current.value = "";
              setChecking(true);
              try {
                await api("inspectExpiry", {
                  page: expiryPage,
                  debugger: secret,
                });
                inspect("");
              } catch (error) {
                message(error);
              } finally {
                setChecking(false);
              }
            }}
          >
            {checking ? "Đang đọc từ Meta…" : "Đọc thời hạn"}
          </Button>
        </Modal>
      )}
    </section>
  );
}
export function Scanner({ d }: { d: Dashboard }) {
  const { page, scan } = useUI();
  const current = scan
    ? d.scans.find((a) => a.id === scan && (!page || a.page === page))
    : d.scans.find((a) => !page || a.page === page);
  const [preset, choose] = useState(3),
    [dates, update] = useState(range(3)),
    [includeOutside, keepOutside] = useState(false),
    [busy, working] = useState(false);
  const pages = d.pages.filter((a) => a.available);
  const selected = pages.find((a) => !page || a.ref === page)?.ref ?? "";
  useEffect(() => {
    if (localWeb || !selected || d.busy) return;
    const timer = setTimeout(() => {
      void api("checkLimit", { page: selected, force: false }).catch(message);
    }, 400);
    return () => clearTimeout(timer);
  }, [selected]);
  async function start(allTime = false) {
    const all = allTime || preset === 8;
    working(true);
    try {
      const id = await api<number>("scan", {
        page: selected,
        scope: all ? "all" : "range",
        start: all ? "" : dates[0],
        end: all ? "" : dates[1],
        includeOutside: !all && includeOutside,
      });
      if (allTime) {
        choose(8);
        update(range(8));
      }
      set({ page: selected, scan: id, selected: [], filter: blank });
    } catch (e) {
      message(e);
    } finally {
      working(false);
    }
  }
  return (
    <>
      <section className="card stack">
        <div className="row between">
          <h2>Phạm vi quét</h2>
          <small>Asia/Ho_Chi_Minh · UTC+7</small>
        </div>
        <div className="fields">
          <label>
            Fanpage
            <select
              value={selected}
              onChange={(e) =>
                set({
                  page: e.target.value,
                  scan: 0,
                  selected: [],
                  filter: blank,
                })
              }
            >
              <option value="" disabled>
                Chưa kết nối
              </option>
              {pages.map((p) => (
                <option key={p.ref} value={p.ref}>
                  {p.name} · {p.id} · {p.owner}
                </option>
              ))}
            </select>
          </label>
          <label>
            Khoảng thời gian
            <select
              value={preset}
              onChange={(e) => {
                const i = +e.target.value;
                choose(i);
                update(range(i));
              }}
            >
              {presets.map((p, i) => (
                <option key={p} value={i}>
                  {p}
                </option>
              ))}
            </select>
          </label>
          {preset !== 8 &&
            dates.map((v, i) => (
              <label key={i}>
                {i ? "Đến hết ngày" : "Từ ngày"}
                <input
                  type="date"
                  value={v}
                  onChange={(e) => {
                    choose(7);
                    update(dates.map((x, j) => (i === j ? e.target.value : x)));
                  }}
                />
              </label>
            ))}
        </div>
        {preset !== 8 && (
          <label className="check">
            <input type="checkbox" checked={includeOutside} onChange={(e) => keepOutside(e.target.checked)} />
            Lưu thêm video ngoài kỳ trong một tab riêng
          </label>
        )}
        <div className="row between">
          <small>
            Meta trả về khoảng 600 bài được xếp hạng mỗi năm. Kết quả có thể
            thiếu video.
          </small>
          {selected ? (
            <Button
              onClick={() => start()}
              disabled={
                busy ||
                d.busy ||
                (preset !== 8 &&
                  (!dates[0] || !dates[1] || dates[0] > dates[1]))
              }
            >
              <ScanLine />
              {preset === 8 ? "Quét toàn thời gian" : "Quét khoảng đã chọn"}
            </Button>
          ) : (
            <Button onClick={() => set({ tab: 1 })}>Kết nối tài khoản</Button>
          )}
        </div>
      </section>
      {current ? (
        <ScanCard
          a={current}
          d={d}
          scanAll={
            selected === current.page && !busy ? () => start(true) : undefined
          }
        />
      ) : (
        <section className="card">
          <Empty>Chọn Fanpage và khoảng thời gian để bắt đầu</Empty>
        </section>
      )}
    </>
  );
}
export function ScanCard({
  a,
  d,
  scanAll,
}: {
  a: Scan;
  d: Dashboard;
  scanAll?: () => void;
}) {
  const active = ["Running", "WaitingNetwork", "WaitingRateLimit"].includes(
      a.status,
    ),
    done = ["Completed", "Cancelled"].includes(a.status);
  const control = (action: string) =>
    api("scanControl", { scan: a.id, action }).catch(message);
  return (
    <section className="card stack">
      <div className="row between">
        <div>
          <h2>
            {a.name} · #{a.id}
          </h2>
          <small>
            {a.start ? a.start + " → " + a.end : "Toàn thời gian"} ·{" "}
            {date(a.created)}
          </small>
        </div>
        <Badge value={a.status} />
      </div>
      {active && <progress />}
      {(done || !active) && <ScanUsage page={a.page} total={a.eligible} />}
      <div className="stats">
        {[
          [a.start ? "Trong khoảng ngày" : "Tìm thấy", a.found],
          ["Có thể yêu cầu xóa bài", a.eligible],
          ["Không hỗ trợ", a.found - a.eligible],
          ["Trùng", a.duplicates],
          ["Ngoài khoảng ngày", a.outside],
          ["Trang API", a.pages_read],
          ["Yêu cầu", a.calls],
          ["Dự kiến số hàng", a.estimated],
        ].map(([k, v]) => (
          <div key={k}>
            <small>{k}</small>
            <b>{fmt(v)}</b>
          </div>
        ))}
      </div>
      {!!a.outside && (
        <div className="note">
          <div>
            <strong>
              Đã đọc {fmt(a.found + Number(a.outside))} lượt bài có video
              {a.duplicates ? " (chưa tính trùng)" : ""}.
            </strong>
            {Number(a.outside_saved) > 0 && (
              <p>
                {fmt(a.before_start)} bài trước {a.start} ·{" "}
                {fmt(Number(a.outside_saved) - Number(a.before_start))} bài sau{" "}
                {a.end} theo giờ Việt Nam.
              </p>
            )}
            {Number(a.outside_saved || 0) < Number(a.outside) && (
              <p>
                Phiên cũ chỉ lưu số lượt ngoài kỳ. Quét lại để lấy danh sách
                bài.
              </p>
            )}
            <div className="row wrap">
              {!!a.outside_saved && (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    set({
                      scan: a.id,
                      page: a.page,
                      tab: 4,
                      selected: [],
                      filter: { ...blank, outside: true },
                    })
                  }
                >
                  Xem bài ngoài kỳ
                </Button>
              )}
              {scanAll && !active && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={d.busy}
                  onClick={scanAll}
                >
                  Quét lại toàn thời gian
                </Button>
              )}
            </div>
          </div>
        </div>
      )}
      <small>
        {a.status === "Completed"
          ? "Hoàn thành trong phạm vi API trả về"
          : "Kết quả một phần"}{" "}
        ·{" "}
        {a.finished || active ? (
          <Clock start={a.created} end={Number(a.finished) || undefined} />
        ) : (
          date(a.created)
        )}{" "}
        {a.error ? " · " + errorText(a.error, "DOTO-LEGACY") : ""}
      </small>
      <div className="row">
        {!done && (
          <>
            <Button
              variant="outline"
              disabled={!active && d.busy}
              onClick={() => control(active ? "pause" : "resume")}
            >
              {active ? <Pause /> : <Play />}
              {active ? "Tạm dừng" : "Tiếp tục"}
            </Button>
            <Button variant="ghost" onClick={() => control("cancel")}>
              Hủy quét
            </Button>
          </>
        )}
        <Button onClick={() => openScan(a)}>
          <ListVideo />
          Xem kết quả
        </Button>
      </div>
    </section>
  );
}
export function Settings({ d }: { d: Dashboard }) {
  const [c, update] = useState(d.config);
  return (
    <section className="card stack">
      <RateSettings c={c} update={update} />
      <h2>Cấu hình xử lý tuần tự</h2>
      <div className="fields">
        {(
          [
            ["limit", "Giới hạn nội bộ"],
            ["buffer", "Dự phòng"],
            ["delay", "Nghỉ giữa bài (giây)"],
            ["rest", "Nghỉ giữa hàng (giây)"],
            ["retries", "Số lần thử lại"],
          ] as const
        ).map(([k, label]) => (
          <label key={k}>
            {label}
            <input
              type="number"
              value={c[k]}
              onChange={(e) => update({ ...c, [k]: +e.target.value })}
            />
          </label>
        ))}
        <label>
          Giao diện
          <select
            value={c.theme}
            onChange={(e) => update({ ...c, theme: e.target.value })}
          >
            <option value="system">Theo hệ thống</option>
            <option value="light">Sáng</option>
            <option value="dark">Tối</option>
          </select>
        </label>
      </div>
      <div className="note">
        <Files />
        {c.limit - c.buffer} bài mỗi hàng · 1 hàng và 1 lệnh xóa tại một thời
        điểm. Đây là cấu hình nội bộ, không phải HTTP Batch hoặc hạn mức chính
        thức.
      </div>
      <h2>Ngưỡng điều tiết nội bộ (%)</h2>
      <div className="fields">
        {["Giảm tốc", "Cảnh báo", "Hạn chế", "Tự động tạm dừng"].map((l, i) => (
          <label key={l}>
            {l}
            <input
              type="number"
              value={c.thresholds[i]}
              onChange={(e) =>
                update({
                  ...c,
                  thresholds: c.thresholds.map((v, j) =>
                    i === j ? +e.target.value : v,
                  ),
                })
              }
            />
          </label>
        ))}
      </div>
      <label className="check">
        <input
          type="checkbox"
          checked={c.notify}
          onChange={(e) => update({ ...c, notify: e.target.checked })}
        />
        Thông báo khi tác vụ kết thúc hoặc dừng
      </label>
      <div className="row">
        <Button
          disabled={d.busy}
          onClick={() =>
            api("settings", c)
              .then(() => message("Đã lưu cài đặt"))
              .catch(message)
          }
        >
          Lưu cài đặt
        </Button>
        <Button variant="outline" onClick={() => update(d.config)}>
          <Copy />
          Hoàn tác
        </Button>
      </div>
    </section>
  );
}
