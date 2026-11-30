import { useCallback, useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, Layers } from "lucide-react";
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
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/primitives";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { useSettingsStore } from "@/stores/settingsStore";
import type { BatchTextField, CaseTransformMode } from "@/types/batch";
import type { PatchValue, UnifiedMetadata } from "@/types/metadata";
import type { TrackRecord } from "@/types/track";
import {
  parseMetadataFromFilename,
  renderFilenameFromMetadata,
  SUPPORTED_PATTERN_TOKENS,
} from "@/utils/filenamePatterns";
import { transformCase } from "@/utils/formatters";
import { cn } from "@/lib/utils";

const TEXT_FIELD_OPTIONS: Array<{ value: BatchTextField; label: string }> = [
  { value: "title", label: "Title" },
  { value: "artist", label: "Artist" },
  { value: "album", label: "Album" },
  { value: "albumArtist", label: "Album Artist" },
  { value: "genre", label: "Genre" },
  { value: "comments", label: "Comments" },
  { value: "composer", label: "Composer" },
  { value: "mixName", label: "Mix Name" },
  { value: "trackVersion", label: "Track Version" },
  { value: "remixer", label: "Remixer" },
  { value: "recordLabel", label: "Record Label" },
  { value: "catalogNumber", label: "Catalog #" },
  { value: "mood", label: "Mood" },
  { value: "grouping", label: "Grouping" },
  { value: "customDjTags", label: "Custom DJ Tags" },
  { value: "trackNotes", label: "Track Notes" },
  { value: "producer", label: "Producer" },
  { value: "publisher", label: "Publisher" },
];

const STRIP_FIELD_OPTIONS: Array<{
  value: keyof UnifiedMetadata;
  label: string;
}> = [
  { value: "comments", label: "Comments" },
  { value: "genre", label: "Genre" },
  { value: "album", label: "Album" },
  { value: "albumArtist", label: "Album Artist" },
  { value: "composer", label: "Composer" },
  { value: "bpm", label: "BPM" },
  { value: "musicalKey", label: "Musical Key" },
  { value: "recordLabel", label: "Record Label" },
  { value: "grouping", label: "Grouping" },
  { value: "customDjTags", label: "Custom DJ Tags" },
  { value: "trackNotes", label: "Track Notes" },
  { value: "lyrics", label: "Lyrics" },
  { value: "copyright", label: "Copyright" },
];

const FILENAME_PRESETS = [
  "%artist% - %title%",
  "%artist% - %title% (%bpm% BPM)",
  "%artist% - %title% [%camelot%]",
  "%track%. %artist% - %title%",
];

interface BatchToolsModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function BatchToolsModal({ open, onOpenChange }: BatchToolsModalProps) {
  const t = useTranslation();
  const tracks = useLibraryStore((s) => s.tracks);
  const selectedIds = useLibraryStore((s) => s.selectedIds);
  const replaceTracksBatch = useLibraryStore((s) => s.replaceTracksBatch);
  const drafts = useEditorStore((s) => s.drafts);
  const setBatchFields = useEditorStore((s) => s.setBatchFields);
  const keyDisplayNotation = useSettingsStore(
    (s) => s.settings.keyDisplayNotation,
  );
  const backupPolicy = useSettingsStore((s) => s.settings.backupPolicy);

  const targetTracks = useMemo<TrackRecord[]>(() => {
    const editable = tracks.filter(
      (tr) =>
        tr.status !== "corrupted" &&
        tr.status !== "unsupported" &&
        !tr.isReadOnlyFile,
    );
    if (selectedIds.length > 0) {
      const set = new Set(selectedIds);
      return editable.filter((tr) => set.has(tr.id));
    }
    return editable;
  }, [tracks, selectedIds]);

  const tracksById = useMemo(
    () => new Map(tracks.map((tr) => [tr.id, tr])),
    [tracks],
  );

  const getEffectiveMeta = useCallback(
    (tr: TrackRecord): UnifiedMetadata => {
      const d = drafts[tr.id]?.fields;
      if (!d) return tr.metadata;
      const merged: UnifiedMetadata = { ...tr.metadata };
      for (const [k, patch] of Object.entries(d)) {
        if (!patch || patch.action === "keep") continue;
        (merged as unknown as Record<string, unknown>)[k] =
          patch.action === "clear" ? null : patch.value;
      }
      return merged;
    },
    [drafts],
  );

