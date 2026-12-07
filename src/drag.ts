import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Drags the window once the mouse moves a few pixels with the button held. Starting the drag
 * only after movement keeps clicks and double-clicks working on the same element: a press that
 * didn't turn into a drag is reported to `onClick` with its mousedown and mouseup events.
 */
export function enableDrag(el: HTMLElement, onClick?: (down: MouseEvent, up: MouseEvent) => void): void {
  let down: MouseEvent | null = null;
  el.addEventListener("mousedown", (e) => {
    if (e.button === 0) down = e;
  });
  el.addEventListener("mousemove", (e) => {
    if (!down) return;
    if (Math.abs(e.screenX - down.screenX) > 3 || Math.abs(e.screenY - down.screenY) > 3) {
      down = null;
      void getCurrentWindow().startDragging();
    }
  });
  window.addEventListener("mouseup", (e) => {
    if (down && onClick) onClick(down, e);
    down = null;
  });
}
