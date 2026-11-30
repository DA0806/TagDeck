import { useEffect, useState } from "react";
import { Crop, SlidersHorizontal } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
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
import { Slider, Switch } from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands, type ArtworkTransformResponse } from "@/services/tauriCommands";
import { useSettingsStore } from "@/stores/settingsStore";
import { formatBytes } from "@/utils/formatters";

interface ArtworkStudioModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  sourceBase64: string;
  sourceMime: string;
  sourceWidth: number | null;
  sourceHeight: number | null;
  sourceBytes: number;
  onApply: (result: ArtworkTransformResponse) => void;
}

export function ArtworkStudioModal({
  open,
  onOpenChange,
  sourceBase64,
  sourceMime,
  sourceWidth,
  sourceHeight,
  sourceBytes,
  onApply,
}: ArtworkStudioModalProps) {
  const t = useTranslation();
  const defaultSize = useSettingsStore((s) => s.settings.defaultArtworkSize);

  const [cropSquare, setCropSquare] = useState(true);
  const [targetSize, setTargetSize] = useState<string>(String(defaultSize));
  const [outputFormat, setOutputFormat] = useState<"jpeg" | "png">(
    sourceMime.includes("png") ? "png" : "jpeg",
  );
  const [jpegQuality, setJpegQuality] = useState(90);
  const [preview, setPreview] = useState<ArtworkTransformResponse | null>(null);
  const [processing, setProcessing] = useState(false);

  useEffect(() => {
    if (!open || !sourceBase64) return;
    let active = true;
    setProcessing(true);

    const parsedSize = targetSize === "original" ? null : Number(targetSize);
    tauriCommands
      .transformArtwork({
        dataBase64: sourceBase64,
        cropSquare,
        targetSize: parsedSize,
        outputFormat,
        jpegQuality,
      })
      .then((res) => {
        if (active) setPreview(res);
      })
      .catch((err) => {
        if (active) toast.error(`Transform preview failed: ${String(err)}`);
      })
      .finally(() => {
        if (active) setProcessing(false);
      });

    return () => {
      active = false;
    };
  }, [open, sourceBase64, cropSquare, targetSize, outputFormat, jpegQuality]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <SlidersHorizontal className="size-4 text-primary" />
            <span>{t.artwork.studioTitle}</span>
          </DialogTitle>
          <DialogDescription>
            Original: {sourceWidth ?? "?"}×{sourceHeight ?? "?"} ({formatBytes(sourceBytes)})
          </DialogDescription>
        </DialogHeader>

        <div className="grid grid-cols-1 gap-4 py-2 sm:grid-cols-[210px_1fr]">
          <div className="flex flex-col items-center gap-2">
            <div className="relative flex size-48 items-center justify-center overflow-hidden rounded-md border border-border bg-surface-elevated">
              {preview ? (
                <img
                  src={`data:${preview.mimeType};base64,${preview.dataBase64}`}
                  alt="Artwork Preview"
                  className="size-full object-contain"
                />
              ) : (
                <img
                  src={`data:${sourceMime};base64,${sourceBase64}`}
                  alt="Artwork Source"
                  className="size-full object-contain"
                />
              )}
            </div>
            {preview && (
              <div className="font-mono-tabular text-[11px] text-muted-foreground">
                {preview.width}×{preview.height} · {formatBytes(preview.byteSize)} ·{" "}
                {preview.mimeType.replace("image/", "").toUpperCase()}
              </div>
            )}
          </div>

          <div className="flex flex-col gap-3.5">
            <div className="flex items-center justify-between rounded-md border border-border bg-surface-elevated px-3 py-2">
              <div className="flex items-center gap-2">
                <Crop className="size-3.5 text-primary" />
                <span className="text-xs font-medium">{t.artwork.cropSquare}</span>
              </div>
              <Switch checked={cropSquare} onCheckedChange={setCropSquare} />
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.artwork.presetSize}
              </label>
              <Select value={targetSize} onValueChange={setTargetSize}>
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="original">{t.artwork.originalSize}</SelectItem>
                    <SelectItem value="500">500 × 500 px</SelectItem>
                    <SelectItem value="1000">1000 × 1000 px</SelectItem>
                    <SelectItem value="1400">1400 × 1400 px</SelectItem>
                    <SelectItem value="3000">3000 × 3000 px</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.artwork.format}
              </label>
              <Select
                value={outputFormat}
                onValueChange={(v) => setOutputFormat(v as "jpeg" | "png")}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="jpeg">JPEG (Best DJ/CDJ compatibility)</SelectItem>
                    <SelectItem value="png">PNG (Lossless)</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>

            {outputFormat === "jpeg" && (
              <div className="flex flex-col gap-2">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="font-medium text-muted-foreground">
                    {t.artwork.jpegQuality}
                  </span>
                  <span className="font-mono-tabular font-semibold">
                    {jpegQuality}%
                  </span>
                </div>
                <Slider
                  min={60}
                  max={100}
                  step={1}
                  value={[jpegQuality]}
                  onValueChange={([val]) => setJpegQuality(val ?? 90)}
                />
              </div>
            )}
          </div>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t.actions.cancel}
          </Button>
          <Button
            disabled={!preview || processing}
            onClick={() => {
              if (preview) {
                onApply(preview);
                onOpenChange(false);
              }
            }}
          >
            {t.artwork.applyTransform}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
