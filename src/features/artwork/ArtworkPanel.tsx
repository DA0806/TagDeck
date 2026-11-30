import React, { useEffect, useMemo, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ChevronLeft,
  ChevronRight,
  ClipboardPaste,
  CopyCheck,
  Download,
  ImagePlus,
  SlidersHorizontal,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useEditorStore } from "@/stores/editorStore";
import type { ArtworkItem, PictureTypeName } from "@/types/metadata";
import type { TrackRecord } from "@/types/track";
import { formatBytes } from "@/utils/formatters";
import { ArtworkStudioModal } from "./ArtworkStudioModal";

const PICTURE_TYPES: Array<{ value: PictureTypeName; label: string }> = [
  { value: "CoverFront", label: "Front Cover" },
  { value: "CoverBack", label: "Back Cover" },
  { value: "Media", label: "Media / Vinyl" },
  { value: "Artist", label: "Artist" },
  { value: "LeadArtist", label: "Lead Artist" },
  { value: "BandLogo", label: "Label / Band Logo" },
  { value: "Other", label: "Other" },
];

interface ArtworkPanelProps {
  primaryTrack: TrackRecord;
  selectedTracks: TrackRecord[];
  readOnly: boolean;
}

export function ArtworkPanel({
  primaryTrack,
  selectedTracks,
  readOnly,
}: ArtworkPanelProps) {
  const t = useTranslation();
  const drafts = useEditorStore((s) => s.drafts);
  const setArtworkOp = useEditorStore((s) => s.setArtworkOp);

  const [diskArtworks, setDiskArtworks] = useState<ArtworkItem[]>([]);
  const [activeIndex, setActiveIndex] = useState(0);
  const [studioOpen, setStudioOpen] = useState(false);

  useEffect(() => {
    let active = true;
    setActiveIndex(0);
    if (primaryTrack.status === "corrupted" || primaryTrack.artworkCount === 0) {
      setDiskArtworks([]);
      return;
    }

    tauriCommands
      .getTrackArtworks(primaryTrack.path)
      .then((items) => {
        if (active) setDiskArtworks(items);
      })
      .catch(() => {
        if (active) setDiskArtworks([]);
      });

    return () => {
      active = false;
    };
  }, [primaryTrack.id, primaryTrack.path, primaryTrack.artworkCount, primaryTrack.status]);

  const draftOp = drafts[primaryTrack.id]?.artworkOp;

  const effectiveArtworks = useMemo<ArtworkItem[]>(() => {
    if (!draftOp || draftOp.op === "keep") {
      return diskArtworks;
    }
    if (draftOp.op === "clearAll") {
      return [];
    }
    if (draftOp.op === "replaceAll" && draftOp.items) {
      return draftOp.items.map((item, idx) => ({
        index: idx,
        pictureType: item.pictureType,
        mimeType: item.mimeType,
        width: null,
        height: null,
        byteSize: Math.round((item.dataBase64.length * 3) / 4),
        description: item.description,
        dataBase64: item.dataBase64,
      }));
    }
    if (draftOp.op === "setFront" && draftOp.dataBase64) {
      const picType = draftOp.pictureType ?? "CoverFront";
      const rest = diskArtworks.filter((a) => a.pictureType !== picType);
      const next: ArtworkItem = {
        index: 0,
        pictureType: picType,
        mimeType: draftOp.mimeType ?? "image/jpeg",
        width: null,
        height: null,
        byteSize: Math.round((draftOp.dataBase64.length * 3) / 4),
        description: draftOp.description ?? null,
        dataBase64: draftOp.dataBase64,
      };
      return [next, ...rest];
    }
    if (draftOp.op === "removeAt" && draftOp.index !== undefined) {
      return diskArtworks.filter((_, idx) => idx !== draftOp.index);
    }
    return diskArtworks;
  }, [diskArtworks, draftOp]);

  const currentArt =
    effectiveArtworks[Math.min(activeIndex, Math.max(0, effectiveArtworks.length - 1))] ??
    null;

  const applyImageToTracks = (
    targetIds: string[],
    mimeType: string,
    dataBase64: string,
    pictureType: PictureTypeName = "CoverFront",
  ) => {
    setArtworkOp(targetIds, {
      op: "setFront",
      pictureType,
      mimeType,
      description: null,
      dataBase64,
    });
  };

  const handleImportImage = async () => {
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp"] }],
    });
    if (!selected || Array.isArray(selected)) return;
    try {
      const info = await tauriCommands.readImageFile(selected);
      applyImageToTracks(
        selectedTracks.map((tr) => tr.id),
        info.mimeType,
        info.dataBase64,
      );
      toast.success("Artwork staged in draft");
    } catch (err) {
      toast.error(`Image import failed: ${String(err)}`);
    }
  };

  const handlePasteFromClipboard = async () => {
    try {
      const items = await navigator.clipboard.read();
      for (const item of items) {
        const imageType = item.types.find((type) => type.startsWith("image/"));
        if (imageType) {
          const blob = await item.getType(imageType);
          const buffer = await blob.arrayBuffer();
          const bytes = new Uint8Array(buffer);
          let binary = "";
          for (let i = 0; i < bytes.length; i += 1) {
            binary += String.fromCharCode(bytes[i]);
          }
          const b64 = btoa(binary);
          const info = await tauriCommands.inspectImageBytes(b64);
          applyImageToTracks(
            selectedTracks.map((tr) => tr.id),
            info.mimeType,
            info.dataBase64,
          );
          toast.success("Pasted artwork from clipboard");
          return;
        }
      }
      toast.info("No image found in clipboard");
    } catch (err) {
      toast.error(`Clipboard paste failed: ${String(err)}`);
    }
  };

  const handleDropImageFile = async (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (readOnly) return;
    const file = e.dataTransfer.files?.[0];
    if (!file || !file.type.startsWith("image/")) return;
    try {
      const buffer = await file.arrayBuffer();
      const bytes = new Uint8Array(buffer);
      let binary = "";
      for (let i = 0; i < bytes.length; i += 1) {
        binary += String.fromCharCode(bytes[i]);
      }
      const b64 = btoa(binary);
      const info = await tauriCommands.inspectImageBytes(b64);
      applyImageToTracks(
        selectedTracks.map((tr) => tr.id),
        info.mimeType,
        info.dataBase64,
      );
      toast.success("Dropped artwork staged");
    } catch (err) {
      toast.error(`Artwork drop failed: ${String(err)}`);
    }
  };

  const handleExport = async () => {
    if (!currentArt) return;
    const ext = currentArt.mimeType.includes("png") ? "png" : "jpg";
    const dest = await save({
      defaultPath: `cover.${ext}`,
      filters: [{ name: "Image", extensions: [ext] }],
    });
    if (!dest) return;
    try {
      await tauriCommands.exportArtworkFile(currentArt.dataBase64, dest);
      toast.success("Exported artwork");
    } catch (err) {
      toast.error(`Export failed: ${String(err)}`);
    }
  };

  const handleRemoveCurrent = () => {
    if (!currentArt) return;
    if (effectiveArtworks.length <= 1) {
      setArtworkOp(
        selectedTracks.map((tr) => tr.id),
        { op: "clearAll" },
      );
    } else {
      const remaining = effectiveArtworks.filter((_, i) => i !== activeIndex);
      setArtworkOp([primaryTrack.id], {
        op: "replaceAll",
        items: remaining.map((r) => ({
          pictureType: r.pictureType,
          mimeType: r.mimeType,
          description: r.description,
          dataBase64: r.dataBase64,
        })),
      });
      setActiveIndex(0);
    }
  };

  const handleChangePictureType = (nextType: PictureTypeName) => {
    if (!currentArt) return;
    const updated = effectiveArtworks.map((item, idx) =>
      idx === activeIndex ? { ...item, pictureType: nextType } : item,
    );
    setArtworkOp([primaryTrack.id], {
      op: "replaceAll",
      items: updated.map((u) => ({
        pictureType: u.pictureType,
        mimeType: u.mimeType,
        description: u.description,
        dataBase64: u.dataBase64,
      })),
    });
  };

  return (
    <div
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => void handleDropImageFile(e)}
      className="flex gap-3 border-b border-border bg-surface-elevated/40 p-3"
    >
      {/* Square Cover Box */}
      <div className="relative flex size-24 shrink-0 items-center justify-center overflow-hidden rounded-md border border-border bg-surface">
        {currentArt ? (
          <img
            src={`data:${currentArt.mimeType};base64,${currentArt.dataBase64}`}
            alt="Album Artwork"
            className="size-full object-cover"
          />
        ) : (
          <div className="flex flex-col items-center gap-1 px-2 text-center text-muted-foreground">
            <ImagePlus className="size-5 opacity-60" />
            <span className="text-[10px] leading-tight">{t.artwork.noArtwork}</span>
          </div>
        )}

        {effectiveArtworks.length > 1 && (
          <div className="absolute inset-x-1 bottom-1 flex items-center justify-between rounded bg-black/75 px-1 py-0.5 text-[10px] text-white">
            <button
              type="button"
              aria-label="Previous artwork"
              onClick={() =>
                setActiveIndex(
                  (i) => (i - 1 + effectiveArtworks.length) % effectiveArtworks.length,
                )
              }
              className="cursor-pointer hover:text-primary"
            >
              <ChevronLeft className="size-3" />
            </button>
            <span className="font-mono-tabular">
              {activeIndex + 1}/{effectiveArtworks.length}
            </span>
            <button
              type="button"
              aria-label="Next artwork"
              onClick={() =>
                setActiveIndex((i) => (i + 1) % effectiveArtworks.length)
              }
              className="cursor-pointer hover:text-primary"
            >
              <ChevronRight className="size-3" />
            </button>
          </div>
        )}
      </div>

      {/* Artwork Metadata & Controls */}
      <div className="flex min-w-0 flex-1 flex-col justify-between gap-1.5">
        <div className="flex items-center justify-between gap-2">
          {currentArt ? (
            <Select
              disabled={readOnly}
              value={currentArt.pictureType}
              onValueChange={(v) => handleChangePictureType(v as PictureTypeName)}
            >
              <SelectTrigger className="h-6 text-[11px]">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {PICTURE_TYPES.map((pt) => (
                    <SelectItem key={pt.value} value={pt.value}>
                      {pt.label}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          ) : (
            <span className="text-[11px] text-muted-foreground">
              {t.artwork.dropHint}
            </span>
          )}
        </div>

        {currentArt && (
          <div className="font-mono-tabular text-[10px] text-muted-foreground">
            {currentArt.width ?? "?"}×{currentArt.height ?? "?"} px ·{" "}
            {formatBytes(currentArt.byteSize)} ·{" "}
            {currentArt.mimeType.replace("image/", "").toUpperCase()}
          </div>
        )}

        <div className="flex flex-wrap items-center gap-1">
          <Button
            size="sm"
            variant="secondary"
            disabled={readOnly}
            onClick={() => void handleImportImage()}
            className="h-6 px-2 text-[10px]"
          >
            <ImagePlus data-icon="inline-start" />
            <span>{t.artwork.importImage}</span>
          </Button>

          <Button
            size="sm"
            variant="outline"
            disabled={readOnly}
            onClick={() => void handlePasteFromClipboard()}
            className="h-6 px-2 text-[10px]"
            title={t.artwork.pasteClipboard}
          >
            <ClipboardPaste />
          </Button>

          {currentArt && (
            <>
              <Button
                size="sm"
                variant="outline"
                disabled={readOnly}
                onClick={() => setStudioOpen(true)}
                className="h-6 px-2 text-[10px]"
                title={t.artwork.studioTitle}
              >
                <SlidersHorizontal />
              </Button>
              <Button
                size="sm"
                variant="outline"
                onClick={() => void handleExport()}
                className="h-6 px-2 text-[10px]"
                title={t.artwork.exportImage}
              >
                <Download />
              </Button>
              {selectedTracks.length > 1 && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={readOnly}
                  onClick={() => {
                    applyImageToTracks(
                      selectedTracks.map((tr) => tr.id),
                      currentArt.mimeType,
                      currentArt.dataBase64,
                      currentArt.pictureType,
                    );
                    toast.success(
                      `Applied cover to ${selectedTracks.length} selected tracks`,
                    );
                  }}
                  className="h-6 px-2 text-[10px]"
                  title={t.artwork.applyToSelected}
                >
                  <CopyCheck />
                </Button>
              )}
              <Button
                size="sm"
                variant="ghost"
                disabled={readOnly}
                onClick={handleRemoveCurrent}
                className="h-6 px-2 text-[10px] text-destructive hover:text-destructive"
                title={t.artwork.removeImage}
              >
                <Trash2 />
              </Button>
            </>
          )}
        </div>
      </div>

      {currentArt && (
        <ArtworkStudioModal
          open={studioOpen}
          onOpenChange={setStudioOpen}
          sourceBase64={currentArt.dataBase64}
          sourceMime={currentArt.mimeType}
          sourceWidth={currentArt.width}
          sourceHeight={currentArt.height}
          sourceBytes={currentArt.byteSize}
          onApply={(res) => {
            applyImageToTracks(
              selectedTracks.map((tr) => tr.id),
              res.mimeType,
              res.dataBase64,
              currentArt.pictureType,
            );
            toast.success("Transformed artwork staged in draft");
          }}
        />
      )}
    </div>
  );
}
