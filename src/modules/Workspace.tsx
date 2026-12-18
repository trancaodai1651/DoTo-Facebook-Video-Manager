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
  fmt,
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
    [remove, ask] = useState(""),
    [id, page] = useState("");
  const token = useRef<HTMLInputElement>(null);
  async function connect(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!token.current || busy || d.busy) return;
    working(true);
    const request = api<{ pages: number; page: string | null }>("connect", {
      kind,
      save,
      page: id.trim(),
      replace,
      token: token.current.value,
    });
    token.current.value = "";
    try {
      const result = await request;
      message("Kết nối thành công · " + result.pages + " Fanpage");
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
      message(e);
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
        <label className="check">
          <input
            type="checkbox"
            checked={save}
            onChange={(e) => persist(e.target.checked)}
          />
          Lưu Page Token trên thiết bị
        </label>
        <div className="note">
          <ShieldCheck />
          {save
            ? "Page Token được lưu cho lần mở tiếp theo."
            : "Token chỉ tồn tại trong phiên. Sau khi thoát, cần kết nối lại."}
        </div>
        <div className="row">
          {replace && (
            <Button type="button" variant="outline" onClick={() => change("")}>
              Hủy
            </Button>
          )}
          <Button type="submit" disabled={busy || d.busy}>
            {busy ? "Đang kiểm tra…" : "Kiểm tra và kết nối"}
            <ArrowRight />
          </Button>
        </div>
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
export function Pages({ d }: { d: Dashboard }) {
  const [q, search] = useState("");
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
            </div>
          </div>
          <div className="row">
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
    </section>
  );
}
export function Scanner({ d }: { d: Dashboard }) {
  const { page, scan } = useUI();
  const current =
    d.scans.find((a) => a.id === scan) ??
    d.scans.find((a) => !page || a.page === page);
  const [preset, choose] = useState(3),
    [dates, update] = useState(range(3)),
    [busy, working] = useState(false);
  const pages = d.pages.filter((a) => a.available);
  const selected = pages.find((a) => !page || a.ref === page)?.ref ?? "";
  useEffect(() => {
    if (!selected || d.busy) return;
    const timer = setTimeout(() => {
      void api("checkLimit", { page: selected, force: false }).catch(message);
    }, 400);
    return () => clearTimeout(timer);
  }, [selected]);
  async function start() {
    working(true);
    try {
      const id = await api<number>("scan", {
        page: selected,
        start: dates[0],
        end: dates[1],
      });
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
        <div className="row between">
          <small>
            Meta trả về khoảng 600 bài được xếp hạng mỗi năm. Kết quả có thể
            thiếu video.
          </small>
          {selected ? (
            <Button
              onClick={start}
              disabled={
                busy ||
                d.busy ||
                (preset !== 8 &&
                  (!dates[0] || !dates[1] || dates[0] > dates[1]))
              }
            >
              <ScanLine />
              Bắt đầu quét
            </Button>
          ) : (
            <Button onClick={() => set({ tab: 1 })}>Kết nối tài khoản</Button>
          )}
        </div>
      </section>
      {current ? (
        <ScanCard a={current} d={d} />
      ) : (
        <section className="card">
          <Empty>Chọn Fanpage và khoảng thời gian để bắt đầu</Empty>
        </section>
      )}
    </>
  );
}
export function ScanCard({ a, d }: { a: Scan; d: Dashboard }) {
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
          ["Tìm thấy", a.found],
          ["Có thể yêu cầu xóa bài", a.eligible],
          ["Không hỗ trợ", a.found - a.eligible],
          ["Trùng", a.duplicates],
          ["Ngoài phạm vi", a.outside],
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
        {a.error ? " · " + a.error : ""}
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
