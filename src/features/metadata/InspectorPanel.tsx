import { useMemo } from "react";
import {
  AlertTriangle,
  Disc3,
  ShieldCheck,
  Sparkles,
  Star,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useTranslation } from "@/i18n/useTranslation";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTapBpm } from "@/hooks/useTapBpm";
import {
  formatKeyInNotation,
  getAllKeyConversions,
  getCamelotBadgeStyle,
} from "@/utils/musicalKey";
import { validateBpm, validateIsrc, validatePositiveInt } from "@/utils/validation";
import { ArtworkPanel } from "@/features/artwork/ArtworkPanel";
import {
  BooleanFieldControl,
  FieldControl,
  resolveSelectionField,
} from "./FieldControl";
import { RawTagsTab } from "./RawTagsTab";
import { PropertiesTab } from "./PropertiesTab";
import { cn } from "@/lib/utils";

export function InspectorPanel() {
  const t = useTranslation();
  const tracks = useLibraryStore((s) => s.tracks);
  const selectedIds = useLibraryStore((s) => s.selectedIds);
  const drafts = useEditorStore((s) => s.drafts);
  const setFieldForTracks = useEditorStore((s) => s.setFieldForTracks);
  const keyStorageNotation = useSettingsStore(
    (s) => s.settings.keyStorageNotation,
  );

  const tracksById = useMemo(
    () => new Map(tracks.map((tr) => [tr.id, tr])),
    [tracks],
  );
  const selectedTracks = useMemo(
    () => selectedIds.map((id) => tracksById.get(id)).filter((x): x is NonNullable<typeof x> => Boolean(x)),
    [selectedIds, tracksById],
  );

  const primaryTrack = selectedTracks[0] ?? null;
  const isMulti = selectedTracks.length > 1;
  const isReadOnly =
    selectedTracks.length > 0 &&
    selectedTracks.every(
      (tr) =>
        tr.isReadOnlyFile ||
        tr.status === "readonly" ||
        tr.status === "corrupted" ||
        tr.status === "unsupported",
    );

  const bpmSummary = resolveSelectionField(selectedTracks, "bpm", drafts);
  const keySummary = resolveSelectionField(selectedTracks, "musicalKey", drafts);
  const ratingSummary = resolveSelectionField(selectedTracks, "rating", drafts);
  const yearSummary = resolveSelectionField(selectedTracks, "year", drafts);
  const isrcSummary = resolveSelectionField(selectedTracks, "isrc", drafts);

  const tapBpm = useTapBpm((bpm) => {
    if (selectedTracks.length === 0 || isReadOnly) return;
    setFieldForTracks(
      selectedTracks.map((tr) => tr.id),
      "bpm",
      { action: "set", value: bpm },
      tracksById,
    );
  });

  if (!primaryTrack) {
    return (
      <aside className="flex h-full flex-col items-center justify-center gap-2 bg-surface p-6 text-center">
        <Disc3 className="size-8 text-muted-foreground/50" />
        <h3 className="text-xs font-semibold text-foreground">
          {t.inspector.noSelectionTitle}
        </h3>
        <p className="max-w-xs text-[11px] leading-relaxed text-muted-foreground">
          {t.inspector.noSelectionDesc}
        </p>
      </aside>
    );
  }

  const keyConversions = getAllKeyConversions(keySummary.value);
  const hasMp4Selected = selectedTracks.some(
    (tr) => tr.properties.format === "m4a" || tr.properties.format === "alac",
  );
  const bpmHasDecimals =
    bpmSummary.value !== null && Math.abs(bpmSummary.value % 1) > 0.001;

  const bpmValidation =
    bpmSummary.value !== null
      ? validateBpm(String(bpmSummary.value)).error
      : null;
  const yearValidation =
    yearSummary.value !== null
      ? validatePositiveInt(String(yearSummary.value), 1000, 9999).error
      : null;
  const isrcValidation =
    isrcSummary.value !== null ? validateIsrc(String(isrcSummary.value)).error : null;

  const adjustBpm = (factor: number) => {
    if (isReadOnly || bpmSummary.value === null) return;
    const next = Math.round(bpmSummary.value * factor * 100) / 100;
    if (next >= 1 && next <= 999.99) {
      setFieldForTracks(
        selectedTracks.map((tr) => tr.id),
        "bpm",
        { action: "set", value: next },
        tracksById,
      );
    }
  };

  return (
    <aside className="flex h-full flex-col bg-surface select-none">
      {/* Inspector Header */}
      <div className="flex items-center justify-between gap-2 border-b border-border px-3 py-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <h2 className="truncate text-xs font-semibold text-foreground">
              {isMulti
                ? `${t.inspector.multiSelectionTitle} (${selectedTracks.length})`
                : primaryTrack.metadata.title || primaryTrack.fileName}
            </h2>
            {primaryTrack.properties.hasProtectedDjData && (
              <span
                title={primaryTrack.properties.protectedSummary.join("\n")}
                className="inline-flex shrink-0"
              >
                <ShieldCheck className="size-3.5 text-success" />
              </span>
            )}
          </div>
          <p className="truncate text-[11px] text-muted-foreground">
            {isMulti
              ? t.inspector.multiSelectionDesc
              : `${primaryTrack.metadata.artist || "Unknown Artist"} · ${primaryTrack.properties.format.toUpperCase()}`}
          </p>
        </div>
        {isReadOnly && (
          <Badge variant="warning">{t.library.readonlyBadge}</Badge>
        )}
      </div>

      {/* Embedded Artwork Editor */}
      <ArtworkPanel
        primaryTrack={primaryTrack}
        selectedTracks={selectedTracks}
        readOnly={isReadOnly}
      />

      {/* Category Tabs */}
      <Tabs defaultValue="basic" className="flex min-h-0 flex-1 flex-col">
        <div className="border-b border-border px-3 py-1.5">
          <TabsList className="w-full justify-start overflow-x-auto">
            <TabsTrigger value="basic">{t.inspector.tabs.basic}</TabsTrigger>
            <TabsTrigger value="dj">{t.inspector.tabs.dj}</TabsTrigger>
            <TabsTrigger value="credits">{t.inspector.tabs.credits}</TabsTrigger>
            <TabsTrigger value="lyrics">{t.inspector.tabs.lyrics}</TabsTrigger>
            {!isMulti && (
              <>
                <TabsTrigger value="raw">{t.inspector.tabs.raw}</TabsTrigger>
                <TabsTrigger value="properties">
                  {t.inspector.tabs.properties}
                </TabsTrigger>
              </>
            )}
          </TabsList>
        </div>

        <div className="flex-1 overflow-y-auto p-3">
          {/* BASIC TAB */}
          <TabsContent value="basic" className="flex flex-col gap-2.5">
            <FieldControl
              field="title"
              label={t.inspector.fields.title}
              tracks={selectedTracks}
              tracksById={tracksById}
              readOnly={isReadOnly}
            />
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="artist"
                label={t.inspector.fields.artist}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="albumArtist"
                label={t.inspector.fields.albumArtist}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="album"
                label={t.inspector.fields.album}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="genre"
                label={t.inspector.fields.genre}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="year"
                label={t.inspector.fields.year}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                validationError={yearValidation}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="releaseDate"
                label={t.inspector.fields.releaseDate}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                placeholder="YYYY-MM-DD"
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-4 gap-2">
              <FieldControl
                field="trackNumber"
                label={t.inspector.fields.trackNumber}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                readOnly={isReadOnly}
              />
              <FieldControl
                field="totalTracks"
                label={t.inspector.fields.totalTracks}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                readOnly={isReadOnly}
              />
              <FieldControl
                field="discNumber"
                label={t.inspector.fields.discNumber}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                readOnly={isReadOnly}
              />
              <FieldControl
                field="totalDiscs"
                label={t.inspector.fields.totalDiscs}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="subtitle"
                label={t.inspector.fields.subtitle}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="composer"
                label={t.inspector.fields.composer}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <BooleanFieldControl
              field="compilation"
              label={t.inspector.fields.compilation}
              tracks={selectedTracks}
              tracksById={tracksById}
              readOnly={isReadOnly}
            />
            <FieldControl
              field="comments"
              label={t.inspector.fields.comments}
              tracks={selectedTracks}
              tracksById={tracksById}
              multiline
              readOnly={isReadOnly}
            />
          </TabsContent>

          {/* DJ TAB */}
          <TabsContent value="dj" className="flex flex-col gap-3">
            {/* BPM + Tools */}
            <div className="flex flex-col gap-1.5 rounded-md border border-border bg-surface-elevated p-2.5">
              <FieldControl
                field="bpm"
                label={t.inspector.fields.bpm}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                parseNumber="float"
                placeholder="128.0"
                validationError={bpmValidation}
                readOnly={isReadOnly}
                extraRight={
                  <div className="flex items-center gap-1">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={isReadOnly || bpmSummary.value === null}
                      onClick={() => adjustBpm(2)}
                      className="h-5 px-1.5 text-[10px]"
                    >
                      {t.inspector.bpmTools.double}
                    </Button>
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={isReadOnly || bpmSummary.value === null}
                      onClick={() => adjustBpm(0.5)}
                      className="h-5 px-1.5 text-[10px]"
                    >
                      {t.inspector.bpmTools.half}
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={isReadOnly}
                      onClick={tapBpm.tap}
                      className="h-5 px-2 text-[10px]"
                    >
                      {t.inspector.bpmTools.tap}
                      {tapBpm.tapCount > 1 ? ` (${tapBpm.tapCount})` : ""}
                    </Button>
                  </div>
                }
              />
              {hasMp4Selected && bpmHasDecimals && (
                <div className="flex items-center gap-1.5 text-[10px] text-warning">
                  <AlertTriangle className="size-3 shrink-0" />
                  <span>{t.inspector.bpmTools.mp4Warning}</span>
                </div>
              )}
            </div>

            {/* Harmonic Key + Live Bidirectional Conversions */}
            <div className="flex flex-col gap-2 rounded-md border border-border bg-surface-elevated p-2.5">
              <FieldControl
                field="musicalKey"
                label={t.inspector.fields.musicalKey}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                placeholder="Am, 8A, or 1m"
                readOnly={isReadOnly}
              />
              {keyConversions.recognized && (
                <div className="flex flex-wrap items-center justify-between gap-1.5 text-[10px]">
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={isReadOnly}
                      onClick={() =>
                        setFieldForTracks(
                          selectedTracks.map((tr) => tr.id),
                          "musicalKey",
                          { action: "set", value: keyConversions.traditional },
                          tracksById,
                        )
                      }
                      className="rounded border border-border bg-surface px-1.5 py-0.5 font-mono-tabular hover:border-primary cursor-pointer"
                    >
                      {t.inspector.keyTools.traditional}:{" "}
                      <strong>{keyConversions.traditional}</strong>
                    </button>
                    <button
                      type="button"
                      disabled={isReadOnly}
                      style={getCamelotBadgeStyle(keyConversions.camelot) ?? undefined}
                      onClick={() =>
                        setFieldForTracks(
                          selectedTracks.map((tr) => tr.id),
                          "musicalKey",
                          { action: "set", value: keyConversions.camelot },
                          tracksById,
                        )
                      }
                      className="rounded border px-1.5 py-0.5 font-mono-tabular font-semibold cursor-pointer"
                    >
                      {keyConversions.camelot}
                    </button>
                    <button
                      type="button"
                      disabled={isReadOnly}
                      onClick={() =>
                        setFieldForTracks(
                          selectedTracks.map((tr) => tr.id),
                          "musicalKey",
                          { action: "set", value: keyConversions.openKey },
                          tracksById,
                        )
                      }
                      className="rounded border border-border bg-surface px-1.5 py-0.5 font-mono-tabular hover:border-primary cursor-pointer"
                    >
                      Open: <strong>{keyConversions.openKey}</strong>
                    </button>
                  </div>
                  <span className="text-muted-foreground">
                    {t.inspector.keyTools.storedAs}:{" "}
                    <strong className="font-mono-tabular text-foreground">
                      {formatKeyInNotation(keySummary.value, keyStorageNotation)}
                    </strong>
                  </span>
                </div>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="mixName"
                label={t.inspector.fields.mixName}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="trackVersion"
                label={t.inspector.fields.trackVersion}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>

            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="remixer"
                label={t.inspector.fields.remixer}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="recordLabel"
                label={t.inspector.fields.recordLabel}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>

            <div className="grid grid-cols-3 gap-2">
              <FieldControl
                field="catalogNumber"
                label={t.inspector.fields.catalogNumber}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
              <FieldControl
                field="energyLevel"
                label={t.inspector.fields.energyLevel}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                inputType="number"
                parseNumber="int"
                placeholder="1-10"
                readOnly={isReadOnly}
              />
              <FieldControl
                field="mood"
                label={t.inspector.fields.mood}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>

            {/* Interactive 5-Star Rating */}
            <div className="flex items-center justify-between rounded-md border border-border bg-surface-elevated px-2.5 py-1.5">
              <span className="text-[11px] font-medium text-muted-foreground">
                {t.inspector.fields.rating}
              </span>
              <div className="flex items-center gap-1">
                {[1, 2, 3, 4, 5].map((star) => {
                  const active =
                    !ratingSummary.isMixed &&
                    ratingSummary.value !== null &&
                    ratingSummary.value >= star;
                  return (
                    <button
                      key={star}
                      type="button"
                      disabled={isReadOnly}
                      aria-label={`${star} stars`}
                      onClick={() =>
                        setFieldForTracks(
                          selectedTracks.map((tr) => tr.id),
                          "rating",
                          ratingSummary.value === star
                            ? { action: "clear" }
                            : { action: "set", value: star },
                          tracksById,
                        )
                      }
                      className="p-0.5 cursor-pointer disabled:opacity-40"
                    >
                      <Star
                        className={cn(
                          "size-4 transition-colors",
                          active
                            ? "fill-warning text-warning"
                            : "text-muted-foreground/50 hover:text-warning",
                        )}
                      />
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="grouping"
                label={t.inspector.fields.grouping}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="customDjTags"
                label={t.inspector.fields.customDjTags}
                tracks={selectedTracks}
                tracksById={tracksById}
                placeholder="Peak Hour, Vocal, Acid"
                readOnly={isReadOnly}
              />
            </div>

            <FieldControl
              field="trackNotes"
              label={t.inspector.fields.trackNotes}
              tracks={selectedTracks}
              tracksById={tracksById}
              multiline
              readOnly={isReadOnly}
            />
          </TabsContent>

          {/* CREDITS & PUBLISHING TAB */}
          <TabsContent value="credits" className="flex flex-col gap-2.5">
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="producer"
                label={t.inspector.fields.producer}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="lyricist"
                label={t.inspector.fields.lyricist}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="engineer"
                label={t.inspector.fields.engineer}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="publisher"
                label={t.inspector.fields.publisher}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <FieldControl
              field="copyright"
              label={t.inspector.fields.copyright}
              tracks={selectedTracks}
              tracksById={tracksById}
              readOnly={isReadOnly}
            />
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="isrc"
                label={t.inspector.fields.isrc}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                validationError={isrcValidation}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="barcode"
                label={t.inspector.fields.barcode}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <FieldControl
                field="originalArtist"
                label={t.inspector.fields.originalArtist}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
              <FieldControl
                field="originalAlbum"
                label={t.inspector.fields.originalAlbum}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <div className="grid grid-cols-3 gap-2">
              <FieldControl
                field="originalReleaseDate"
                label={t.inspector.fields.originalReleaseDate}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
              <FieldControl
                field="language"
                label={t.inspector.fields.language}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                placeholder="eng / spa"
                readOnly={isReadOnly}
              />
              <FieldControl
                field="website"
                label={t.inspector.fields.website}
                tracks={selectedTracks}
                tracksById={tracksById}
                readOnly={isReadOnly}
              />
            </div>
            <div className="flex flex-col gap-2 rounded-md border border-border bg-surface-elevated p-2.5">
              <span className="flex items-center gap-1.5 text-[11px] font-semibold text-muted-foreground">
                <Sparkles className="size-3 text-primary" />
                MusicBrainz Identifiers
              </span>
              <FieldControl
                field="musicbrainzTrackId"
                label={t.inspector.fields.musicbrainzTrackId}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
              <FieldControl
                field="musicbrainzAlbumId"
                label={t.inspector.fields.musicbrainzAlbumId}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
              <FieldControl
                field="musicbrainzArtistId"
                label={t.inspector.fields.musicbrainzArtistId}
                tracks={selectedTracks}
                tracksById={tracksById}
                mono
                readOnly={isReadOnly}
              />
            </div>
          </TabsContent>

          {/* LYRICS TAB */}
          <TabsContent value="lyrics" className="flex flex-col gap-3">
            <FieldControl
              field="lyrics"
              label={t.inspector.fields.lyrics}
              tracks={selectedTracks}
              tracksById={tracksById}
              multiline
              readOnly={isReadOnly}
            />
            <FieldControl
              field="syncedLyrics"
              label={t.inspector.fields.syncedLyrics}
              tracks={selectedTracks}
              tracksById={tracksById}
              multiline
              mono
              placeholder="[00:12.50] First synchronized lyric line"
              readOnly={isReadOnly}
            />
          </TabsContent>

          {/* RAW TAGS TAB */}
          {!isMulti && (
            <TabsContent value="raw">
              <RawTagsTab track={primaryTrack} readOnly={isReadOnly} />
            </TabsContent>
          )}

          {/* AUDIO PROPERTIES TAB */}
          {!isMulti && (
            <TabsContent value="properties">
              <PropertiesTab track={primaryTrack} />
            </TabsContent>
          )}
        </div>
      </Tabs>
    </aside>
  );
}
