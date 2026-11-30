import React from "react";
import { Eraser, Info, Lock, RotateCcw } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Input, Textarea } from "@/components/ui/input";
import {
  Switch,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { useEditorStore } from "@/stores/editorStore";
import { useSettingsStore } from "@/stores/settingsStore";
import type {
  FieldSupportLevel,
  MetadataFieldKey,
  PatchValue,
  UnifiedMetadata,
} from "@/types/metadata";
import type { TrackRecord } from "@/types/track";
import { cn } from "@/lib/utils";

interface FieldSummary<T> {
  isMixed: boolean;
  isDirty: boolean;
  isCleared: boolean;
  value: T | null;
}

export function resolveSelectionField<K extends keyof UnifiedMetadata>(
  tracks: TrackRecord[],
  field: K,
  drafts: ReturnType<typeof useEditorStore.getState>["drafts"],
): FieldSummary<NonNullable<UnifiedMetadata[K]>> {
  let isDirty = false;
  let allCleared = true;
  const resolvedValues: Array<UnifiedMetadata[K]> = [];

  for (const tr of tracks) {
    const patch = drafts[tr.id]?.fields[field];
    if (patch && patch.action !== "keep") {
      isDirty = true;
    }
    if (patch?.action === "clear") {
      resolvedValues.push(null);
    } else if (patch?.action === "set") {
      allCleared = false;
      resolvedValues.push(patch.value as UnifiedMetadata[K]);
    } else {
      allCleared = false;
      resolvedValues.push(tr.metadata[field]);
    }
  }

  if (resolvedValues.length === 0) {
    return { isMixed: false, isDirty: false, isCleared: false, value: null };
  }

  const first = resolvedValues[0];
  const isMixed = resolvedValues.some((v) => v !== first);

  return {
    isMixed,
    isDirty,
    isCleared: allCleared && isDirty,
    value: isMixed ? null : (first as NonNullable<UnifiedMetadata[K]> | null),
  };
}

interface FieldControlProps {
  field: keyof UnifiedMetadata;
  capabilityKey?: MetadataFieldKey;
  label: string;
  tracks: TrackRecord[];
  tracksById: Map<string, TrackRecord>;
  multiline?: boolean;
  mono?: boolean;
  inputType?: "text" | "number";
  placeholder?: string;
  validationError?: string | null;
  parseNumber?: "int" | "float";
  readOnly?: boolean;
  extraRight?: React.ReactNode;
}

export function FieldControl({
  field,
  capabilityKey,
  label,
  tracks,
  tracksById,
  multiline = false,
  mono = false,
  inputType = "text",
  placeholder,
  validationError,
  parseNumber,
  readOnly = false,
  extraRight,
}: FieldControlProps) {
  const t = useTranslation();
  const drafts = useEditorStore((s) => s.drafts);
  const setFieldForTracks = useEditorStore((s) => s.setFieldForTracks);
  const capabilities = useSettingsStore((s) => s.capabilities);

  const trackIds = tracks.map((tr) => tr.id);
  const summary = resolveSelectionField(tracks, field, drafts);

  let worstCap: FieldSupportLevel = "supported";
  let capNote: string | null = null;
  let targetTag = "";
  const capField = (capabilityKey ?? field) as MetadataFieldKey;

  if (capabilities && tracks.length > 0) {
    for (const tr of tracks) {
      const info = capabilities[tr.properties.format]?.[capField];
      if (!info) continue;
      if (!targetTag) targetTag = info.targetTag;
      if (info.level === "unsupported") {
        worstCap = "unsupported";
        capNote = info.note ?? `Unsupported in ${tr.properties.format.toUpperCase()}`;
      } else if (info.level === "readonly" && worstCap !== "unsupported") {
        worstCap = "readonly";
        capNote = info.note ?? `Read-only in ${tr.properties.format.toUpperCase()}`;
      } else if (info.level === "partial" && worstCap === "supported") {
        worstCap = "partial";
        capNote = info.note;
      }
    }
  }

  const isDisabled =
    readOnly || worstCap === "readonly" || worstCap === "unsupported";

  const handleTextChange = (raw: string) => {
    if (isDisabled) return;
    if (raw === "" && tracks.length > 1) {
      // In multi-track mode, clearing text box reverts to Keep instead of silently wiping tags!
      setFieldForTracks(trackIds, field, { action: "keep" }, tracksById);
      return;
    }

    if (parseNumber) {
      if (raw.trim() === "") {
        setFieldForTracks(trackIds, field, { action: "clear" }, tracksById);
        return;
      }
      const num =
        parseNumber === "int"
          ? Number.parseInt(raw, 10)
          : Number.parseFloat(raw.replace(",", "."));
      if (Number.isFinite(num)) {
        setFieldForTracks(
          trackIds,
          field,
          { action: "set", value: num },
          tracksById,
        );
      }
      return;
    }

    const patch: PatchValue<string> =
      raw === "" ? { action: "clear" } : { action: "set", value: raw };
    setFieldForTracks(trackIds, field, patch, tracksById);
  };

  const displayVal = summary.isMixed
    ? ""
    : summary.value !== null && summary.value !== undefined
      ? String(summary.value)
      : "";

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between gap-1.5">
        <div className="flex items-center gap-1.5 min-w-0">
          <span
            className={cn(
              "truncate text-[11px] font-medium",
              summary.isDirty ? "text-primary" : "text-muted-foreground",
            )}
          >
            {label}
          </span>
          {summary.isDirty && (
            <span className="size-1.5 rounded-full bg-primary shrink-0" />
          )}
          {summary.isCleared && (
            <Badge variant="destructive">{t.inspector.clearValue}</Badge>
          )}
          {worstCap === "partial" && (
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex items-center text-warning cursor-help">
                  <Info className="size-3" />
                </span>
              </TooltipTrigger>
              <TooltipContent>
                <div className="flex flex-col gap-0.5">
                  <span className="font-semibold">{targetTag}</span>
                  {capNote && <span>{capNote}</span>}
                </div>
              </TooltipContent>
            </Tooltip>
          )}
          {(worstCap === "readonly" || worstCap === "unsupported") && (
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex items-center text-muted-foreground cursor-help">
                  <Lock className="size-3" />
                </span>
              </TooltipTrigger>
              <TooltipContent>{capNote ?? "Read-only"}</TooltipContent>
            </Tooltip>
          )}
        </div>

        <div className="flex items-center gap-1 shrink-0">
          {extraRight}
          {!isDisabled && (summary.isDirty || tracks.length > 1) && (
            <>
              <Tooltip>
                <TooltipTrigger asChild>
                  <button
                    type="button"
                    aria-label={t.inspector.clearValue}
                    onClick={() =>
                      setFieldForTracks(
                        trackIds,
                        field,
                        { action: "clear" },
                        tracksById,
                      )
                    }
                    className="rounded p-0.5 text-muted-foreground hover:bg-surface-hover hover:text-destructive cursor-pointer"
                  >
                    <Eraser className="size-3" />
                  </button>
                </TooltipTrigger>
                <TooltipContent>{t.inspector.clearValue}</TooltipContent>
              </Tooltip>
              {summary.isDirty && (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      aria-label={t.inspector.keepExisting}
                      onClick={() =>
                        setFieldForTracks(
                          trackIds,
                          field,
                          { action: "keep" },
                          tracksById,
                        )
                      }
                      className="rounded p-0.5 text-muted-foreground hover:bg-surface-hover hover:text-foreground cursor-pointer"
                    >
                      <RotateCcw className="size-3" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent>{t.inspector.keepExisting}</TooltipContent>
                </Tooltip>
              )}
            </>
          )}
        </div>
      </div>

      {multiline ? (
        <Textarea
          value={displayVal}
          disabled={isDisabled}
          aria-invalid={Boolean(validationError)}
          placeholder={
            summary.isMixed
              ? `<${t.inspector.mixedValues}>`
              : placeholder ?? ""
          }
          onChange={(e) => handleTextChange(e.target.value)}
          className={cn(
            mono && "font-mono-tabular",
            summary.isMixed && "border-dashed border-primary/40",
          )}
        />
      ) : (
        <Input
          type={inputType}
          step={parseNumber === "float" ? "any" : undefined}
          value={displayVal}
          disabled={isDisabled}
          aria-invalid={Boolean(validationError)}
          placeholder={
            summary.isMixed
              ? `<${t.inspector.mixedValues}>`
              : placeholder ?? ""
          }
          onChange={(e) => handleTextChange(e.target.value)}
          className={cn(
            mono && "font-mono-tabular",
            summary.isMixed && "border-dashed border-primary/40",
          )}
        />
      )}

      {validationError && (
        <span className="text-[10px] text-destructive">{validationError}</span>
      )}
    </div>
  );
}

