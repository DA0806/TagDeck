import { ShieldCheck } from "lucide-react";
import { toast } from "sonner";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import {
  formatBytes,
  formatDurationMs,
  formatSampleRate,
} from "@/utils/formatters";
import type { TrackRecord } from "@/types/track";

interface PropertiesTabProps {
  track: TrackRecord;
}

export function PropertiesTab({ track }: PropertiesTabProps) {
  const t = useTranslation();
  const replaceTrack = useLibraryStore((s) => s.replaceTrack);
  const p = track.properties;

  const supportsId3Conversion =
    (p.format === "mp3" || p.format === "wav" || p.format === "aiff") &&
    !track.isReadOnlyFile;

  const handleConvertId3 = async (target: "v23" | "v24") => {
    try {
      const res = await tauriCommands.convertId3Version(
        track.id,
        track.path,
        target,
        p.modifiedAtMs,
      );
      if (res.success && res.updatedTrack) {
        replaceTrack(res.updatedTrack);
        toast.success(`Converted tags to ID3${target === "v23" ? "v2.3" : "v2.4"}`);
      } else {
        toast.error(res.errorMessage ?? "Conversion failed");
      }
    } catch (err) {
      toast.error(`Conversion failed: ${String(err)}`);
    }
  };

  const rows: Array<{ label: string; value: string; mono?: boolean }> = [
    {
      label: t.inspector.properties.duration,
      value: formatDurationMs(p.durationMs),
      mono: true,
    },
    {
      label: t.inspector.properties.format,
      value: p.format.toUpperCase(),
      mono: true,
    },
    { label: t.inspector.properties.codec, value: p.codec },
    {
      label: t.inspector.properties.bitrate,
      value: p.bitrateKbps ? `${p.bitrateKbps} kbps` : "—",
      mono: true,
    },
    {
      label: t.inspector.properties.sampleRate,
      value: formatSampleRate(p.sampleRateHz),
      mono: true,
    },
    {
      label: t.inspector.properties.bitDepth,
      value: p.bitDepth ? `${p.bitDepth}-bit` : "—",
      mono: true,
    },
    {
      label: t.inspector.properties.channels,
      value: p.channels ? `${p.channels} ch` : "—",
      mono: true,
    },
    {
      label: t.inspector.properties.fileSize,
      value: formatBytes(p.fileSizeBytes),
      mono: true,
    },
    {
      label: t.inspector.properties.tagVersion,
      value: p.tagVersion ?? "None",
      mono: true,
    },
    {
      label: t.inspector.properties.modifiedAt,
      value: p.modifiedAtMs
        ? new Date(p.modifiedAtMs).toLocaleString()
        : "—",
      mono: true,
    },
    { label: t.inspector.properties.path, value: track.path, mono: true },
  ];

  return (
    <div className="flex flex-col gap-3">
      {p.hasProtectedDjData && (
        <div className="flex flex-col gap-1.5 rounded-md border border-success/35 bg-success/10 p-2.5">
          <div className="flex items-center gap-1.5 text-xs font-semibold text-success">
            <ShieldCheck className="size-4" />
            <span>{t.inspector.properties.protectedDjData}</span>
          </div>
          <div className="flex flex-wrap gap-1">
            {p.protectedSummary.map((item) => (
              <Badge key={item} variant="secondary">
                {item}
              </Badge>
            ))}
          </div>
        </div>
      )}

      <div className="divide-y divide-border rounded-md border border-border bg-surface-elevated">
        {rows.map((r) => (
          <div
            key={r.label}
            className="grid grid-cols-[120px_1fr] items-start gap-2 px-2.5 py-1.5 text-[11px]"
          >
            <span className="text-muted-foreground">{r.label}</span>
            <span
              className={
                r.mono
                  ? "font-mono-tabular break-all text-foreground"
                  : "break-all text-foreground"
              }
            >
              {r.value}
            </span>
          </div>
        ))}
      </div>

      {supportsId3Conversion && (
        <div className="flex flex-col gap-2 rounded-md border border-border bg-surface-elevated p-2.5">
          <span className="text-[11px] font-semibold text-foreground">
            {t.inspector.properties.convertId3} ({p.id3v2Version ?? "None"})
          </span>
          <div className="flex flex-wrap gap-1.5">
            <Button
              size="sm"
              variant="outline"
              disabled={p.id3v2Version === "v2.3"}
              onClick={() => void handleConvertId3("v23")}
            >
              {t.inspector.properties.convertToV23}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={p.id3v2Version === "v2.4"}
              onClick={() => void handleConvertId3("v24")}
            >
              {t.inspector.properties.convertToV24}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
