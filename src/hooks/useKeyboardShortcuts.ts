import { useEffect } from "react";

interface ShortcutHandlers {
  onOpenFiles: () => void;
  onOpenFolder: () => void;
  onSave: () => void;
  onSelectAll: () => void;
  onFocusSearch: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onTogglePlayPause: () => void;
  onEscape: () => void;
  isTableFocused: () => boolean;
}

function isEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName.toLowerCase();
  if (tag === "input" || tag === "textarea" || tag === "select") return true;
  if (target.isContentEditable) return true;
  return Boolean(target.closest("[contenteditable='true']"));
}

export function useKeyboardShortcuts(handlers: ShortcutHandlers) {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      const editingText = isEditableElement(e.target);

      if (e.key === "Escape") {
        handlers.onEscape();
        return;
      }

      if (ctrl && e.shiftKey && key === "o") {
        e.preventDefault();
        handlers.onOpenFolder();
        return;
      }

      if (ctrl && !e.shiftKey && key === "o") {
        e.preventDefault();
        handlers.onOpenFiles();
        return;
      }

      if (ctrl && key === "s") {
        e.preventDefault();
        handlers.onSave();
        return;
      }

      if (ctrl && key === "f") {
        e.preventDefault();
        handlers.onFocusSearch();
        return;
      }

      if (ctrl && key === "a" && !editingText && handlers.isTableFocused()) {
        e.preventDefault();
        handlers.onSelectAll();
        return;
      }

      if (ctrl && !e.shiftKey && key === "z" && !editingText) {
        e.preventDefault();
        handlers.onUndo();
        return;
      }

      if (
        ((ctrl && key === "y") || (ctrl && e.shiftKey && key === "z")) &&
        !editingText
      ) {
        e.preventDefault();
        handlers.onRedo();
        return;
      }

      if (e.code === "Space" && !editingText) {
        const activeTag = document.activeElement?.tagName.toLowerCase();
        if (activeTag !== "button" && activeTag !== "a") {
          e.preventDefault();
          handlers.onTogglePlayPause();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handlers]);
}