interface BooleanFieldProps {
  field: "compilation";
  label: string;
  tracks: TrackRecord[];
  tracksById: Map<string, TrackRecord>;
  readOnly?: boolean;
}

export function BooleanFieldControl({
  field,
  label,
  tracks,
  tracksById,
  readOnly = false,
}: BooleanFieldProps) {
  const t = useTranslation();
  const drafts = useEditorStore((s) => s.drafts);
  const setFieldForTracks = useEditorStore((s) => s.setFieldForTracks);
  const summary = resolveSelectionField(tracks, field, drafts);

  return (
    <div className="flex h-7 items-center justify-between rounded-md border border-input bg-surface-elevated px-2.5">
      <div className="flex items-center gap-1.5">
        <span
          className={cn(
            "text-xs",
            summary.isDirty ? "text-primary font-medium" : "text-foreground",
          )}
        >
          {label}
        </span>
        {summary.isMixed && (
          <span className="text-[10px] text-muted-foreground">
            ({t.inspector.mixedValues})
          </span>
        )}
      </div>
      <Switch
        disabled={readOnly}
        checked={Boolean(summary.value)}
        onCheckedChange={(checked) =>
          setFieldForTracks(
            tracks.map((tr) => tr.id),
            field,
            { action: "set", value: checked },
            tracksById,
          )
        }
      />
    </div>
  );
}
