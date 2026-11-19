import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Drags the window once the mouse moves a few pixels with the button held. Starting the drag
 * only after movement keeps clicks and double-clicks working on the same element.
 */
export function enableDrag(el: HTMLElement): void {
  let start: { x: number; y: number } | null = null;
  el.addEventListener("mousedown", (e) => {
    if (e.button === 0) start = { x: e.screenX, y: e.screenY };
  });
  el.addEventListener("mousemove", (e) => {
    if (!start) return;
    if (Math.abs(e.screenX - start.x) > 3 || Math.abs(e.screenY - start.y) > 3) {
      start = null;
      void getCurrentWindow().startDragging();
    }
  });
  window.addEventListener("mouseup", () => (start = null));
}
