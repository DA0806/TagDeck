import React from "react";
import {
  FilePlus2,
  FolderPlus,
  Layers,
  Search,
  Settings,
  Sun,
  Moon,
  History,
  Grid2x2Check,
  X,
  Columns3,
  Trash2,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { useLibraryStore, type LibraryFilterMode } from "@/stores/libraryStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useEditorStore } from "@/stores/editorStore";
import type { TableColumnId } from "@/types/settings";
import { cn } from "@/lib/utils";

const ALL_COLUMNS: TableColumnId[] = [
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

interface TopCommandBarProps {
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  onAddFiles: () => void;
  onAddFolder: () => void;
  onOpenBatch: () => void;
  onOpenSettings: () => void;
  onOpenBackups: () => void;
  onOpenCompatibility: () => void;
  onClearSession: () => void;
}

export function TopCommandBar({
  searchInputRef,
  onAddFiles,
  onAddFolder,
  onOpenBatch,
  onOpenSettings,
  onOpenBackups,
  onOpenCompatibility,
  onClearSession,
}: TopCommandBarProps) {
  const t = useTranslation();
  const searchQuery = useLibraryStore((s) => s.searchQuery);
  const setSearchQuery = useLibraryStore((s) => s.setSearchQuery);
  const filterMode = useLibraryStore((s) => s.filterMode);
  const setFilterMode = useLibraryStore((s) => s.setFilterMode);
  const trackCount = useLibraryStore((s) => s.tracks.length);
  const selectedCount = useLibraryStore((s) => s.selectedIds.length);
  const modifiedCount = useEditorStore((s) => Object.keys(s.drafts).length);

  const theme = useSettingsStore((s) => s.settings.theme);
  const visibleColumns = useSettingsStore((s) => s.settings.visibleColumns);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const toggleColumn = useSettingsStore((s) => s.toggleColumn);

  const filterModes: Array<{ id: LibraryFilterMode; label: string }> = [
    { id: "all", label: t.library.filterAll },
    { id: "modified", label: `${t.library.filterModified}${modifiedCount > 0 ? ` (${modifiedCount})` : ""}` },
    { id: "duplicates", label: t.library.filterDuplicates },
    { id: "issues", label: t.library.filterIssues },
  ];

  return (
    <header className="flex h-11 shrink-0 items-center justify-between gap-2 border-b border-border bg-surface px-3 select-none">
      {/* Brand + Import & Batch Actions */}
      <div className="flex items-center gap-2">
        <div className="flex items-center gap-2 pr-2 border-r border-border">
          <div className="flex size-6 items-center justify-center rounded bg-primary/15 border border-primary/40">
            <div className="size-2.5 rounded-full bg-primary" />
          </div>
          <div className="flex items-baseline gap-1.5">
            <span className="text-xs font-bold tracking-tight text-foreground">
              {t.appName}
            </span>
            <span className="hidden xl:inline text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Console
            </span>
          </div>
        </div>

        <Button
          variant="secondary"
          size="sm"
          onClick={onAddFiles}
          title="Ctrl+O"
        >
          <FilePlus2 data-icon="inline-start" />
          <span>{t.topBar.addFiles}</span>
        </Button>

        <Button
          variant="outline"
          size="sm"
          onClick={onAddFolder}
          title="Ctrl+Shift+O"
        >
          <FolderPlus data-icon="inline-start" />
          <span>{t.topBar.addFolder}</span>
        </Button>

        <Button
          variant={selectedCount > 0 ? "default" : "outline"}
          size="sm"
          disabled={trackCount === 0}
          onClick={onOpenBatch}
        >
          <Layers data-icon="inline-start" />
          <span>{t.topBar.batchEdit}</span>
        </Button>
      </div>

      {/* Center Search + Filter Chips */}
      <div className="flex flex-1 items-center justify-center gap-2 max-w-2xl">
        <div className="relative flex-1 max-w-sm">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            ref={searchInputRef}
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder={t.topBar.searchPlaceholder}
            aria-label={t.topBar.searchPlaceholder}
            className="h-7 pl-8 pr-7 text-xs"
          />
          {searchQuery && (
            <button
              type="button"
              aria-label="Clear search"
              onClick={() => setSearchQuery("")}
              className="absolute top-1/2 right-1.5 -translate-y-1/2 rounded p-0.5 text-muted-foreground hover:text-foreground cursor-pointer"
            >
              <X className="size-3" />
            </button>
          )}
        </div>

        <div className="hidden lg:flex items-center rounded-md border border-border bg-surface-elevated p-0.5">
          {filterModes.map((fm) => (
            <button
              key={fm.id}
              type="button"
              onClick={() => setFilterMode(fm.id)}
              className={cn(
                "rounded-sm px-2 py-0.5 text-[11px] font-medium transition-colors cursor-pointer",
                filterMode === fm.id
                  ? "bg-surface text-foreground shadow-2xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {fm.label}
            </button>
          ))}
        </div>
      </div>

      {/* Right Utility Controls */}
      <div className="flex items-center gap-1">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="sm" aria-label={t.library.columns}>
              <Columns3 data-icon="inline-start" />
              <span className="hidden xl:inline">{t.library.columns}</span>
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {ALL_COLUMNS.map((col) => (
              <DropdownMenuCheckboxItem
                key={col}
                checked={visibleColumns.includes(col)}
                onCheckedChange={() => void toggleColumn(col)}
              >
                {t.columns[col]}
              </DropdownMenuCheckboxItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>

        {trackCount > 0 && (
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label={t.topBar.clearSession}
                onClick={onClearSession}
              >
                <Trash2 />
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t.topBar.clearSession}</TooltipContent>
          </Tooltip>
        )}

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t.topBar.compatibility}
              onClick={onOpenCompatibility}
            >
              <Grid2x2Check />
            </Button>
          </TooltipTrigger>
          <TooltipContent>{t.topBar.compatibility}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t.topBar.backups}
              onClick={onOpenBackups}
            >
              <History />
            </Button>
          </TooltipTrigger>
          <TooltipContent>{t.topBar.backups}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t.topBar.themeToggle}
              onClick={() =>
                void updateSettings({
                  theme: theme === "dark" ? "light" : "dark",
                })
              }
            >
              {theme === "dark" ? <Sun /> : <Moon />}
            </Button>
          </TooltipTrigger>
          <TooltipContent>{t.topBar.themeToggle}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t.topBar.settings}
              onClick={onOpenSettings}
            >
              <Settings />
            </Button>
          </TooltipTrigger>
          <TooltipContent>{t.topBar.settings}</TooltipContent>
        </Tooltip>
      </div>
    </header>
  );
}
