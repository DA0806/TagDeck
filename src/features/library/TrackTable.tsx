import React, { useMemo, useRef, useState } from "react";
import {
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
  type VisibilityState,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  ClipboardCopy,
  ClipboardPaste,
  Copy,
  Disc3,
  FileAudio,
  FolderOpen,
  History,
  Lock,
  Play,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Upload,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { usePlayerStore } from "@/stores/playerStore";
import { formatBpm, formatDurationMs } from "@/utils/formatters";
import { formatKeyInNotation, getCamelotBadgeStyle } from "@/utils/musicalKey";
import type { TrackRecord } from "@/types/track";
import type { TableColumnId } from "@/types/settings";
import { cn } from "@/lib/utils";

interface TrackTableProps {
  tableContainerRef: React.RefObject<HTMLDivElement | null>;
  isDraggingOver: boolean;
  onAddFiles: () => void;
  onAddFolder: () => void;
  onPlayTrack: (track: TrackRecord) => void;
  onRevealTrack: (path: string) => void;
  onCopyPath: (path: string) => void;
  onReloadTracks: (tracks: TrackRecord[]) => void;
  onCopyMetadata: (track: TrackRecord) => void;
  onPasteMetadata: (tracks: TrackRecord[]) => void;
  onRemoveTracks: (tracks: TrackRecord[]) => void;
  onRestoreBackupForTrack: (track: TrackRecord) => void;
}

function resolveEffectiveText(
  track: TrackRecord,
  field: keyof TrackRecord["metadata"],
  drafts: ReturnType<typeof useEditorStore.getState>["drafts"],
): string {
  const patch = drafts[track.id]?.fields[field];
  if (patch?.action === "clear") return "";
  if (patch?.action === "set") return String(patch.value ?? "");
  const orig = track.metadata[field];
  return orig !== null && orig !== undefined ? String(orig) : "";
}

function resolveEffectiveBpm(
  track: TrackRecord,
  drafts: ReturnType<typeof useEditorStore.getState>["drafts"],
): number | null {
  const patch = drafts[track.id]?.fields.bpm;
  if (patch?.action === "clear") return null;
  if (patch?.action === "set") {
    const n = Number(patch.value);
    return Number.isFinite(n) ? n : track.metadata.bpm;
  }
  return track.metadata.bpm;
}

export function TrackTable({
  tableContainerRef,
  isDraggingOver,
  onAddFiles,
  onAddFolder,
  onPlayTrack,
  onRevealTrack,
  onCopyPath,
  onReloadTracks,
  onCopyMetadata,
  onPasteMetadata,
  onRemoveTracks,
  onRestoreBackupForTrack,
}: TrackTableProps) {
  const t = useTranslation();
  const tracks = useLibraryStore((s) => s.tracks);
  const selectedIds = useLibraryStore((s) => s.selectedIds);
  const searchQuery = useLibraryStore((s) => s.searchQuery);
  const filterMode = useLibraryStore((s) => s.filterMode);
  const selectOne = useLibraryStore((s) => s.selectOne);
  const toggleSelect = useLibraryStore((s) => s.toggleSelect);
  const selectRange = useLibraryStore((s) => s.selectRange);

  const drafts = useEditorStore((s) => s.drafts);
  const clipboard = useEditorStore((s) => s.clipboard);
  const keyDisplayNotation = useSettingsStore(
    (s) => s.settings.keyDisplayNotation,
  );
  const visibleColumns = useSettingsStore((s) => s.settings.visibleColumns);
  const playingTrackId = usePlayerStore((s) => s.currentTrackId);
  const isPlaying = usePlayerStore((s) => s.isPlaying);

  const [sorting, setSorting] = useState<SortingState>([]);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  const filteredTracks = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return tracks.filter((tr) => {
      if (filterMode === "modified" && !(tr.id in drafts)) return false;
      if (filterMode === "duplicates" && !tr.isDuplicateInSession) return false;
      if (
        filterMode === "issues" &&
        tr.status === "ok" &&
        !tr.isDuplicateInSession
      ) {
        return false;
      }
      if (!q) return true;

      const title = resolveEffectiveText(tr, "title", drafts).toLowerCase();
      const artist = resolveEffectiveText(tr, "artist", drafts).toLowerCase();
      const album = resolveEffectiveText(tr, "album", drafts).toLowerCase();
      const genre = resolveEffectiveText(tr, "genre", drafts).toLowerCase();
      const label = resolveEffectiveText(
        tr,
        "recordLabel",
        drafts,
      ).toLowerCase();
      const key = formatKeyInNotation(
        resolveEffectiveText(tr, "musicalKey", drafts),
        keyDisplayNotation,
      ).toLowerCase();
      const bpm = formatBpm(resolveEffectiveBpm(tr, drafts)).toLowerCase();

      return (
        tr.fileName.toLowerCase().includes(q) ||
        title.includes(q) ||
        artist.includes(q) ||
        album.includes(q) ||
        genre.includes(q) ||
        label.includes(q) ||
        key.includes(q) ||
        bpm.includes(q)
      );
    });
  }, [tracks, searchQuery, filterMode, drafts, keyDisplayNotation]);

  const columnVisibility = useMemo<VisibilityState>(() => {
    const vis: VisibilityState = {};
    const all: TableColumnId[] = [
      "artwork",
      "title",
      "artist",
      "album",
      "genre",
      "bpm",
      "key",
      "duration",
      "format",
      "bitrate",
      "year",
      "status",
    ];
    for (const c of all) {
      vis[c] = visibleColumns.includes(c);
    }
    return vis;
  }, [visibleColumns]);

  const columns = useMemo<ColumnDef<TrackRecord>[]>(
    () => [
      {
        id: "artwork",
        header: t.columns.artwork,
        size: 46,
        minSize: 42,
        maxSize: 64,
        enableSorting: false,
        cell: ({ row }) => {
          const tr = row.original;
          const isCurrent = tr.id === playingTrackId;
          return (
            <div className="relative flex size-7 items-center justify-center overflow-hidden rounded border border-border bg-surface-elevated">
              {tr.thumbnailDataUrl ? (
                <img
                  src={tr.thumbnailDataUrl}
                  alt=""
                  className="size-full object-cover"
                  loading="lazy"
                />
              ) : (
                <Disc3 className="size-3.5 text-muted-foreground/60" />
              )}
              {isCurrent && isPlaying && (
                <span className="absolute inset-0 flex items-center justify-center bg-black/55">
                  <span className="size-2 rounded-full bg-primary animate-pulse" />
                </span>
              )}
            </div>
          );
        },
      },
      {
        id: "title",
        header: t.columns.title,
        size: 230,
        minSize: 120,
        accessorFn: (tr) =>
          resolveEffectiveText(tr, "title", drafts) || tr.fileName,
        cell: ({ row }) => {
          const tr = row.original;
          const isDirty = tr.id in drafts;
          const title = resolveEffectiveText(tr, "title", drafts);
          return (
            <div className="flex items-center gap-1.5 min-w-0">
              {isDirty && (
                <span
                  title="Unsaved changes"
                  className="size-1.5 shrink-0 rounded-full bg-primary"
                />
              )}
              <span
                className={cn(
                  "truncate font-medium",
                  !title && "text-muted-foreground italic",
                )}
              >
                {title || tr.fileName}
              </span>
            </div>
          );
        },
      },
      {
        id: "artist",
        header: t.columns.artist,
        size: 180,
        minSize: 100,
        accessorFn: (tr) => resolveEffectiveText(tr, "artist", drafts),
        cell: ({ row }) => (
          <span className="truncate text-foreground/90">
            {resolveEffectiveText(row.original, "artist", drafts) || "—"}
          </span>
        ),
      },
      {
        id: "album",
        header: t.columns.album,
        size: 170,
        minSize: 90,
        accessorFn: (tr) => resolveEffectiveText(tr, "album", drafts),
        cell: ({ row }) => (
          <span className="truncate text-muted-foreground">
            {resolveEffectiveText(row.original, "album", drafts) || "—"}
          </span>
        ),
      },
      {
        id: "genre",
        header: t.columns.genre,
        size: 120,
        minSize: 80,
        accessorFn: (tr) => resolveEffectiveText(tr, "genre", drafts),
        cell: ({ row }) => (
          <span className="truncate text-muted-foreground">
            {resolveEffectiveText(row.original, "genre", drafts) || "—"}
          </span>
        ),
      },
      {
        id: "bpm",
        header: t.columns.bpm,
        size: 74,
        minSize: 60,
        accessorFn: (tr) => resolveEffectiveBpm(tr, drafts) ?? 0,
        cell: ({ row }) => {
          const val = resolveEffectiveBpm(row.original, drafts);
          return (
            <span className="font-mono-tabular text-[11px] text-foreground/95">
              {formatBpm(val)}
            </span>
          );
        },
      },
      {
        id: "key",
        header: t.columns.key,
        size: 78,
        minSize: 62,
        accessorFn: (tr) =>
          formatKeyInNotation(
            resolveEffectiveText(tr, "musicalKey", drafts),
            keyDisplayNotation,
          ),
        cell: ({ row }) => {
          const rawKey = resolveEffectiveText(row.original, "musicalKey", drafts);
          if (!rawKey) {
            return <span className="text-muted-foreground">—</span>;
          }
          const formatted = formatKeyInNotation(rawKey, keyDisplayNotation);
          const style = getCamelotBadgeStyle(rawKey);
          return (
            <span
              style={style ?? undefined}
              className={cn(
                "inline-flex items-center rounded border px-1.5 py-0.5 font-mono-tabular text-[10px] font-semibold",
                !style && "border-border bg-secondary text-foreground",
              )}
            >
              {formatted}
            </span>
          );
        },
      },
      {
        id: "duration",
        header: t.columns.duration,
        size: 68,
        minSize: 56,
        accessorFn: (tr) => tr.properties.durationMs,
        cell: ({ row }) => (
          <span className="font-mono-tabular text-[11px] text-muted-foreground">
            {formatDurationMs(row.original.properties.durationMs)}
          </span>
        ),
      },
      {
        id: "format",
        header: t.columns.format,
        size: 72,
        minSize: 58,
        accessorFn: (tr) => tr.properties.format,
        cell: ({ row }) => (
          <span className="font-mono-tabular text-[10px] uppercase tracking-wider text-muted-foreground">
            {row.original.properties.format}
          </span>
        ),
      },
      {
        id: "bitrate",
        header: t.columns.bitrate,
        size: 76,
        minSize: 60,
        accessorFn: (tr) => tr.properties.bitrateKbps ?? 0,
        cell: ({ row }) => {
          const br = row.original.properties.bitrateKbps;
          return (
            <span className="font-mono-tabular text-[11px] text-muted-foreground">
              {br ? `${br}k` : "—"}
            </span>
          );
        },
      },
      {
        id: "year",
        header: t.columns.year,
        size: 62,
        minSize: 52,
        accessorFn: (tr) => resolveEffectiveText(tr, "year", drafts),
        cell: ({ row }) => (
          <span className="font-mono-tabular text-[11px] text-muted-foreground">
            {resolveEffectiveText(row.original, "year", drafts) || "—"}
          </span>
        ),
      },
      {
        id: "status",
        header: t.columns.status,
        size: 132,
        minSize: 90,
        enableSorting: false,
        cell: ({ row }) => {
          const tr = row.original;
          return (
            <div className="flex items-center gap-1 overflow-hidden">
              {tr.status === "corrupted" && (
                <Badge variant="destructive" title={tr.statusMessage ?? ""}>
                  <AlertTriangle className="size-2.5" />
                  {t.library.corruptedBadge}
                </Badge>
              )}
              {tr.status === "unsupported" && (
                <Badge variant="warning" title={tr.statusMessage ?? ""}>
                  {t.library.unsupportedBadge}
                </Badge>
              )}
              {tr.status === "readonly" && (
                <Badge variant="warning" title={tr.statusMessage ?? ""}>
                  <Lock className="size-2.5" />
                  {t.library.readonlyBadge}
                </Badge>
              )}
              {tr.isDuplicateInSession && (
                <Badge variant="outline">{t.library.duplicatesBadge}</Badge>
              )}
              {tr.properties.hasProtectedDjData && (
                <span
                  title={tr.properties.protectedSummary.join("\n")}
                  className="inline-flex items-center text-success"
                >
                  <ShieldCheck className="size-3.5" />
                </span>
              )}
            </div>
          );
        },
      },
    ],
    [drafts, isPlaying, keyDisplayNotation, playingTrackId, t],
  );

  const table = useReactTable({
    data: filteredTracks,
    columns,
    state: {
      sorting,
      columnVisibility,
    },
    onSortingChange: setSorting,
    columnResizeMode: "onChange",
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  const rows = table.getRowModel().rows;
  const orderedIds = useMemo(() => rows.map((r) => r.original.id), [rows]);

  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 36,
    overscan: 14,
  });

  const selectedSet = useMemo(() => new Set(selectedIds), [selectedIds]);
  const selectedTrackRecords = useMemo(
    () => tracks.filter((tr) => selectedSet.has(tr.id)),
    [tracks, selectedSet],
  );

  const handleRowClick = (
    e: React.MouseEvent,
    trackId: string,
  ) => {
    if (e.shiftKey) {
      selectRange(orderedIds, trackId);
    } else if (e.ctrlKey || e.metaKey) {
      toggleSelect(trackId);
    } else {
      selectOne(trackId);
    }
  };

  return (
    <div
      ref={tableContainerRef}
      tabIndex={0}
      className="relative flex h-full w-full flex-col bg-background focus:outline-none"
    >
      {/* Empty Drop Zone */}
      {tracks.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
          <div className="flex size-14 items-center justify-center rounded-xl border border-border bg-surface-elevated">
            <FileAudio className="size-7 text-primary" />
          </div>
          <div className="flex max-w-md flex-col gap-1.5">
            <h2 className="text-sm font-semibold text-foreground">
              {t.library.emptyTitle}
            </h2>
            <p className="text-xs leading-relaxed text-muted-foreground">
              {t.library.emptyDesc}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <Button size="sm" onClick={onAddFiles}>
              {t.topBar.addFiles}
            </Button>
            <Button size="sm" variant="outline" onClick={onAddFolder}>
              {t.topBar.addFolder}
            </Button>
          </div>
        </div>
      ) : (
        <div
          ref={scrollRef}
          className="flex-1 overflow-auto"
        >
          <div
            style={{ width: table.getTotalSize(), minWidth: "100%" }}
            className="relative"
          >
            {/* Sticky Header */}
            <div className="sticky top-0 z-10 flex h-8 items-center border-b border-border bg-surface text-[11px] font-semibold uppercase tracking-wider text-muted-foreground select-none">
              {table.getHeaderGroups().map((headerGroup) =>
                headerGroup.headers.map((header) => (
                  <div
                    key={header.id}
                    style={{ width: header.getSize() }}
                    className="relative flex h-full shrink-0 items-center px-2.5 border-r border-border/50 last:border-r-0"
                  >
                    <button
                      type="button"
                      disabled={!header.column.getCanSort()}
                      onClick={header.column.getToggleSortingHandler()}
                      className={cn(
                        "flex items-center gap-1 truncate text-left",
                        header.column.getCanSort() &&
                          "cursor-pointer hover:text-foreground",
                      )}
                    >
                      <span className="truncate">
                        {flexRender(
                          header.column.columnDef.header,
                          header.getContext(),
                        )}
                      </span>
                      {header.column.getIsSorted() === "asc" && (
                        <ArrowUp className="size-3 text-primary shrink-0" />
                      )}
                      {header.column.getIsSorted() === "desc" && (
                        <ArrowDown className="size-3 text-primary shrink-0" />
                      )}
                    </button>
                    <div
                      onMouseDown={header.getResizeHandler()}
                      onTouchStart={header.getResizeHandler()}
                      className={cn(
                        "absolute top-0 right-0 h-full w-1.5 cursor-col-resize select-none hover:bg-primary/60",
                        header.column.getIsResizing() && "bg-primary",
                      )}
                    />
                  </div>
                )),
              )}
            </div>

            {/* Virtualized Rows */}
            <div
              style={{ height: rowVirtualizer.getTotalSize() }}
              className="relative w-full"
            >
              {rowVirtualizer.getVirtualItems().map((vRow) => {
                const row = rows[vRow.index];
                const tr = row.original;
                const isSelected = selectedSet.has(tr.id);
                const contextTargets = isSelected
                  ? selectedTrackRecords
                  : [tr];

                return (
                  <ContextMenu key={tr.id}>
                    <ContextMenuTrigger asChild>
                      <div
                        role="row"
                        aria-selected={isSelected}
                        onClick={(e) => handleRowClick(e, tr.id)}
                        onDoubleClick={() => onPlayTrack(tr)}
                        onContextMenu={() => {
                          if (!isSelected) selectOne(tr.id);
                        }}
                        style={{
                          height: vRow.size,
                          transform: `translateY(${vRow.start}px)`,
                        }}
                        className={cn(
                          "absolute top-0 left-0 flex w-full items-center border-b border-border/50 text-xs transition-colors cursor-default select-none",
                          isSelected
                            ? "bg-primary/16 text-foreground"
                            : "hover:bg-surface-hover/70",
                          tr.status === "corrupted" && "opacity-75",
                        )}
                      >
                        {row.getVisibleCells().map((cell) => (
                          <div
                            key={cell.id}
                            style={{ width: cell.column.getSize() }}
                            className="flex h-full shrink-0 items-center overflow-hidden px-2.5 border-r border-border/25 last:border-r-0"
                          >
                            {flexRender(
                              cell.column.columnDef.cell,
                              cell.getContext(),
                            )}
                          </div>
                        ))}
                      </div>
                    </ContextMenuTrigger>

                    <ContextMenuContent>
                      <ContextMenuItem onSelect={() => onPlayTrack(tr)}>
                        <Play className="size-3.5" />
                        <span>{t.library.contextMenu.playTrack}</span>
                      </ContextMenuItem>
                      <ContextMenuItem onSelect={() => onRevealTrack(tr.path)}>
                        <FolderOpen className="size-3.5" />
                        <span>{t.library.contextMenu.revealInExplorer}</span>
                      </ContextMenuItem>
                      <ContextMenuItem onSelect={() => onCopyPath(tr.path)}>
                        <Copy className="size-3.5" />
                        <span>{t.library.contextMenu.copyPath}</span>
                      </ContextMenuItem>
                      <ContextMenuSeparator />
                      <ContextMenuItem
                        onSelect={() => onReloadTracks(contextTargets)}
                      >
                        <RefreshCw className="size-3.5" />
                        <span>{t.library.contextMenu.reloadMetadata}</span>
                      </ContextMenuItem>
                      <ContextMenuItem onSelect={() => onCopyMetadata(tr)}>
                        <ClipboardCopy className="size-3.5" />
                        <span>{t.library.contextMenu.copyTags}</span>
                      </ContextMenuItem>
                      <ContextMenuItem
                        disabled={!clipboard}
                        onSelect={() => onPasteMetadata(contextTargets)}
                      >
                        <ClipboardPaste className="size-3.5" />
                        <span>{t.library.contextMenu.pasteTags}</span>
                      </ContextMenuItem>
                      <ContextMenuItem
                        onSelect={() => onRestoreBackupForTrack(tr)}
                      >
                        <History className="size-3.5" />
                        <span>{t.library.contextMenu.restoreBackup}</span>
                      </ContextMenuItem>
                      <ContextMenuSeparator />
                      <ContextMenuItem
                        onSelect={() => onRemoveTracks(contextTargets)}
                        className="text-destructive focus:text-destructive"
                      >
                        <Trash2 className="size-3.5" />
                        <span>
                          {t.library.contextMenu.removeFromList} (
                          {contextTargets.length})
                        </span>
                      </ContextMenuItem>
                    </ContextMenuContent>
                  </ContextMenu>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {/* Drag & Drop Overlay */}
      {isDraggingOver && (
        <div className="pointer-events-none absolute inset-2 z-30 flex flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed border-primary bg-background/85 backdrop-blur-xs">
          <Upload className="size-8 text-primary" />
          <span className="text-xs font-semibold text-foreground">
            {t.library.dropActive}
          </span>
        </div>
      )}
    </div>
  );
}
