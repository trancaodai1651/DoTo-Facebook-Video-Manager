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
import { api, message, set, useUI, type Dashboard } from "./lib";
import { Quota } from "./modules/Quota";
import { Gauge } from "lucide-react";
import { Home, Accounts, Pages, Scanner, Settings } from "./modules/Workspace";
import { Videos } from "./modules/Videos";
import { Activity } from "./modules/Activity";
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
function App() {
  const { tab, toast } = useUI(),
    [mini, toggle] = useState(false);
  const {
    data: d,
    error,
    refetch,
  } = useQuery({
    queryKey: ["dashboard"],
    queryFn: () => api<Dashboard>("dashboard"),
  });
  useEffect(() => {
    const unsub = listen("changed", () => void client.invalidateQueries());
    return () => {
      void unsub.then((fn) => fn()).catch(message);
    };
  }, []);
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
          <small>DoTo Company · 1.1.1</small>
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
            <small>
              <i className={d?.busy ? "dot on" : "dot"} />
              {d?.busy ? "Đang xử lý" : "Sẵn sàng"}
            </small>
            <span className="tag">Graph API v27.0</span>
          </div>
        </header>
        <article>
          {error ? (
            <section className="card">
              <p>{String(error)}</p>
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
