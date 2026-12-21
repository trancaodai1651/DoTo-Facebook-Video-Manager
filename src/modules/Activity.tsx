import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowDown,
  ArrowUp,
  Download,
  FileSpreadsheet,
  Pause,
  Play,
  Square,
  RotateCw,
} from "lucide-react";
import {
  api,
  blank,
  date,
  errorText,
  exportData,
  fmt,
  message,
  openScan,
  set,
  vn,
  type Dashboard,
  type Queue,
  type Row,
} from "../lib";
import { Button } from "../components/ui/button";
import { Badge, Clock, Empty, Modal, Pager } from "../components/common";
import { Details } from "./Videos";
const titles: Record<string, string> = {
  id: "ID",
  page_id: "Page ID",
  page_name: "Fanpage",
  name: "Fanpage",
  scan: "Quét",
  start: "Từ",
  end: "Đến",
  created: "Tạo lúc",
  finished: "Kết thúc",
  found: "Tìm thấy",
  eligible: "Dự kiến",
  unsupported: "Không hỗ trợ",
  duplicates: "Trùng",
  outside: "Ngoài kỳ",
  estimated: "Số hàng",
  status: "Trạng thái",
  calls: "Yêu cầu",
  pages_read: "Trang",
  error: "Lỗi",
  confirmed: "Xác nhận",
  operation: "Thao tác",
  filters: "Bộ lọc",
  partial: "Một phần",
  total: "Yêu cầu",
  queues: "Số hàng",
  success: "Đã xóa bài",
  failed: "Lỗi",
  skipped: "Bỏ qua",
  review: "Cần kiểm tra",
  pending: "Còn lại",
  event: "Sự kiện",
  detail: "Chi tiết",
};
import { Monitor } from "./Quota";
export function Activity({ d, mode }: { d: Dashboard; mode: string }) {
  const [offset, turn] = useState(0),
    [selected, choose] = useState<Queue>(),
    [confirm, ask] = useState<{ action: string; q: Queue }>();
  const q = useQuery({
    queryKey: ["activity", mode, offset],
    queryFn: () => api<Row[]>(mode, { offset }),
  });
  const rows = q.data || [],
    a = d.summary;
  function control(q: Queue, action: string) {
    api("control", { queue: q.id, action })
      .then(() => ask(undefined))
      .catch((e) => {
        ask(undefined);
        message(e);
      });
  }
  const keys = Object.keys(rows[0] || {});
  const browse = (r: Row) => {
    const found = d.scans.find((s) => s.id === r.id);
    if (found) openScan(found);
    else set({ scan: Number(r.id), tab: 4, selected: [], filter: blank });
  };
  return (
    <>
      {mode === "queues" && <Monitor d={d} />}
      {mode === "queues" && (
        <section className="card">
          <div className="row between">
            <h2>Tiến độ xử lý bài viết</h2>
            <Badge value={d.busy ? "Running" : "Paused"} />
          </div>
          <progress max={a.total || 1} value={a.total - a.pending} />
          <div className="row between">
            <small>
              {fmt(a.success)} đã xóa · {fmt(a.failed)} lỗi · {fmt(a.review)}{" "}
              cần kiểm tra · {fmt(a.pending)} đang chờ
            </small>
          </div>
        </section>
      )}
      {mode === "history" && (
        <div className="row">
          <Button variant="outline" onClick={() => set({ tab: 7 })}>
            Lịch sử xóa bài
          </Button>
          <small>Mỗi lần quét chỉ phản ánh dữ liệu Meta trả về.</small>
        </div>
      )}
      {mode === "jobs" && (
        <section className="card stack">
          <h2>Xuất báo cáo</h2>
          {[
            ["scans", "Lịch sử quét"],
            ["jobs", "Kết quả xóa bài"],
            ["items", "Chi tiết từng bài"],
          ].map(([k, l]) => (
            <div className="row between" key={k}>
              <span className="row">
                <FileSpreadsheet size={18} />
                {l}
              </span>
              <div className="row">
                {["csv", "xlsx", "json"].map((f) => (
                  <Button
                    size="sm"
                    variant="outline"
                    key={f}
                    onClick={() => exportData(k, f)}
                  >
                    <Download />
                    {f.toUpperCase()}
                  </Button>
                ))}
              </div>
            </div>
          ))}
          <small>
            Thư mục Downloads / DoTo Reports · CSV UTF-8 BOM · Thời gian trong
            tệp xuất dùng Unix giây.
          </small>
        </section>
      )}
      {q.isLoading ? (
        <div className="skeleton" />
      ) : q.error ? (
        <p className="warning">{String(q.error)}</p>
      ) : !rows.length ? (
        <section className="card">
          <Empty>Chưa có dữ liệu</Empty>
        </section>
      ) : mode === "queues" ? (
        (rows as Queue[]).map((v) => {
          const waitingToken = v.status === "WaitingToken";
          const active = [
            "Pending",
            "Running",
            "WaitingRateLimit",
            "WaitingNetwork",
          ].includes(v.status);
          return (
            <section className="card stack" key={v.id}>
              <div className="row between">
                <div>
                  <strong>
                    {v.name} · Hàng {String(v.position).padStart(3, "0")}
                  </strong>
                  <small>
                    Job #{v.job} · Queue #{v.id} · {fmt(v.total)} bài
                  </small>
                </div>
                <Badge value={v.status} />
              </div>
              <progress max={v.total} value={v.total - v.pending} />
              <div className="row between">
                <small>
                  {v.success} đã xóa · {v.failed} lỗi · {v.skipped} bỏ qua ·{" "}
                  {v.review} cần kiểm tra · {v.pending} chờ
                </small>
                {!waitingToken && !!v.pending && !!v.due && (
                  <small>
                    Nghỉ <Clock end={v.due} />
                  </small>
                )}
              </div>
              {!!v.error && <div className="warning">{errorText(v.error, "DOTO-LEGACY")}</div>}
              <div className="row wrap">
                <Button size="sm" variant="outline" onClick={() => choose(v)}>
                  Chi tiết
                </Button>
                {waitingToken && (
                  <Button size="sm" onClick={() => set({ tab: 1 })}>
                    Thay Token trong Tài khoản
                  </Button>
                )}
                {(active || waitingToken) && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => control(v, "pause")}
                  >
                    <Pause />
                    Tạm dừng
                  </Button>
                )}
                {!active &&
                  !waitingToken &&
                  !!v.pending &&
                  (v.status !== "NeedsReview" || !v.review) && (
                    <>
                      <Button
                        size="sm"
                        disabled={d.busy}
                        onClick={() => control(v, "resume")}
                      >
                        <Play />
                        Tiếp tục
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={d.busy}
                        onClick={() => control(v, "all")}
                      >
                        Tiếp tục cả đợt
                      </Button>
                    </>
                  )}
                {(v.failed > 0 || v.review > 0) && (
                  <Button
                    size="sm"
                    disabled={d.busy}
                    variant="outline"
                    onClick={() => ask({ q: v, action: "retry" })}
                  >
                    <RotateCw />
                    Kiểm tra và thử lại
                  </Button>
                )}
                {(active || waitingToken) && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => control(v, "stop")}
                  >
                    <Square />
                    Dừng toàn bộ
                  </Button>
                )}
                {!!v.pending && (
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => ask({ q: v, action: "cancel" })}
                  >
                    Hủy hàng
                  </Button>
                )}
                {!v.started && !!v.pending && (
                  <>
                    <Button
                      variant="ghost"
                      size="icon"
                      title="Đưa lên"
                      disabled={v.position === 1}
                      onClick={() => control(v, "up")}
                    >
                      <ArrowUp />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      title="Đưa xuống"
                      onClick={() => control(v, "down")}
                    >
                      <ArrowDown />
                    </Button>
                  </>
                )}
              </div>
            </section>
          );
        })
      ) : (
        <section className="card overflow-auto">
          <table>
            <thead>
              <tr>
                {keys.map((k) => (
                  <th key={k}>{titles[k] || k}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id}>
                  {keys.map((k) => (
                    <td key={k}>
                      {mode === "history" && k === "id" ? (
                        <button className="link" onClick={() => browse(r)}>
                          #{r.id}
                        </button>
                      ) : k === "status" ? (
                        <Badge value={String(r[k])} />
                      ) : ["created", "finished", "confirmed"].includes(k) ? (
                        date(r[k])
                      ) : (
                        vn[String(r[k])] || r[k] || String(r[k] ?? "—")
                      )}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      {(!!offset || rows.length >= 100) && (
        <Pager
          total={offset + rows.length + Number(rows.length === 100)}
          offset={offset}
          change={turn}
        />
      )}
      {selected && (
        <Modal
          title={"Chi tiết hàng #" + selected.id}
          close={() => choose(undefined)}
        >
          <Details queue={selected.id} total={selected.total} />
        </Modal>
      )}
      {confirm && (
        <Modal
          title={
            confirm.action === "retry"
              ? "Kiểm tra trước khi thử lại"
              : "Hủy hàng đợi?"
          }
          close={() => ask(undefined)}
        >
          <p>
            {confirm.action === "retry"
              ? "Thao tác này sẽ chạy lại hàng đợi và có thể xóa cả bài viết, kể cả các bài đang chờ. Chỉ xác nhận sau khi đã đối chiếu các mục chưa rõ trên Facebook. Để thử đọc một bài, chọn Chi tiết → Kiểm tra bài."
              : "Bỏ qua các bài chưa gửi. Yêu cầu đã gửi có thể vẫn hoàn tất."}
          </p>
          <Button
            variant="destructive"
            onClick={() => control(confirm.q, confirm.action)}
          >
            Xác nhận
          </Button>
        </Modal>
      )}
    </>
  );
}
