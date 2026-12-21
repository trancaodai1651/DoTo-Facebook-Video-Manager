import { useState, useRef, useMemo, useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTable } from "@tanstack/react-table";
import {
  ArrowUpDown,
  Download,
  ExternalLink,
  Film,
  Trash2,
} from "lucide-react";
import {
  api,
  blank,
  date,
  errorText,
  exportData,
  fmt,
  localWeb,
  message,
  openScan,
  pick,
  set,
  targets,
  useUI,
  vn,
  type Dashboard,
  type Row,
  type Filter,
  type Scan,
} from "../lib";
import { Button } from "../components/ui/button";
import { Badge, Empty, Modal, Pager } from "../components/common";
type Item = Row & {
  post: string;
  title: string;
  kind: string;
  thumb: string;
  ok: number;
};
interface Result {
  items: Item[];
  summary: { total: number; visible: number; eligible: number };
}
interface Plan {
  job: number;
  page: string;
  name: string;
  total: number;
  sizes: number[];
  scan: number;
  created: number;
  start: string;
  end: string;
  selected: boolean;
  partial: boolean;
  filters: Filter;
}
function Thumb({ item }: { item: Item }) {
  return /^https:\/\/[\w.-]+\.(fbcdn|fbsbx)\.net\//i.test(item.thumb) ? (
    <img loading="lazy" referrerPolicy="no-referrer" src={item.thumb} alt="" />
  ) : (
    <div className="tile">
      <Film />
    </div>
  );
}
export function Details({
  job,
  queue,
  total,
}: {
  job?: number;
  queue?: number;
  total: number;
}) {
  const [offset, turn] = useState(0);
  const [checking, check] = useState("");
  const [checks, record] = useState<Record<string, string>>({});
  const [retry, chooseRetry] = useState("");
  const [retrying, lockRetry] = useState(false);
  async function checkPost(post: string) {
    check(post);
    try {
      const result = await api<{ matches: boolean; issue: string | null }>("checkPost", {
        queue,
        post,
      });
      record((prev) => ({
        ...prev,
        [post]: result.matches
          ? "Đọc được bài và khớp dữ liệu đã quét. Chưa xóa."
          : (result.issue ?? "[DOTO-POST-REVIEW] Cần đối chiếu lại bài."),
      }));
    } catch (error) {
      record((prev) => ({ ...prev, [post]: String(error) }));
    } finally {
      check("");
    }
  }
  const q = useQuery({
    queryKey: ["detail", job, queue, offset],
    queryFn: () => api<Row[]>("detail", { job, queue, offset }),
  });
  async function retryChanged(post: string) {
    lockRetry(true);
    try {
      await api("retryChangedPost", { queue, post, postConsent: true });
      chooseRetry("");
      record((prev) => ({ ...prev, [post]: "Đã đưa bài vào hàng đợi." }));
      void q.refetch();
    } catch (error) {
      record((prev) => ({ ...prev, [post]: String(error) }));
    } finally {
      lockRetry(false);
    }
  }
  return (
    <>
      {q.error && <p>{String(q.error)}</p>}
      <div className="details">
        {q.data?.map((r) => (
          <div className="line" key={r.post}>
            <div>
              <strong>
                #{r.position} · {r.title || vn[String(r.kind)]}
              </strong>
              <small>
                Post ID {r.post} · {r.video || r.live || r.reel || "—"}
              </small>
              <small>{r.error && errorText(r.error, "DOTO-LEGACY")}</small>
              {queue && (r.status === "Failed" || r.status === "Skipped") && (
                <div>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={!!checking}
                    onClick={() => checkPost(String(r.post))}
                  >
                    {checking === r.post
                      ? "Đang đọc…"
                      : "Kiểm tra bài (chỉ đọc)"}
                  </Button>
                </div>
              )}
              {!!r.can_retry_changed && !!queue && (retry === r.post ? (
                <div className="stack">
                  <small>Xóa cả bài viết có Post ID này, kể cả khi thông tin đã thay đổi.</small>
                  <div className="row wrap">
                    <Button size="sm" variant="outline" disabled={retrying} onClick={() => chooseRetry("")}>Hủy</Button>
                    <Button size="sm" variant="destructive" disabled={retrying} onClick={() => void retryChanged(String(r.post))}>Xác nhận xóa bài này</Button>
                  </div>
                </div>
              ) : (
                <Button size="sm" variant="outline" disabled={retrying} onClick={() => chooseRetry(String(r.post))}>Xóa dù bài đã thay đổi</Button>
              ))}
              {checks[String(r.post)] && <small role="status">{checks[String(r.post)]}</small>}
            </div>
            <Badge value={String(r.status)} />
          </div>
        ))}
      </div>
      <Pager offset={offset} total={total} change={turn} />
    </>
  );
}
function Approval({ plan: p, close }: { plan: Plan; close: () => void }) {
  const [post, agree] = useState(false),
    [error, fail] = useState(""),
    [pending, lock] = useState(false);
  const cancel = () => {
    if (!pending)
      api("discard", { job: p.job })
        .then(close)
        .catch((e) => fail(String(e)));
  };
  async function confirm() {
    if (pending) return;
    lock(true);
    try {
      await api("confirm", {
        job: p.job,
        total: p.total,
        page: p.page,
        scan: p.scan,
        post,
        acceptChanged: true,
      });
      set({ tab: 5, selected: [], filter: blank });
      close();
    } catch (e) {
      fail(String(e));
      lock(false);
    }
  }
  return (
    <Modal title={"Xóa " + fmt(p.total) + " bài chứa video?"} close={cancel}>
      <p>
        <strong>
          {p.name} · {p.page}
        </strong>{" "}
        · Quét #{p.scan} lúc {date(p.created)}
        <br />
        {p.start ? `${p.filters.outside ? "Ngoài" : "Trong"} kỳ ${p.start} → ${p.end}` : "Toàn thời gian"} ·{" "}
        {p.filters.query || "Mọi từ khóa"} · {vn[p.filters.kind] || "Mọi loại"}
      </p>
      <div className="warning">
        {!p.selected && (
          <b>Không tích chọn. Toàn bộ bài hợp lệ trong bộ lọc sẽ bị xóa. </b>
        )}
        {p.partial && <b>Dữ liệu quét một phần. </b>}Thao tác DELETE PagePost có
        thể không khôi phục được. Meta chỉ cho phép một số ứng dụng xóa bài.
      </div>
      <small>
        {p.sizes.length} hàng đợi · {p.sizes.slice(0, 12).join(" + ")}
        {p.sizes.length > 12 ? " …" : ""} bài
      </small>
      <Details job={p.job} total={p.total} />
      <label className="check">
        <input
          type="checkbox"
          checked={post}
          onChange={(e) => agree(e.target.checked)}
        />
        Tôi đồng ý xóa cả bài viết và tương tác theo các Post ID trong kế hoạch này, kể cả khi thông tin bài thay đổi.
      </label>
      {error && <p className="warning">{error}</p>}
      <div className="row end">
        <Button disabled={pending} variant="outline" onClick={cancel}>
          Hủy
        </Button>
        <Button
          variant="destructive"
          disabled={pending || !post}
          onClick={confirm}
        >
          <Trash2 />
          Xóa {p.total} bài viết
        </Button>
      </div>
    </Modal>
  );
}
const columns = [
  { accessorKey: "post" },
  { accessorKey: "title" },
  { accessorKey: "kind" },
  { accessorKey: "published" },
];
const empty: Item[] = [];
function Results({ scan, d }: { scan: Scan; d: Dashboard }) {
  const { filter: f, selected } = useUI(),
    [offset, turn] = useState(0),
    [top, scroll] = useState(0),
    [plan, preview] = useState<Plan>(),
    [item, view] = useState<Item>(),
    [partial, consent] = useState(false),
    [busy, lock] = useState(false);
  const ref = useRef<HTMLDivElement>(null),
    last = useRef(-1);
  const args = {
    ...f,
    selected,
    scan: scan.id,
    offset,
    partial: partial && scan.status !== "Completed",
  };
  const q = useQuery({
    queryKey: ["list", args, scan.found, scan.status, d.summary.total],
    queryFn: () => api<Result>("list", args),
  });
  const data = q.data?.items ?? empty;
  const table = useTable({
    features: {},
    columns,
    data,
    getRowId: (r: Item) => r.post,
  });
  const all = table.getRowModel().rows;
  const selectedSet = useMemo(() => new Set(selected), [selected]);
  const count = targets(selected, q.data?.summary.eligible || 0),
    hidden = selected.length - (q.data?.summary.visible || 0);
  function filter(patch: Partial<Filter>) {
    turn(0);
    set({ filter: { ...f, ...patch } });
  }
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = 0;
    scroll(0);
    last.current = -1;
  }, [offset, f]);
  async function prepare() {
    lock(true);
    try {
      preview(await api<Plan>("prepare", args));
    } catch (e) {
      message(e);
    } finally {
      lock(false);
    }
  }
  async function selectAll() {
    const scope = useUI.getState();
    try {
      const ids = await api<string[]>("ids", args);
      const current = useUI.getState();
      if (current.scan === scope.scan && current.tab === scope.tab && current.filter === scope.filter) {
        set({ selected: pick(current.selected, ids, true) });
      }
    } catch (error) {
      message(error);
    }
  }
  const open = (post: string) => {
    if (!localWeb)
      return api("open", { page: scan.page_id, post }).catch(message);
    const [page, id] = post.split("_");
    if (page === scan.page_id && /^\d+_\d+$/.test(post))
      window.open(
        `https://www.facebook.com/${page}/posts/${id}`,
        "_blank",
        "noopener,noreferrer",
      );
  };
  const start = Math.max(0, Math.floor(top / 74) - 3);
  const partialScan = scan.status !== "Completed";
  return (
    <section className="card stack">
      {!!scan.outside_saved && (
        <div className="row wrap">
          <div className="tabs">
            {[false, true].map((outside) => (
              <button
                key={String(outside)}
                className={!!f.outside === outside ? "chosen" : ""}
                onClick={() => {
                  turn(0);
                  set({ filter: { ...blank, outside }, selected: [] });
                }}
              >
                {outside ? "Ngoài kỳ" : "Trong kỳ"} ·{" "}
                {fmt(outside ? scan.outside_saved : scan.found)}
              </button>
            ))}
          </div>
          <small>
            {scan.start} → {scan.end} · UTC+7
          </small>
        </div>
      )}
      {f.outside && (
        <small>
          Phạm vi gồm các bài trước ngày bắt đầu hoặc sau ngày kết thúc mà lần quét này đã lưu.
        </small>
      )}
      <div className="row wrap">
        <input
          className="search"
          placeholder="Tìm tiêu đề, mô tả hoặc ID"
          value={f.query}
          onChange={(e) => filter({ query: e.target.value })}
        />
        <select
          value={f.kind}
          onChange={(e) => filter({ kind: e.target.value })}
        >
          <option value="">Mọi loại</option>
          {["Video", "Reel", "LiveEnded", "Post", "Live"].map((k) => (
            <option key={k} value={k}>
              {vn[k]}
            </option>
          ))}
        </select>
        <label className="check">
          <input
            type="checkbox"
            checked={f.eligible}
            onChange={(e) => filter({ eligible: e.target.checked })}
          />
          Đủ điều kiện
        </label>
        <Button
          variant="outline"
          onClick={() => exportData("videos", "csv", args)}
        >
          <Download />
          CSV
        </Button>
      </div>
      <div className="row wrap">
        <Button size="sm" variant="outline" disabled={!q.data?.summary.eligible} onClick={() => void selectAll()}>
          Chọn tất cả hợp lệ
        </Button>
        <Button size="sm" variant="ghost" disabled={!selected.length} onClick={() => filter({ only: !f.only })}>
          {f.only ? "Hiện tất cả" : "Đã chọn (" + fmt(selected.length) + ")"}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => {
            set({ selected: [] });
            filter({ only: false });
          }}
        >
          Bỏ chọn
        </Button>
        <small>
          {fmt(q.data?.summary.total)} kết quả · {fmt(q.data?.summary.eligible)}{" "}
          hợp lệ
        </small>
      </div>
      {q.data && hidden > 0 && (
        <div className="warning">
          {hidden} mục đã chọn đang bị ẩn.{" "}
          <button onClick={() => filter({ ...blank, outside: f.outside, only: true })}>
            Xem toàn bộ lựa chọn
          </button>
        </div>
      )}
      {q.error && <p className="warning">{String(q.error)}</p>}
      <div className="videohead">
        {[
          ["title", "Video / Bài viết"],
          ["kind", "Loại"],
          ["published", "Ngày đăng"],
          ["post", "Post ID"],
        ].map(([k, v]) => (
          <button
            key={k}
            onClick={() =>
              filter({ sort: k, asc: k === f.sort ? !f.asc : false })
            }
          >
            {v}
            <ArrowUpDown size={13} />
          </button>
        ))}
      </div>
      <div
        className="viewport"
        ref={ref}
        onScroll={(e) => scroll(e.currentTarget.scrollTop)}
      >
        {!q.data ? (
          <div className="skeleton" />
        ) : !data.length ? (
          <Empty>Không có bài phù hợp</Empty>
        ) : (
          <div style={{ height: all.length * 74, position: "relative" }}>
            {all.slice(start, start + 36).map((row, index) => {
              const v = row.original as Item,
                i = index + start;
              return (
                <div key={v.post} className="videorow" style={{ top: i * 74 }}>
                  <input
                    type="checkbox"
                    aria-label={"Chọn " + v.post}
                    disabled={!v.ok}
                    checked={selectedSet.has(v.post)}
                    onChange={(e) => {
                      const j =
                        (e.nativeEvent as MouseEvent).shiftKey &&
                        last.current >= 0
                          ? last.current
                          : i;
                      set({
                        selected: pick(
                          selected,
                          data
                            .slice(Math.min(j, i), Math.max(j, i) + 1)
                            .filter((x) => x.ok)
                            .map((x) => x.post),
                          e.target.checked,
                        ),
                      });
                      last.current = i;
                    }}
                  />
                  <button className="media" onClick={() => view(v)}>
                    <Thumb item={v} />
                    <div>
                      <strong>{v.title || "Không có tiêu đề"}</strong>
                      <small>{v.description || scan.name}</small>
                    </div>
                  </button>
                  <div>
                    <b>{vn[v.kind]}</b>
                    <small>{v.video || v.reel || v.live || "—"}</small>
                  </div>
                  <small>{date(v.published)}</small>
                  <div>
                    <small>{v.post}</small>
                    <span
                      title={String(v.reason || "")}
                      className={v.ok ? "good" : "muted"}
                    >
                      {v.ok
                        ? v.reason === "Ngoài khoảng ngày đã chọn" ? "Xác minh khi chạy" : "Có thể yêu cầu xóa bài"
                        : v.reason || "Đã xử lý / đang chờ"}
                    </span>
                  </div>
                  <Button
                    size="icon"
                    variant="ghost"
                    title="Mở Facebook"
                    onClick={() => open(v.post)}
                  >
                    <ExternalLink />
                  </Button>
                </div>
              );
            })}
          </div>
        )}
      </div>
      {partialScan && (
        <label className="check">
          <input
            type="checkbox"
            checked={partial}
            onChange={(e) => consent(e.target.checked)}
          />
          Tôi xác nhận chỉ xử lý dữ liệu quét một phần đã nhận.
        </label>
      )}
      <div className="row between wrap">
        <Pager
          offset={offset}
          step={250}
          total={q.data?.summary.total || 0}
          change={turn}
        />
        <Button
          disabled={!count || !q.data || busy || d.busy || hidden > 0 || (partialScan && !partial)}
          variant="destructive"
          onClick={prepare}
        >
          <Trash2 />
          {selected.length
            ? "Xóa " + fmt(count) + " bài đã chọn"
            : `Xóa toàn bộ ${fmt(count)} bài ${f.outside ? "ngoài kỳ theo bộ lọc" : "trong phạm vi hiện tại"}`}
        </Button>
      </div>
      {plan && <Approval plan={plan} close={() => preview(undefined)} />}
      {item && (
        <Modal
          title={item.title || "Xem bài viết"}
          close={() => view(undefined)}
        >
          <Thumb item={item} />
          <p>{item.description}</p>
          <small>
            {scan.name} · {date(item.published)} · {vn[item.kind]}
            <br />
            Post ID {item.post} · Video ID {item.video || "—"} · Reel ID{" "}
            {item.reel || "—"} · Live ID {item.live || "—"}
            <br />
            Thời lượng {item.duration ?? "—"} · Lượt xem {item.views ?? "—"} ·{" "}
            {item.reason || "Chỉ yêu cầu xóa bài"}
          </small>
          <Button onClick={() => open(item.post)}>
            Mở trên Facebook <ExternalLink />
          </Button>
        </Modal>
      )}
    </section>
  );
}
export function Videos({ d }: { d: Dashboard }) {
  const id = useUI((a) => a.scan);
  const recent = d.scans.find((x) => x.id === id);
  const past = useQuery({
    queryKey: ["scanInfo", id],
    enabled: !!id && !recent,
    queryFn: () => api<Scan>("scanInfo", { scan: id }),
  });
  const a = id ? (recent ?? past.data) : d.scans[0];
  if (past.error) return <p className="warning">{String(past.error)}</p>;
  if (past.isLoading) return <div className="skeleton" />;
  if (!a)
    return (
      <section className="card">
        <Empty>
          Chưa có dữ liệu
          <Button onClick={() => set({ tab: 3 })}>Quét video</Button>
        </Empty>
      </section>
    );
  return (
    <>
      <div className="row between">
        <select
          value={a.id}
          onChange={(e) =>
            openScan(d.scans.find((x) => x.id === +e.target.value) ?? a)
          }
        >
          {!recent && id > 0 && (
            <option value={id}>
              #{id} · {a.name}
            </option>
          )}
          {d.scans.map((v) => (
            <option key={v.id} value={v.id}>
              #{v.id} · {v.name} · {date(v.created)}
            </option>
          ))}
        </select>
        <Badge value={a.status} />
      </div>
      <small>
        Meta v27.0 · Chỉ xóa bài chứa video khi được cấp quyền. Kết quả giới hạn
        trong các bài API trả về.
      </small>
      <Results key={a.id + "-" + a.status} scan={a} d={d} />
    </>
  );
}
