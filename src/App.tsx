import { useCallback, useEffect, useRef, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { Toaster } from "sonner";

import { TooltipProvider } from "@/components/ui/primitives";
import { useSettingsStore } from "@/stores/settingsStore";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { useTauriDragDrop } from "@/hooks/useTauriDragDrop";
import { useLibraryActions } from "@/features/library/useLibraryActions";
import { TopCommandBar } from "@/features/library/TopCommandBar";
import { TrackTable } from "@/features/library/TrackTable";
import { InspectorPanel } from "@/features/metadata/InspectorPanel";
import { TransportBar } from "@/features/player/TransportBar";
import { BatchToolsModal } from "@/features/batch-edit/BatchToolsModal";
import { SettingsModal } from "@/features/settings/SettingsModal";
import { BackupManagerModal } from "@/features/settings/BackupManagerModal";
import { CompatibilityMatrixModal } from "@/features/settings/CompatibilityMatrixModal";
import { tauriCommands } from "@/services/tauriCommands";
import type { TrackRecord } from "@/types/track";

export function App() {
  const hydrateSettings = useSettingsStore((s) => s.hydrate);
  const theme = useSettingsStore((s) => s.settings.theme);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const tableContainerRef = useRef<HTMLDivElement | null>(null);
  const playTrackRef = useRef<(tr: TrackRecord) => Promise<void>>(async () => {});
  const togglePlayRef = useRef<() => Promise<void>>(async () => {});

  const [batchOpen, setBatchOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [backupsOpen, setBackupsOpen] = useState(false);
  const [backupFilterPath, setBackupFilterPath] = useState<string | null>(null);
  const [compatOpen, setCompatOpen] = useState(false);

  const {
    importPaths,
    openFilesDialog,
    openFolderDialog,
    saveAllChanges,
    reloadTracks,
    revealTrack,
    copyPath,
    copyMetadata,
    pasteMetadata,
    removeTracksFromSession,
  } = useLibraryActions();

  useEffect(() => {
    void hydrateSettings();
  }, [hydrateSettings]);

  const isDraggingOver = useTauriDragDrop(importPaths);

  const handleEscape = useCallback(() => {
    const { isImporting, importJobId } = useLibraryStore.getState();
    if (isImporting && importJobId) {
      void tauriCommands.cancelImportJob(importJobId);
      return;
    }
    setBatchOpen(false);
    setSettingsOpen(false);
    setBackupsOpen(false);
    setCompatOpen(false);
  }, []);

  const handleSelectAll = useCallback(() => {
    const ids = useLibraryStore.getState().tracks.map((tr) => tr.id);
    useLibraryStore.getState().selectAll(ids);
  }, []);

  const handleClearSession = useCallback(() => {
    const tracks = useLibraryStore.getState().tracks;
    void removeTracksFromSession(tracks);
  }, [removeTracksFromSession]);

  useKeyboardShortcuts({
    onOpenFiles: () => void openFilesDialog(),
    onOpenFolder: () => void openFolderDialog(),
    onSave: () => void saveAllChanges(),
    onSelectAll: handleSelectAll,
    onFocusSearch: () => searchInputRef.current?.focus(),
    onUndo: () => useEditorStore.getState().undo(),
    onRedo: () => useEditorStore.getState().redo(),
    onTogglePlayPause: () => void togglePlayRef.current(),
    onEscape: handleEscape,
    isTableFocused: () =>
      Boolean(
        tableContainerRef.current &&
          tableContainerRef.current.contains(document.activeElement),
      ),
  });

  return (
    <TooltipProvider delayDuration={250}>
      <div className="flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground">
        <TopCommandBar
          searchInputRef={searchInputRef}
          onAddFiles={() => void openFilesDialog()}
          onAddFolder={() => void openFolderDialog()}
          onOpenBatch={() => setBatchOpen(true)}
          onOpenSettings={() => setSettingsOpen(true)}
          onOpenBackups={() => {
            setBackupFilterPath(null);
            setBackupsOpen(true);
          }}
          onOpenCompatibility={() => setCompatOpen(true)}
          onClearSession={handleClearSession}
        />

        <main className="min-h-0 flex-1 overflow-hidden">
          <PanelGroup direction="horizontal">
            <Panel defaultSize={63} minSize={38}>
              <TrackTable
                tableContainerRef={tableContainerRef}
                isDraggingOver={isDraggingOver}
                onAddFiles={() => void openFilesDialog()}
                onAddFolder={() => void openFolderDialog()}
                onPlayTrack={(tr) => void playTrackRef.current(tr)}
                onRevealTrack={(p) => void revealTrack(p)}
                onCopyPath={(p) => void copyPath(p)}
                onReloadTracks={(trs) => void reloadTracks(trs)}
                onCopyMetadata={copyMetadata}
                onPasteMetadata={pasteMetadata}
                onRemoveTracks={(trs) => void removeTracksFromSession(trs)}
                onRestoreBackupForTrack={(tr) => {
                  setBackupFilterPath(tr.path);
                  setBackupsOpen(true);
                }}
              />
            </Panel>

            <PanelResizeHandle className="w-1 bg-border transition-colors hover:bg-primary/60 cursor-col-resize" />

            <Panel defaultSize={37} minSize={26}>
              <InspectorPanel />
            </Panel>
          </PanelGroup>
        </main>

        <TransportBar
          onSaveAll={() => void saveAllChanges()}
          onRegisterPlayTrack={(fn) => {
            playTrackRef.current = fn;
          }}
          onRegisterTogglePlay={(fn) => {
            togglePlayRef.current = fn;
          }}
        />

        <BatchToolsModal open={batchOpen} onOpenChange={setBatchOpen} />
        <SettingsModal open={settingsOpen} onOpenChange={setSettingsOpen} />
        <BackupManagerModal
          open={backupsOpen}
          onOpenChange={setBackupsOpen}
          filterPath={backupFilterPath}
        />
        <CompatibilityMatrixModal
          open={compatOpen}
          onOpenChange={setCompatOpen}
        />

        <Toaster
          theme={theme}
          position="bottom-right"
          richColors
          closeButton
        />
      </div>
    </TooltipProvider>
  );
}

export default App;
