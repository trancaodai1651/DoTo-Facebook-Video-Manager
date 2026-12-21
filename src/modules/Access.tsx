import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { ArrowRight, CircleAlert, Eye, EyeOff, Film, KeyRound, LoaderCircle, LockKeyhole, Play, UserRound } from "lucide-react";
import { api } from "../lib";
import { Button } from "../components/ui/button";
import "./access.css";

export type Access = {
  status: "signed_out" | "active" | "offline" | "suspended" | "blocked";
  username: string | null;
};

const notices = {
  offline: {
    title: "Đang chờ kết nối",
    code: "DOTO-ADMIN-OFFLINE",
    text: "Hàng đợi sẽ tiếp tục khi kết nối lại với DoTo Admin.",
  },
  suspended: {
    title: "Tài khoản đang tạm dừng",
    code: "DOTO-ADMIN-SUSPENDED",
    text: "Hàng đợi đang chờ quản trị viên cho phép tiếp tục.",
  },
  blocked: {
    title: "Tài khoản bị chặn",
    code: "DOTO-ADMIN-BLOCKED",
    text: "Liên hệ quản trị viên để mở quyền truy cập.",
  },
};

export function AccessScreen({ session, failed, retry, logout, signedIn, update }: {
  session: Access | null | undefined;
  failed: boolean;
  retry: () => void;
  logout: () => Promise<void>;
  signedIn: (session: Access) => void;
  update?: ReactNode;
}) {
  const [pending, setPending] = useState(false);
  const [reveal, setReveal] = useState(false);
  const [error, setError] = useState("");
  const passwordRef = useRef<HTMLInputElement>(null);
  const status = session?.status;
  const notice = status && status !== "active" && status !== "signed_out" ? notices[status] : null;

  useEffect(() => {
    setError("");
    setReveal(false);
  }, [status]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending) return;
    const values = new FormData(event.currentTarget);
    if (passwordRef.current) passwordRef.current.value = "";
    setPending(true);
    setError("");
    setReveal(false);
    try {
      signedIn(await api<Access>("accessLogin", {
        username: values.get("username"), password: values.get("password"),
      }));
    } catch (failure) {
      setError(String(failure));
      requestAnimationFrame(() => passwordRef.current?.focus());
    } finally {
      setPending(false);
    }
  }

  return (
    <main className="access-page">
      <section className="access-layout" aria-label="Truy cập DoTo">
        <div className="access-story">
          <div className="access-brand"><span><Play size={18} fill="currentColor" /></span> DoTo</div>
          <div className="access-orbit" aria-hidden="true">
            <div className="orbit-circle orbit-wide" />
            <div className="orbit-circle orbit-near" />
            <div className="orbit-beam" />
            <div className="orbit-film"><Film size={61} strokeWidth={1.25} /></div>
            <div className="orbit-dot orbit-dot-one" />
            <div className="orbit-dot orbit-dot-two" />
          </div>
          <div className="access-story-copy">
            <h2>Facebook<br />Video Manager</h2>
            <p>Quét theo khoảng ngày và theo dõi hàng đợi của Fanpage.</p>
          </div>
        </div>
        <div className="access-workspace">
          <div className="access-inner">
            <div className="access-icon" aria-hidden="true"><LockKeyhole size={24} /></div>
            <h1>{notice?.title ?? "Đăng nhập DoTo"}</h1>
            {notice ? (
              <>
                <p className="access-description">{session?.username} · {notice.text}</p>
                <p className="access-code" role="status">{notice.code}</p>
                <Button className="access-secondary" variant="outline" onClick={() => void logout().catch((e) => setError(String(e)))}>
                  Đăng xuất và dừng tác vụ
                </Button>
              </>
            ) : status === "signed_out" ? (
              <>
                <p className="access-description">Sử dụng tài khoản do quản trị viên cấp để mở không gian làm việc.</p>
                <form className="access-form" onSubmit={submit} aria-busy={pending}>
                  <label htmlFor="doto-user">Tên đăng nhập</label>
                  <div className="access-input">
                    <UserRound size={17} aria-hidden="true" />
                    <input id="doto-user" name="username" autoComplete="username" required maxLength={64} disabled={pending} />
                  </div>
                  <label htmlFor="doto-password">Mật khẩu</label>
                  <div className="access-input">
                    <KeyRound size={17} aria-hidden="true" />
                    <input id="doto-password" ref={passwordRef} name="password" type={reveal ? "text" : "password"} autoComplete="current-password" required maxLength={256} disabled={pending} />
                    <button type="button" title={reveal ? "Ẩn mật khẩu" : "Hiện mật khẩu"} aria-label={reveal ? "Ẩn mật khẩu" : "Hiện mật khẩu"} aria-pressed={reveal} disabled={pending} onClick={() => setReveal(!reveal)}>
                      {reveal ? <EyeOff size={18} /> : <Eye size={18} />}
                    </button>
                  </div>
                  <button className="access-submit" type="submit" disabled={pending}>
                    {pending ? "Đang đăng nhập…" : "Đăng nhập"}
                    {pending ? <LoaderCircle className="access-spinner" size={18} /> : <ArrowRight size={18} />}
                  </button>
                </form>
              </>
            ) : failed ? (
              <>
                <p className="access-error" role="alert"><CircleAlert size={17} /> [DOTO-ADMIN-STATUS] Không đọc được trạng thái đăng nhập.</p>
                <Button className="access-secondary" variant="outline" onClick={retry}>Thử lại</Button>
              </>
            ) : <p className="access-description" aria-live="polite">Đang kiểm tra phiên đăng nhập…</p>}
            {error && <p className="access-error" role="alert"><CircleAlert size={17} />{error}</p>}
            {update && <div className="access-release">{update}</div>}
          </div>
        </div>
      </section>
    </main>
  );
}
