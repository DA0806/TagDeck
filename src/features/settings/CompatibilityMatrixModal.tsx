import { Grid2x2Check } from "lucide-react";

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
import { useSettingsStore } from "@/stores/settingsStore";
import type { AudioFormat, MetadataFieldKey } from "@/types/metadata";
import type { FieldCapabilityInfo, FormatCapabilityMatrix } from "@/types/settings";

const DISPLAY_FORMATS: AudioFormat[] = [
  "mp3",
  "flac",
  "wav",
  "aiff",
  "m4a",
  "alac",
  "ogg",
  "opus",
  "aac",
];

const DISPLAY_FIELDS: Array<{ key: MetadataFieldKey; label: string }> = [
  { key: "title", label: "Title" },
  { key: "artist", label: "Artist" },
  { key: "album", label: "Album" },
  { key: "bpm", label: "BPM" },
  { key: "musicalKey", label: "Key" },
  { key: "recordLabel", label: "Label" },
  { key: "energyLevel", label: "Energy" },
  { key: "rating", label: "Rating" },
  { key: "isrc", label: "ISRC" },
  { key: "lyrics", label: "Lyrics" },
  { key: "syncedLyrics", label: "Synced Lyrics" },
  { key: "artwork", label: "Artwork" },
];

function cap(
  level: FieldCapabilityInfo["level"],
  targetTag: string,
  note: string | null = null,
): FieldCapabilityInfo {
  return { level, targetTag, note };
}

function buildStaticFallbackMatrix(): FormatCapabilityMatrix {
  const id3 = (isWav: boolean) => ({
    title: cap("supported", isWav ? "ID3v2 TIT2 + RIFF INAM" : "ID3v2 TIT2"),
    artist: cap("supported", isWav ? "ID3v2 TPE1 + RIFF IART" : "ID3v2 TPE1"),
    album: cap("supported", isWav ? "ID3v2 TALB + RIFF IPRD" : "ID3v2 TALB"),
    bpm: cap(isWav ? "partial" : "supported", "ID3v2 TBPM"),
    musicalKey: cap(isWav ? "partial" : "supported", "ID3v2 TKEY"),
    recordLabel: cap("partial", "ID3v2 TPUB", "Shares TPUB frame with Publisher"),
    energyLevel: cap("partial", "ID3v2 TXXX:ENERGYLEVEL"),
    rating: cap("partial", "ID3v2 POPM", "1-5 stars; preserves play counter"),
    isrc: cap(isWav ? "partial" : "supported", "ID3v2 TSRC"),
    lyrics: cap(isWav ? "partial" : "supported", "ID3v2 USLT"),
    syncedLyrics: cap("partial", "ID3v2 SYLT", "LRC timestamps in SYLT"),
    artwork: cap(isWav ? "partial" : "supported", "ID3v2 APIC"),
  });

  const vorbis = (label: string) => ({
    title: cap("supported", `${label} TITLE`),
    artist: cap("supported", `${label} ARTIST`),
    album: cap("supported", `${label} ALBUM`),
    bpm: cap("supported", `${label} BPM`),
    musicalKey: cap("supported", `${label} INITIALKEY`),
    recordLabel: cap("supported", `${label} LABEL`),
    energyLevel: cap("partial", `${label} ENERGYLEVEL`),
    rating: cap("partial", `${label} RATING`, "20..100 integer scale"),
    isrc: cap("supported", `${label} ISRC`),
    lyrics: cap("supported", `${label} LYRICS`),
    syncedLyrics: cap("partial", `${label} SYNCEDLYRICS`, "LRC text block"),
    artwork: cap(
      "supported",
      label === "FLAC" ? "FLAC PICTURE Block" : "Vorbis METADATA_BLOCK_PICTURE",
    ),
  });

  const mp4 = {
    title: cap("supported", "MP4 ©nam"),
    artist: cap("supported", "MP4 ©ART"),
    album: cap("supported", "MP4 ©alb"),
    bpm: cap("partial", "MP4 tmpo", "Rounded to integer on save"),
    musicalKey: cap("partial", "MP4 ----:com.apple.iTunes:initialkey"),
    recordLabel: cap("partial", "MP4 ----:com.apple.iTunes:LABEL"),
    energyLevel: cap("partial", "MP4 ----:com.apple.iTunes:ENERGYLEVEL"),
    rating: cap("partial", "MP4 ----:com.apple.iTunes:RATING"),
    isrc: cap("partial", "MP4 ----:com.apple.iTunes:ISRC"),
    lyrics: cap("supported", "MP4 ©lyr"),
    syncedLyrics: cap("partial", "MP4 ----:com.apple.iTunes:SYNCEDLYRICS"),
    artwork: cap("supported", "MP4 covr"),
  };

  const roAac = Object.fromEntries(
    DISPLAY_FIELDS.map((f) => [
      f.key,
      cap("readonly", "ADTS Stream (No Container)", "Remux to .m4a for full tag editing"),
    ]),
  );

  return {
    mp3: id3(false),
    aiff: id3(false),
    wav: id3(true),
    flac: vorbis("FLAC"),
    ogg: vorbis("OGG"),
    opus: vorbis("Opus"),
    m4a: mp4,
    alac: mp4,
    aac: roAac,
  } as FormatCapabilityMatrix;
}

const FALLBACK_MATRIX = buildStaticFallbackMatrix();

interface CompatibilityMatrixModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function CompatibilityMatrixModal({
  open,
  onOpenChange,
}: CompatibilityMatrixModalProps) {
  const t = useTranslation();
  const capabilities = useSettingsStore((s) => s.capabilities) ?? FALLBACK_MATRIX;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-4xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Grid2x2Check className="size-4 text-primary" />
            <span>{t.topBar.compatibility}</span>
          </DialogTitle>
          <DialogDescription>
            Exact tag container mapping and write support per audio format.
          </DialogDescription>
        </DialogHeader>

        <div className="max-h-[60vh] overflow-auto rounded-md border border-border bg-surface-elevated">
            <table className="w-full border-collapse text-[11px]">
              <thead className="sticky top-0 bg-surface border-b border-border">
                <tr>
                  <th className="px-2.5 py-2 text-left font-semibold">Field</th>
                  {DISPLAY_FORMATS.map((fmt) => (
                    <th
                      key={fmt}
                      className="px-2 py-2 text-center font-mono-tabular uppercase"
                    >
                      {fmt}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {DISPLAY_FIELDS.map((f) => (
                  <tr key={f.key}>
                    <td className="px-2.5 py-1.5 font-medium text-foreground">
                      {f.label}
                    </td>
                    {DISPLAY_FORMATS.map((fmt) => {
                      const info = capabilities[fmt]?.[f.key];
                      if (!info) return <td key={fmt} />;
                      return (
                        <td
                          key={fmt}
                          title={`${info.targetTag}${info.note ? ` — ${info.note}` : ""}`}
                          className="px-1.5 py-1.5 text-center"
                        >
                          {info.level === "supported" && (
                            <Badge variant="success">Full</Badge>
                          )}
                          {info.level === "partial" && (
                            <Badge variant="warning">Partial</Badge>
                          )}
                          {info.level === "readonly" && (
                            <Badge variant="outline">RO</Badge>
                          )}
                          {info.level === "unsupported" && (
                            <Badge variant="destructive">—</Badge>
                          )}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

        <DialogFooter>
          <Button onClick={() => onOpenChange(false)}>{t.actions.close}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
