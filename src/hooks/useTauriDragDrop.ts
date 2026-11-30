import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export function useTauriDragDrop(onDropPaths: (paths: string[]) => void) {
  const [isDraggingOver, setIsDraggingOver] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;

    let unlisten: (() => void) | undefined;
    let mounted = true;

    try {
      getCurrentWebview()
        .onDragDropEvent((event) => {
          if (!mounted) return;
          const payload = event.payload;
          if (payload.type === "enter" || payload.type === "over") {
            setIsDraggingOver(true);
          } else if (payload.type === "leave") {
            setIsDraggingOver(false);
          } else if (payload.type === "drop") {
            setIsDraggingOver(false);
            if (payload.paths && payload.paths.length > 0) {
              onDropPaths(payload.paths);
            }
          }
        })
        .then((fn) => {
          if (mounted) {
            unlisten = fn;
          } else {
            fn();
          }
        })
        .catch(() => {
          // Ignore when running outside Tauri webview
        });
    } catch {
      // Ignore synchronous Tauri webview errors outside Tauri runtime
    }

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, [onDropPaths]);

  return isDraggingOver;
}
