import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronLeft, ChevronRight, FolderOpen, X } from "lucide-react";
import { Button } from "./ui/button";
import { fmt, vn } from "../lib";
export function Empty({ children }: { children: ReactNode }) {
  return (
    <div className="empty">
      <FolderOpen size={32} />
      {children}
    </div>
  );
}
export function Badge({ value }: { value: string }) {
  return <span className={"badge " + value}>{vn[value] || value}</span>;
}
export function Pager({
  offset,
  total,
  step = 100,
  change,
}: {
  offset: number;
  total: number;
  step?: number;
  change: (i: number) => void;
}) {
  return (
    <div className="row end">
      <small>
        {fmt(total ? offset + 1 : 0)} – {fmt(Math.min(total, offset + step))}
      </small>
      <Button
        size="icon"
        variant="outline"
        title="Trang trước"
        disabled={!offset}
        onClick={() => change(offset - step)}
      >
        <ChevronLeft />
      </Button>
      <Button
        size="icon"
        variant="outline"
        title="Trang sau"
        disabled={offset + step >= total}
        onClick={() => change(offset + step)}
      >
        <ChevronRight />
      </Button>
    </div>
  );
}
export function Modal({
  title,
  children,
  close,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    d?.showModal();
    return () => d?.close();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <div className="row between">
        <h2>{title}</h2>
        <Button size="icon" variant="ghost" title="Đóng" onClick={close}>
          <X />
        </Button>
      </div>
      {children}
    </dialog>
  );
}
export function Clock({ start, end }: { start?: number; end?: number }) {
  const [now, tick] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    if ((start && end) || (!start && (!end || end <= Date.now() / 1000)))
      return;
    const id = setInterval(() => {
      const n = Math.floor(Date.now() / 1000);
      tick(n);
      if (end && end <= n) clearInterval(id);
    }, 1000);
    return () => clearInterval(id);
  }, [start, end]);
  return <>{fmt(Math.max(0, (end || now) - (start || now)))} giây</>;
}