  const [activeTab, setActiveTab] = useState("findReplace");

  // Find & Replace state
  const [frField, setFrField] = useState<BatchTextField>("title");
  const [findQuery, setFindQuery] = useState("");
  const [replaceWith, setReplaceWith] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);

  // Trim & Case state
  const [cleanupField, setCleanupField] = useState<BatchTextField>("title");
  const [trimSpaces, setTrimSpaces] = useState(true);
  const [caseMode, setCaseMode] = useState<CaseTransformMode | "none">("title");

  // Strip Tags state
  const [stripField, setStripField] =
    useState<keyof UnifiedMetadata>("comments");

  // Filename -> Tags state
  const [parsePattern, setParsePattern] = useState("%artist% - %title%");

  // Tags -> Filename state
  const [renamePattern, setRenamePattern] = useState("%artist% - %title%");
  const [confirmRenameOpen, setConfirmRenameOpen] = useState(false);
  const [renaming, setRenaming] = useState(false);

  const findReplacePreview = useMemo(() => {
    return targetTracks.map((tr) => {
      const meta = getEffectiveMeta(tr);
      const before = String(meta[frField] ?? "");
      let after = before;
      if (findQuery) {
        if (caseSensitive) {
          after = before.split(findQuery).join(replaceWith);
        } else {
          const escaped = findQuery.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
          after = before.replace(new RegExp(escaped, "gi"), replaceWith);
        }
      }
      return {
        trackId: tr.id,
        fileName: tr.fileName,
        before,
        after,
        changed: before !== after,
      };
    });
  }, [targetTracks, frField, findQuery, replaceWith, caseSensitive, getEffectiveMeta]);

  const cleanupPreview = useMemo(() => {
    return targetTracks.map((tr) => {
      const meta = getEffectiveMeta(tr);
      const before = String(meta[cleanupField] ?? "");
      let after = before;
      if (trimSpaces) {
        after = after.replace(/\s+/g, " ").trim();
      }
      if (caseMode !== "none" && after) {
        after = transformCase(after, caseMode);
      }
      return {
        trackId: tr.id,
        fileName: tr.fileName,
        before,
        after,
        changed: before !== after,
      };
    });
  }, [targetTracks, cleanupField, trimSpaces, caseMode, getEffectiveMeta]);

  const stripPreview = useMemo(() => {
    return targetTracks.map((tr) => {
      const meta = getEffectiveMeta(tr);
      const val = meta[stripField];
      const before = val !== null && val !== undefined ? String(val) : "";
      return {
        trackId: tr.id,
        fileName: tr.fileName,
        before,
        after: "",
        changed: before !== "",
      };
    });
  }, [targetTracks, stripField, getEffectiveMeta]);

  const filenameParsePreview = useMemo(() => {
    return targetTracks.map((tr) => {
      const extracted = parseMetadataFromFilename(tr.fileName, parsePattern);
      const summary = extracted
        ? Object.entries(extracted)
            .map(([k, v]) => `${k}: ${String(v)}`)
            .join(" · ")
        : "No match";
      return {
        trackId: tr.id,
        fileName: tr.fileName,
        matched: Boolean(extracted),
        extracted: extracted ?? {},
        summary,
      };
    });
  }, [targetTracks, parsePattern]);

  const renamePreview = useMemo(() => {
    const seenTargets = new Map<string, number>();
    const raw = targetTracks.map((tr) => {
      const meta = getEffectiveMeta(tr);
      const fallbackStem = tr.fileName.replace(/\.[^.]+$/, "");
      const newStem = renderFilenameFromMetadata(
        renamePattern,
        meta,
        fallbackStem,
        keyDisplayNotation,
      );
      const ext = tr.extension ? `.${tr.extension}` : "";
      const newFileName = `${newStem}${ext}`;
      const targetKey = `${tr.folderPath.toLowerCase()}\\${newFileName.toLowerCase()}`;
      seenTargets.set(targetKey, (seenTargets.get(targetKey) ?? 0) + 1);
      return {
        track: tr,
        oldFileName: tr.fileName,
        newFileName,
        targetKey,
        changed: newFileName !== tr.fileName,
      };
    });

    return raw.map((item) => {
      const count = seenTargets.get(item.targetKey) ?? 0;
      const collision = item.changed && count > 1;
      return {
        ...item,
        collision,
      };
    });
  }, [targetTracks, renamePattern, keyDisplayNotation, getEffectiveMeta]);

  const hasRenameCollisions = renamePreview.some((r) => r.collision);

  const applyPendingTab = () => {
    const updates: Array<{
      trackId: string;
      field: keyof UnifiedMetadata;
      patch: PatchValue<string | number | boolean>;
    }> = [];

    if (activeTab === "findReplace") {
      for (const row of findReplacePreview) {
        if (!row.changed) continue;
        updates.push({
          trackId: row.trackId,
          field: frField,
          patch:
            row.after === ""
              ? { action: "clear" }
              : { action: "set", value: row.after },
        });
      }
    } else if (activeTab === "cleanup") {
      for (const row of cleanupPreview) {
        if (!row.changed) continue;
        updates.push({
          trackId: row.trackId,
          field: cleanupField,
          patch:
            row.after === ""
              ? { action: "clear" }
              : { action: "set", value: row.after },
        });
      }
    } else if (activeTab === "strip") {
      for (const row of stripPreview) {
        if (!row.changed) continue;
        updates.push({
          trackId: row.trackId,
          field: stripField,
          patch: { action: "clear" },
        });
      }
    } else if (activeTab === "filenameToTags") {
      for (const row of filenameParsePreview) {
        if (!row.matched) continue;
        for (const [k, v] of Object.entries(row.extracted)) {
          if (v !== undefined && v !== null && v !== "") {
            updates.push({
              trackId: row.trackId,
              field: k as keyof UnifiedMetadata,
              patch: { action: "set", value: v },
            });
          }
        }
      }
    }

    if (updates.length === 0) {
      toast.info("No changes to stage");
      return;
    }

    setBatchFields(updates, tracksById);
    toast.success(`Staged ${updates.length} batch field edit(s)`);
    onOpenChange(false);
  };

  const executeDiskRename = async () => {
    const reqs = renamePreview
      .filter((r) => r.changed && !r.collision)
      .map((r) => ({
        trackId: r.track.id,
        oldPath: r.track.path,
        newFileName: r.newFileName,
        createBackup: backupPolicy !== "never",
      }));

    if (reqs.length === 0) return;
    setRenaming(true);
    try {
      const results = await tauriCommands.renameFilesBatch(reqs);
      const updated = results
        .filter((r) => r.success && r.updatedTrack)
        .map((r) => r.updatedTrack!);
      const failed = results.filter((r) => !r.success);

      if (updated.length > 0) {
        replaceTracksBatch(updated);
      }
      if (failed.length === 0) {
        toast.success(`Renamed ${updated.length} file(s) on disk`);
        setConfirmRenameOpen(false);
        onOpenChange(false);
      } else {
        toast.error(
          `${updated.length} renamed, ${failed.length} failed: ${failed[0].errorMessage}`,
        );
      }
    } catch (err) {
      toast.error(`Rename failed: ${String(err)}`);
    } finally {
      setRenaming(false);
    }
  };

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="max-w-3xl">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <Layers className="size-4 text-primary" />
              <span>
                {t.batch.title} ({targetTracks.length} {t.library.tracksCount})
              </span>
            </DialogTitle>
            <DialogDescription>
              Preview every batch transformation before applying changes.
            </DialogDescription>
          </DialogHeader>

          <Tabs
            value={activeTab}
            onValueChange={setActiveTab}
            className="flex min-h-0 flex-1 flex-col gap-3"
          >
            <TabsList className="w-full justify-start overflow-x-auto">
              <TabsTrigger value="findReplace">
                {t.batch.tabs.findReplace}
              </TabsTrigger>
              <TabsTrigger value="cleanup">{t.batch.tabs.cleanup}</TabsTrigger>
              <TabsTrigger value="strip">{t.batch.tabs.strip}</TabsTrigger>
              <TabsTrigger value="filenameToTags">
                {t.batch.tabs.filenameToTags}
              </TabsTrigger>
              <TabsTrigger value="tagsToFilename">
                {t.batch.tabs.tagsToFilename}
              </TabsTrigger>
            </TabsList>

            {/* FIND & REPLACE */}
            <TabsContent value="findReplace" className="flex flex-col gap-3">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                <Select
                  value={frField}
                  onValueChange={(v) => setFrField(v as BatchTextField)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {TEXT_FIELD_OPTIONS.map((opt) => (
                        <SelectItem key={opt.value} value={opt.value}>
                          {opt.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
                <Input
                  value={findQuery}
                  onChange={(e) => setFindQuery(e.target.value)}
                  placeholder="Find text..."
                />
                <Input
                  value={replaceWith}
                  onChange={(e) => setReplaceWith(e.target.value)}
                  placeholder="Replace with..."
                />
              </div>
              <div className="flex items-center gap-2 text-xs">
                <Switch
                  checked={caseSensitive}
                  onCheckedChange={setCaseSensitive}
                />
                <span className="text-muted-foreground">Case sensitive</span>
              </div>
              <DiffTable rows={findReplacePreview} />
            </TabsContent>

            {/* TRIM & CASE */}
            <TabsContent value="cleanup" className="flex flex-col gap-3">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                <Select
                  value={cleanupField}
                  onValueChange={(v) => setCleanupField(v as BatchTextField)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {TEXT_FIELD_OPTIONS.map((opt) => (
                        <SelectItem key={opt.value} value={opt.value}>
                          {opt.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
                <Select
                  value={caseMode}
                  onValueChange={(v) =>
                    setCaseMode(v as CaseTransformMode | "none")
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      <SelectItem value="none">No case change</SelectItem>
                      <SelectItem value="title">Title Case</SelectItem>
                      <SelectItem value="upper">UPPERCASE</SelectItem>
                      <SelectItem value="lower">lowercase</SelectItem>
                      <SelectItem value="sentence">Sentence case</SelectItem>
                    </SelectGroup>
                  </SelectContent>
                </Select>
                <div className="flex items-center gap-2 rounded-md border border-border bg-surface-elevated px-2.5">
                  <Switch
                    checked={trimSpaces}
                    onCheckedChange={setTrimSpaces}
                  />
                  <span className="text-xs">Trim extra spaces</span>
                </div>
              </div>
              <DiffTable rows={cleanupPreview} />
            </TabsContent>

            {/* STRIP TAGS */}
            <TabsContent value="strip" className="flex flex-col gap-3">
              <Select
                value={stripField}
                onValueChange={(v) =>
                  setStripField(v as keyof UnifiedMetadata)
                }
              >
                <SelectTrigger className="max-w-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {STRIP_FIELD_OPTIONS.map((opt) => (
                      <SelectItem key={opt.value} value={opt.value}>
                        {opt.label}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
              <DiffTable rows={stripPreview} />
            </TabsContent>

            {/* FILENAME -> TAGS */}
            <TabsContent
              value="filenameToTags"
              className="flex flex-col gap-3"
            >
              <div className="flex flex-col gap-1.5">
                <Input
                  value={parsePattern}
                  onChange={(e) => setParsePattern(e.target.value)}
                  className="font-mono-tabular"
                />
                <div className="flex flex-wrap gap-1">
                  {FILENAME_PRESETS.map((p) => (
                    <button
                      key={p}
                      type="button"
                      onClick={() => setParsePattern(p)}
                      className="rounded border border-border bg-surface-elevated px-1.5 py-0.5 font-mono-tabular text-[10px] text-muted-foreground hover:text-foreground cursor-pointer"
                    >
                      {p}
                    </button>
                  ))}
                </div>
                <p className="font-mono-tabular text-[10px] text-muted-foreground">
                  Tokens: {SUPPORTED_PATTERN_TOKENS.join(" ")}
                </p>
              </div>
              <div className="max-h-56 overflow-y-auto rounded-md border border-border bg-surface-elevated divide-y divide-border text-[11px]">
                {filenameParsePreview.map((row) => (
                  <div
                    key={row.trackId}
                    className="grid grid-cols-[1fr_1.4fr] items-center gap-2 px-2.5 py-1.5"
                  >
                    <span className="truncate font-mono-tabular text-muted-foreground">
                      {row.fileName}
                    </span>
                    <span
                      className={cn(
                        "truncate",
                        row.matched
                          ? "text-success font-medium"
                          : "text-muted-foreground/60 italic",
                      )}
                    >
                      {row.summary}
                    </span>
                  </div>
                ))}
              </div>
            </TabsContent>

            {/* TAGS -> FILENAME */}
            <TabsContent
              value="tagsToFilename"
              className="flex flex-col gap-3"
            >
              <div className="flex items-center gap-2 rounded-md border border-warning/35 bg-warning/10 px-2.5 py-1.5 text-[11px] text-warning">
                <AlertTriangle className="size-3.5 shrink-0" />
                <span>{t.batch.renameWarningDesc}</span>
              </div>

              <div className="flex flex-col gap-1.5">
                <Input
                  value={renamePattern}
                  onChange={(e) => setRenamePattern(e.target.value)}
                  className="font-mono-tabular"
                />
                <div className="flex flex-wrap gap-1">
                  {FILENAME_PRESETS.map((p) => (
                    <button
                      key={p}
                      type="button"
                      onClick={() => setRenamePattern(p)}
                      className="rounded border border-border bg-surface-elevated px-1.5 py-0.5 font-mono-tabular text-[10px] text-muted-foreground hover:text-foreground cursor-pointer"
                    >
                      {p}
                    </button>
                  ))}
                </div>
              </div>

              {hasRenameCollisions && (
                <div className="text-xs font-semibold text-destructive">
                  {t.batch.collisionError}
                </div>
              )}

              <div className="max-h-52 overflow-y-auto rounded-md border border-border bg-surface-elevated divide-y divide-border text-[11px]">
                {renamePreview.map((row) => (
                  <div
                    key={row.track.id}
                    className="grid grid-cols-[1fr_1fr_auto] items-center gap-2 px-2.5 py-1.5"
                  >
                    <span className="truncate font-mono-tabular text-muted-foreground">
                      {row.oldFileName}
                    </span>
                    <span
                      className={cn(
                        "truncate font-mono-tabular",
                        row.collision
                          ? "text-destructive font-semibold"
                          : row.changed
                            ? "text-primary font-medium"
                            : "text-muted-foreground",
                      )}
                    >
                      {row.newFileName}
                    </span>
                    {row.collision ? (
                      <Badge variant="destructive">Collision</Badge>
                    ) : row.changed ? (
                      <CheckCircle2 className="size-3.5 text-primary" />
                    ) : null}
                  </div>
                ))}
              </div>
            </TabsContent>
          </Tabs>

          <DialogFooter>
            <Button variant="outline" onClick={() => onOpenChange(false)}>
              {t.actions.cancel}
            </Button>
            {activeTab === "tagsToFilename" ? (
              <Button
                variant="destructive"
                disabled={
                  renaming ||
                  hasRenameCollisions ||
                  !renamePreview.some((r) => r.changed)
                }
                onClick={() => setConfirmRenameOpen(true)}
              >
                {t.batch.executeRename}
              </Button>
            ) : (
              <Button onClick={applyPendingTab}>{t.batch.applyToDrafts}</Button>
            )}
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog open={confirmRenameOpen} onOpenChange={setConfirmRenameOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.batch.renameWarningTitle}</AlertDialogTitle>
            <AlertDialogDescription>
              {t.batch.renameWarningDesc}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.actions.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={() => void executeDiskRename()}>
              {t.actions.confirm}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

function DiffTable({
  rows,
}: {
  rows: Array<{
    trackId: string;
    fileName: string;
    before: string;
    after: string;
    changed: boolean;
  }>;
}) {
  return (
    <div className="max-h-56 overflow-y-auto rounded-md border border-border bg-surface-elevated divide-y divide-border text-[11px]">
      {rows.length === 0 ? (
        <div className="p-4 text-center text-muted-foreground">
          No editable tracks selected.
        </div>
      ) : (
        rows.map((row) => (
          <div
            key={row.trackId}
            className="grid grid-cols-[1fr_1fr_1fr] items-center gap-2 px-2.5 py-1.5"
          >
            <span className="truncate font-mono-tabular text-muted-foreground">
              {row.fileName}
            </span>
            <span className="truncate text-muted-foreground">
              {row.before || "—"}
            </span>
            <span
              className={cn(
                "truncate",
                row.changed
                  ? "text-primary font-medium"
                  : "text-muted-foreground/60",
              )}
            >
              {row.after || "—"}
            </span>
          </div>
        ))
      )}
    </div>
  );
}
