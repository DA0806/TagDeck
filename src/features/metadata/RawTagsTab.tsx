import { useState } from "react";
import { Lock, Pencil, Plus, ShieldAlert, Trash2 } from "lucide-react";
import { toast } from "sonner";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useTranslation } from "@/i18n/useTranslation";
import { useEditorStore } from "@/stores/editorStore";
import type { RawTagEntry } from "@/types/metadata";
import type { TrackRecord } from "@/types/track";

interface RawTagsTabProps {
  track: TrackRecord;
  readOnly: boolean;
}

export function RawTagsTab({ track, readOnly }: RawTagsTabProps) {
  const t = useTranslation();
  const addRawMutation = useEditorStore((s) => s.addRawMutation);
  const pendingMutations = useEditorStore(
    (s) => s.drafts[track.id]?.rawMutations ?? [],
  );

  const [newKey, setNewKey] = useState("");
  const [newVal, setNewVal] = useState("");
  const [editingEntry, setEditingEntry] = useState<RawTagEntry | null>(null);
  const [editValue, setEditValue] = useState("");
  const [deleteTarget, setDeleteTarget] = useState<RawTagEntry | null>(null);

  const handleAdd = () => {
    const key = newKey.trim();
    if (!key) return;
    addRawMutation(track.id, {
      op: "add",
      key,
      value: newVal,
    });
    setNewKey("");
    setNewVal("");
    toast.success(`Staged raw tag ${key}`);
  };

  const handleSaveEdit = () => {
    if (!editingEntry) return;
    addRawMutation(track.id, {
      op: "update",
      uid: editingEntry.uid,
      key: editingEntry.key,
      value: editValue,
    });
    toast.success(`Staged update for ${editingEntry.key}`);
    setEditingEntry(null);
  };

  const handleConfirmDelete = () => {
    if (!deleteTarget) return;
    addRawMutation(track.id, {
      op: "delete",
      uid: deleteTarget.uid,
      key: deleteTarget.key,
      allowProtected: false,
    });
    toast.success(`Staged deletion for ${deleteTarget.key}`);
    setDeleteTarget(null);
  };

  return (
    <div className="flex flex-col gap-3">
      {/* Add Custom Tag Bar */}
      <div className="flex flex-col gap-1.5 rounded-md border border-border bg-surface-elevated p-2.5">
        <span className="text-[11px] font-semibold text-foreground">
          {t.inspector.rawTags.addTag}
        </span>
        <div className="flex items-center gap-1.5">
          <Input
            disabled={readOnly}
            value={newKey}
            onChange={(e) => setNewKey(e.target.value)}
            placeholder={
              track.properties.format === "mp3" ||
              track.properties.format === "wav" ||
              track.properties.format === "aiff"
                ? "TXXX:MY_TAG or TXXX:..."
                : "MY_CUSTOM_TAG"
            }
            className="h-7 flex-1 font-mono-tabular text-[11px]"
          />
          <Input
            disabled={readOnly}
            value={newVal}
            onChange={(e) => setNewVal(e.target.value)}
            placeholder={t.inspector.rawTags.value}
            className="h-7 flex-1 text-[11px]"
          />
          <Button
            size="sm"
            disabled={readOnly || !newKey.trim()}
            onClick={handleAdd}
          >
            <Plus />
          </Button>
        </div>
      </div>

      {/* Pending Raw Mutations Indicator */}
      {pendingMutations.length > 0 && (
        <div className="flex flex-col gap-1 rounded-md border border-primary/40 bg-primary/10 px-2.5 py-2 text-[11px]">
          <span className="font-semibold text-primary">
            Pending Raw Operations ({pendingMutations.length})
          </span>
          {pendingMutations.map((m, idx) => (
            <div key={idx} className="font-mono-tabular text-[10px]">
              [{m.op.toUpperCase()}] {m.key}
              {m.value !== undefined ? ` = ${m.value}` : ""}
            </div>
          ))}
        </div>
      )}

      {/* Raw Frame Table */}
      <div className="flex flex-col divide-y divide-border rounded-md border border-border bg-surface-elevated">
        {track.rawTags.length === 0 ? (
          <div className="p-4 text-center text-xs text-muted-foreground">
            No raw tags stored in file.
          </div>
        ) : (
          track.rawTags.map((entry) => (
            <div
              key={entry.uid}
              className="flex items-start justify-between gap-2 px-2.5 py-2 text-[11px]"
            >
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="font-mono-tabular font-semibold text-foreground">
                    {entry.displayName}
                  </span>
                  <Badge variant="outline">{entry.container}</Badge>
                  {entry.isBinary && (
                    <Badge variant="secondary">
                      {t.inspector.rawTags.binaryBadge} ({entry.byteSize}B)
                    </Badge>
                  )}
                  {entry.isProtected && (
                    <Badge
                      variant="success"
                      title={entry.protectionReason ?? ""}
                    >
                      <Lock className="size-2.5" />
                      {t.inspector.rawTags.protectedBadge}
                    </Badge>
                  )}
                </div>
                <div className="truncate font-mono-tabular text-[11px] text-muted-foreground">
                  {entry.valuePreview || "—"}
                </div>
                {entry.protectionReason && (
                  <div className="flex items-center gap-1 text-[10px] text-success">
                    <ShieldAlert className="size-3 shrink-0" />
                    <span>{entry.protectionReason}</span>
                  </div>
                )}
              </div>

              <div className="flex items-center gap-1 shrink-0">
                {entry.editable && !readOnly && (
                  <button
                    type="button"
                    aria-label={`Edit ${entry.key}`}
                    onClick={() => {
                      setEditingEntry(entry);
                      setEditValue(entry.valuePreview);
                    }}
                    className="rounded p-1 text-muted-foreground hover:bg-surface-hover hover:text-foreground cursor-pointer"
                  >
                    <Pencil className="size-3" />
                  </button>
                )}
                {!entry.isProtected && !readOnly && (
                  <button
                    type="button"
                    aria-label={`Delete ${entry.key}`}
                    onClick={() => setDeleteTarget(entry)}
                    className="rounded p-1 text-muted-foreground hover:bg-surface-hover hover:text-destructive cursor-pointer"
                  >
                    <Trash2 className="size-3" />
                  </button>
                )}
              </div>
            </div>
          ))
        )}
      </div>

      {/* Edit Raw Frame Modal */}
      <Dialog
        open={Boolean(editingEntry)}
        onOpenChange={(open) => !open && setEditingEntry(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="font-mono-tabular">
              {editingEntry?.displayName}
            </DialogTitle>
            <DialogDescription>{editingEntry?.container}</DialogDescription>
          </DialogHeader>
          <Input
            value={editValue}
            onChange={(e) => setEditValue(e.target.value)}
            className="font-mono-tabular"
          />
          <DialogFooter>
            <Button variant="outline" onClick={() => setEditingEntry(null)}>
              {t.actions.cancel}
            </Button>
            <Button onClick={handleSaveEdit}>{t.actions.confirm}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* Delete Confirmation */}
      <AlertDialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t.inspector.rawTags.deleteConfirmTitle}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t.inspector.rawTags.deleteConfirmDesc} (
              <span className="font-mono-tabular font-semibold">
                {deleteTarget?.key}
              </span>
              )
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.actions.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={handleConfirmDelete}>
              {t.actions.confirm}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
