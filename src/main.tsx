import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  QueryClient,
  QueryClientProvider,
  useQuery,
} from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import {
  Activity as Pulse,
  ChartNoAxesCombined,
  ChevronLeft,
  ChevronRight,
  Flag,
  History,
  LayoutDashboard,
  ListVideo,
  PanelsTopLeft,
  Play,
  ScanLine,
  Settings2,
  Users,
  Workflow,
  X,
} from "lucide-react";
import {
  api,
  hostedWeb,
  localWeb,
  message,
  set,
  useUI,
  type Dashboard,
} from "./lib";
import { Quota } from "./modules/Quota";
import { Gauge } from "lucide-react";
import { Home, Accounts, Pages, Scanner, Settings } from "./modules/Workspace";
import { Videos } from "./modules/Videos";
import { Activity } from "./modules/Activity";
import { AccessScreen, type Access } from "./modules/Access";
import { Button } from "./components/ui/button";
import "./style.css";
const nav = [
  ["Tổng quan", LayoutDashboard],
  ["Tài khoản", Users],
  ["Fanpage", Flag],
  ["Quét video", ScanLine],
  ["Danh sách video", ListVideo],
  ["Hàng đợi", Workflow],
  ["Lịch sử", History],
  ["Báo cáo", ChartNoAxesCombined],
  ["Nhật ký", Pulse],
  ["Cài đặt", Settings2],
  ["Hạn mức Meta API", Gauge],
] as const;
const client = new QueryClient({
  defaultOptions: {
    queries: { retry: false, refetchOnWindowFocus: false, gcTime: 20000 },
  },
});
const updateQueryKey = ["desktop-update"] as const;
const accessQueryKey = ["desktop-session"] as const;
async function logout() {
  const result = await api<Access>("accessLogout");
  client.removeQueries({ predicate: (query) => query.queryKey[0] !== accessQueryKey[0] && query.queryKey[0] !== updateQueryKey[0] });
  client.setQueryData(accessQueryKey, result);
  set({ tab: 0, scan: 0, page: "", selected: [], toast: "" });
}
const refreshWorkspace = () =>
  void client.invalidateQueries({
    predicate: (query) => query.queryKey[0] !== updateQueryKey[0],
  });
