import { useCallback, useEffect, useState } from "react";
import { History, RotateCcw, Trash2 } from "lucide-react";
import { toast } from "sonner";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import type { BackupEntry } from "@/types/track";
import { formatBytes } from "@/utils/formatters";

interface BackupManagerModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  filterPath?: string | null;
}

export function BackupManagerModal({
  open,
  onOpenChange,
  filterPath = null,
}: BackupManagerModalProps) {
  const t = useTranslation();
  const replaceTrack = useLibraryStore((s) => s.replaceTrack);
  const addTracks = useLibraryStore((s) => s.addTracks);
  const discardTrackDrafts = useEditorStore((s) => s.discardTrackDrafts);

  const [backups, setBackups] = useState<BackupEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(() => {
    setLoading(true);
    tauriCommands
      .listBackups(filterPath ?? undefined)
      .then(setBackups)
      .catch((err) => toast.error(String(err)))
      .finally(() => setLoading(false));
  }, [filterPath]);

  useEffect(() => {
    if (open) refresh();
  }, [open, refresh]);

  const handleRestore = async (entry: BackupEntry) => {
    try {
      const restored = await tauriCommands.restoreBackup(entry.backupId);
      const existing = useLibraryStore
        .getState()
        .tracks.find(
          (tr) => tr.path.toLowerCase() === restored.path.toLowerCase(),
        );
      if (existing) {
        replaceTrack({ ...restored, id: existing.id });
        discardTrackDrafts([existing.id]);
      } else {
        addTracks([restored]);
      }
      toast.success(`Restored backup for ${entry.fileName}`);
      onOpenChange(false);
    } catch (err) {
      toast.error(`Restore failed: ${String(err)}`);
    }
  };

  const handleDelete = async (backupId: string) => {
    try {
      await tauriCommands.deleteBackup(backupId);
      setBackups((prev) => prev.filter((b) => b.backupId !== backupId));
    } catch (err) {
      toast.error(String(err));
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <History className="size-4 text-primary" />
            <span>{t.topBar.backups}</span>
          </DialogTitle>
          <DialogDescription>
            {filterPath
              ? `Backups for ${filterPath}`
              : "Restore exact file snapshots created before batch or single saves."}
          </DialogDescription>
        </DialogHeader>

        <div className="max-h-80 overflow-y-auto rounded-md border border-border bg-surface-elevated divide-y divide-border">
          {loading ? (
            <div className="p-6 text-center text-xs text-muted-foreground">
              Loading backups...
            </div>
          ) : backups.length === 0 ? (
            <div className="p-6 text-center text-xs text-muted-foreground">
              No backups found.
            </div>
          ) : (
            backups.map((b) => (
              <div
                key={b.backupId}
                className="flex items-center justify-between gap-3 px-3 py-2 text-xs"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate font-medium text-foreground">
                      {b.fileName}
                    </span>
                    <Badge variant="outline">{b.reason}</Badge>
                  </div>
                  <div className="truncate font-mono-tabular text-[10px] text-muted-foreground">
                    {new Date(b.createdAtMs).toLocaleString()} ·{" "}
                    {formatBytes(b.fileSizeBytes)} · {b.originalPath}
                  </div>
                </div>

                <div className="flex items-center gap-1 shrink-0">
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => void handleRestore(b)}
                  >
                    <RotateCcw data-icon="inline-start" />
                    <span>{t.actions.restore}</span>
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    aria-label="Delete backup"
                    onClick={() => void handleDelete(b.backupId)}
                    className="text-destructive hover:text-destructive"
                  >
                    <Trash2 />
                  </Button>
                </div>
              </div>
            ))
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t.actions.close}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
