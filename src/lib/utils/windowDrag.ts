import { getCurrentWindow } from '@tauri-apps/api/window';

const appWindow = getCurrentWindow();

export function startWindowDrag(e: MouseEvent) {
  if (e.button !== 0) return;
  const target = e.target as HTMLElement | null;
  if (
    target?.closest(
      'button, a, input, select, textarea, label, [role="button"], [role="slider"], [data-no-drag]'
    )
  ) {
    return;
  }
  e.preventDefault();
  if (e.detail === 2) {
    appWindow.toggleMaximize().catch(() => {});
  } else {
    appWindow.startDragging().catch(() => {});
  }
}