function App() {
  const { tab, toast } = useUI(),
    [mini, toggle] = useState(false);
  const [updating, setUpdating] = useState(false);
  const session = useQuery({
    queryKey: accessQueryKey,
    queryFn: () => api<Access | null>("accessStatus"),
    enabled: !localWeb,
    refetchInterval: 15_000,
  });
  const showWorkspace = localWeb || session.data === null || session.data?.status === "active";
  const {
    data: d,
    error,
    refetch,
  } = useQuery({
    queryKey: ["dashboard"],
    queryFn: () => api<Dashboard>("dashboard"),
    enabled: showWorkspace,
  });
  const { data: update } = useQuery({
    queryKey: updateQueryKey,
    queryFn: () => api<{ tag: string; version: string; automatic?: boolean } | null>("checkUpdate"),
    enabled: !localWeb && (session.data ? true : !!d && !d.diagnostic),
    staleTime: 60 * 60_000,
    refetchInterval: 60 * 60_000,
  });
  async function handleUpdate(action: "installUpdate" | "openUpdate" | "skipUpdate") {
    if (!update || updating) return;
    setUpdating(true);
    try {
      await api(action, { tag: update.tag });
      if (action === "skipUpdate") {
        await client.cancelQueries({ queryKey: updateQueryKey });
        client.setQueryData(updateQueryKey, null);
      }
    } catch (error) {
      message(error);
    } finally {
      setUpdating(false);
    }
  }
  async function openPages() {
    try {
      const pair = await api<{ url: string }>("pair");
      location.assign(pair.url);
    } catch (error) {
      message(error);
    }
  }

  async function downloadProfile() {
    try {
      const profile = await api("profileExport");
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(profile, null, 2)], {
          type: "application/json",
        }),
      );
      const link = document.createElement("a");
      link.href = url;
      link.download = "doto-profile.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (error) {
      message(error);
    }
  }
  async function importProfile(file?: File) {
    if (!file) return;
    try {
      if (file.size > 5 * 1024 * 1024) throw new Error("Hồ sơ vượt quá 5 MB.");
      const result = await api<{ imported: number }>(
        "profileImport",
        JSON.parse(await file.text()),
      );
      refreshWorkspace();
      message(`Đã nhập ${result.imported} kênh mới. Kết nối lại để cấp Token.`);
    } catch (error) {
      message(error);
    }
  }
  useEffect(() => {
    if (localWeb) {
      window.addEventListener("doto-change", refreshWorkspace);
      const timer = d
        ? setInterval(refreshWorkspace, d.busy ? 1500 : 15000)
        : undefined;
      return () => {
        window.removeEventListener("doto-change", refreshWorkspace);
        clearInterval(timer);
      };
    }
    const unsub = listen("changed", refreshWorkspace);
    return () => {
      void unsub.then((fn) => fn()).catch(message);
    };
  }, [!!d, d?.busy]);
  useEffect(() => {
    if (d?.diagnostic && document.querySelector(".hero")) void api("ready");
  }, [d?.diagnostic]);
  useEffect(() => {
    document.documentElement.dataset.theme = d?.config.theme || "system";
  }, [d?.config.theme]);
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) return;
      if (e.ctrlKey && e.key === "b") {
        e.preventDefault();
        toggle((x) => !x);
      }
      if (e.ctrlKey && e.key === "k") {
        e.preventDefault();
        document.querySelector<HTMLInputElement>(".search")?.focus();
      }
      if (e.altKey && /^[0-9]$/.test(e.key)) {
        e.preventDefault();
        set({ tab: (Number(e.key) + 9) % 10 });
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);
  if (!showWorkspace) {
    return (
      <AccessScreen
        session={session.data}
        failed={!!session.error}
        retry={() => void session.refetch()}
        logout={logout}
        signedIn={(result) => {
          client.setQueryData(accessQueryKey, result);
          refreshWorkspace();
        }}
        update={(update || toast) && (
          <>
            {update && <div className="row wrap">
              <strong>DoTo {update.version}</strong>
              <Button size="sm" disabled={updating} onClick={() => void handleUpdate(update.automatic ? "installUpdate" : "openUpdate")}>
                {updating ? "Đang xử lý…" : "Cập nhật"}
              </Button>
              <Button className="access-secondary" size="sm" variant="outline" disabled={updating} onClick={() => void handleUpdate("skipUpdate")}>
                Bỏ qua phiên bản này
              </Button>
            </div>}
            {toast && <p role="status">{toast}</p>}
          </>
        )}
      />
    );
  }
  return (
    <div className={"shell " + (mini ? "mini" : "")}>
      <aside>
        <div className="brand">
          <div className="logo">
            <Play fill="white" size={19} />
          </div>
          <div>
            <b>DoTo</b>
            <small>Facebook Video Manager</small>
          </div>
        </div>
        {nav.map(([label, Icon], i) => (
          <button
            title={label + " · Alt+" + ((i + 1) % 10)}
            className={"nav " + (tab === i ? "active" : "")}
            key={label}
            onClick={() => set({ tab: i })}
          >
            <Icon size={19} />
            <span>{label}</span>
            {i === 5 && !!d?.summary.pending && <b>{d.summary.pending}</b>}
          </button>
        ))}
        <div className="foot">
          <PanelsTopLeft size={18} />
          <small>DoTo Company · 1.1.5</small>
        </div>
      </aside>
      <main>
        <header>
          <div className="row">
            <Button
              variant="ghost"
              size="icon"
              title="Thu gọn · Ctrl+B"
              onClick={() => toggle(!mini)}
            >
              {mini ? <ChevronRight /> : <ChevronLeft />}
            </Button>
            <h1>{nav[tab][0]}</h1>
          </div>
          <div className="row">
            {session.data?.username && (
              <Button variant="outline" size="sm" title={session.data.username} onClick={() => void logout().catch(message)}>
                Đăng xuất
              </Button>
            )}
            {localWeb && (
              <Button
                variant="outline"
                size="sm"
                disabled={d?.busy}
                onClick={() =>
                  api("disconnect")
                    .then(() => {
                      document.body.textContent =
                        "Đã ngắt phiên web. Tải lại trang để kết nối.";
                    })
                    .catch(message)
                }
              >
                Ngắt phiên web
              </Button>
            )}
            <small>
              <i className={d?.busy ? "dot on" : "dot"} />
              {d?.busy ? "Đang xử lý" : "Sẵn sàng"}
            </small>
            <span className="tag">Graph API v27.0</span>
          </div>
        </header>
        <article>
          {update && (
            <section
              className="card row between wrap"
              aria-label="Cập nhật DoTo"
            >
              <div>
                <strong role="status">Đã có DoTo {update.version}</strong>
                <small>
                  {update.automatic
                    ? (updating ? "Đang xử lý cập nhật…" : "Tải và tự cài bản cập nhật đã ký.")
                    : "Mở GitHub Releases để tải bộ cài cho máy của bạn."}
                </small>
              </div>
              <div className="row wrap">
                <Button
                  size="sm"
                  variant="outline"
                  disabled={updating}
                  onClick={() => void handleUpdate("skipUpdate")}
                >
                  Bỏ qua phiên bản này
                </Button>
                <Button
                  size="sm"
                  disabled={updating || (update.automatic && d?.busy)}
                  onClick={() => void handleUpdate(update.automatic ? "installUpdate" : "openUpdate")}
                >
                  Cập nhật
                </Button>
              </div>
            </section>
          )}
          {localWeb && d && (
            <section className="card stack">
              <div className="row wrap">
                <Button size="sm" variant="outline" onClick={downloadProfile}>
                  Tải hồ sơ kênh
                </Button>
                <label className="check">
                  Mở hồ sơ
                  <input
                    type="file"
                    aria-label="Mở hồ sơ"
                    accept=".json,application/json"
                    disabled={d.busy}
                    onChange={(e) => {
                      const file = e.target.files?.[0];
                      e.target.value = "";
                      void importProfile(file);
                    }}
                  />
                </label>
                {!hostedWeb && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={d.busy}
                    onClick={openPages}
                  >
                    Mở GitHub Pages
                  </Button>
                )}
              </div>
              <small>
                Tải hồ sơ để giữ danh sách kênh trước khi tải lại trang. Sau khi
                mở hồ sơ, kết nối lại Token cho các kênh cần dùng.
              </small>
            </section>
          )}
          {error ? (
            <section className="card">
              <p>{String(error)}</p>
              {hostedWeb && (
                <p>
                  Trên Windows, mở DoTo Web rồi chọn Mở GitHub Pages để kết nối
                  với máy chủ trên máy bạn. Cấp quyền truy cập mạng cục bộ nếu
                  trình duyệt hỏi.
                </p>
              )}
              {hostedWeb && (
                <p>
                  <a href="https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/releases/latest">
                    Tải DoTo Web
                  </a>{" "}
                  · <a href="http://127.0.0.1:14731/">Mở DoTo Web trên máy</a>
                </p>
              )}
              <Button onClick={() => refetch()}>Thử lại</Button>
            </section>
          ) : !d ? (
            <div className="skeleton" />
          ) : tab === 0 ? (
            <Home d={d} />
          ) : tab === 1 ? (
            <Accounts d={d} />
          ) : tab === 2 ? (
            <Pages d={d} />
          ) : tab === 3 ? (
            <Scanner d={d} />
          ) : tab === 4 ? (
            <Videos d={d} />
          ) : tab === 10 ? (
            <Quota d={d} />
          ) : tab === 9 ? (
            <Settings d={d} />
          ) : (
            <Activity
              key={tab}
              d={d}
              mode={["queues", "history", "jobs", "logs"][tab - 5]}
            />
          )}
        </article>
      </main>
      {toast && (
        <button
          className="toast"
          role="status"
          onClick={() => set({ toast: "" })}
        >
          {toast}
          <X size={16} />
        </button>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  <QueryClientProvider client={client}>
    <App />
  </QueryClientProvider>,
);
