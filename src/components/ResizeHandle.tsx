import { useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";

type Direction = "row" | "col";

interface Props {
  /** row: 竖直分割线，水平拖动改变宽度；col: 水平分割线，垂直拖动改变高度 */
  direction: Direction;
  /** 反向：被调整的面板贴在分割线之后（如固定在底部的面板），拖动量需要取反 */
  reverse?: boolean;
  /** 拖动开始时读取当前尺寸 */
  getSize: () => number;
  /** 拖动过程中回传新尺寸（已在调用处做边界钳制） */
  onResize: (size: number) => void;
  /** 拖动结束（用于持久化等） */
  onResizeEnd?: () => void;
}

export default function ResizeHandle({
  direction,
  reverse = false,
  getSize,
  onResize,
  onResizeEnd,
}: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  function handlePointerDown(e: ReactPointerEvent<HTMLDivElement>) {
    if (e.button !== 0) return;
    e.preventDefault();
    const el = ref.current;
    if (!el) return;
    el.setPointerCapture(e.pointerId);

    const startPos = direction === "row" ? e.clientX : e.clientY;
    const startSize = getSize();
    const prevCursor = document.body.style.cursor;
    const prevUserSelect = document.body.style.userSelect;
    document.body.style.cursor = direction === "row" ? "col-resize" : "row-resize";
    document.body.style.userSelect = "none";
    setDragging(true);

    const handleMove = (ev: PointerEvent) => {
      const pos = direction === "row" ? ev.clientX : ev.clientY;
      const delta = reverse ? startPos - pos : pos - startPos;
      onResize(startSize + delta);
    };
    const handleUp = () => {
      el.removeEventListener("pointermove", handleMove);
      el.removeEventListener("pointerup", handleUp);
      el.removeEventListener("pointercancel", handleUp);
      document.body.style.cursor = prevCursor;
      document.body.style.userSelect = prevUserSelect;
      setDragging(false);
      onResizeEnd?.();
    };
    el.addEventListener("pointermove", handleMove);
    el.addEventListener("pointerup", handleUp);
    el.addEventListener("pointercancel", handleUp);
  }

  return (
    <div
      ref={ref}
      role="separator"
      aria-orientation={direction === "row" ? "vertical" : "horizontal"}
      className={`resize-handle ${direction}${dragging ? " active" : ""}`}
      onPointerDown={handlePointerDown}
    />
  );
}
