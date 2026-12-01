import { Settings } from "lucide-react";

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
import { Switch } from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { useSettingsStore } from "@/stores/settingsStore";
import type {
  AppLanguage,
  ArtworkPresetSize,
  BackupPolicy,
  Id3VersionPolicy,
  KeyNotation,
  ThemeMode,
} from "@/types/settings";

interface SettingsModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function SettingsModal({ open, onOpenChange }: SettingsModalProps) {
  const t = useTranslation();
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Settings className="size-4 text-primary" />
            <span>{t.settings.title}</span>
          </DialogTitle>
          <DialogDescription>{t.settings.subtitle}</DialogDescription>
        </DialogHeader>

        <div className="flex flex-col gap-3 py-2 text-xs">
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.theme}
              </label>
              <Select
                value={settings.theme}
                onValueChange={(v) =>
                  void updateSettings({ theme: v as ThemeMode })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="dark">{t.settings.dark}</SelectItem>
                    <SelectItem value="light">{t.settings.light}</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.language}
              </label>
              <Select
                value={settings.language}
                onValueChange={(v) =>
                  void updateSettings({ language: v as AppLanguage })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="es">Español</SelectItem>
                    <SelectItem value="en">English</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.keyDisplay}
              </label>
              <Select
                value={settings.keyDisplayNotation}
                onValueChange={(v) =>
                  void updateSettings({ keyDisplayNotation: v as KeyNotation })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="camelot">Camelot (8A / 8B)</SelectItem>
                    <SelectItem value="openKey">Open Key (1m / 1d)</SelectItem>
                    <SelectItem value="traditional">
                      Traditional (Am / C)
                    </SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.keyStorage}
              </label>
              <Select
                value={settings.keyStorageNotation}
                onValueChange={(v) =>
                  void updateSettings({ keyStorageNotation: v as KeyNotation })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="traditional">
                      Traditional (Am / C)
                    </SelectItem>
                    <SelectItem value="camelot">Camelot (8A / 8B)</SelectItem>
                    <SelectItem value="openKey">Open Key (1m / 1d)</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="flex flex-col gap-1.5">
            <label className="text-[11px] font-medium text-muted-foreground">
              {t.settings.id3Version}
            </label>
            <Select
              value={settings.id3VersionPolicy}
              onValueChange={(v) =>
                void updateSettings({ id3VersionPolicy: v as Id3VersionPolicy })
              }
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  <SelectItem value="preserve">
                    {t.settings.id3Preserve}
                  </SelectItem>
                  <SelectItem value="v23">{t.settings.id3V23}</SelectItem>
                  <SelectItem value="v24">{t.settings.id3V24}</SelectItem>
                </SelectGroup>
              </SelectContent>
            </Select>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.backupPolicy}
              </label>
              <Select
                value={settings.backupPolicy}
                onValueChange={(v) =>
                  void updateSettings({ backupPolicy: v as BackupPolicy })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="never">
                      {t.settings.backupNever}
                    </SelectItem>
                    <SelectItem value="batchOnly">
                      {t.settings.backupBatch}
                    </SelectItem>
                    <SelectItem value="always">
                      {t.settings.backupAlways}
                    </SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-[11px] font-medium text-muted-foreground">
                {t.settings.artworkPreset}
              </label>
              <Select
                value={String(settings.defaultArtworkSize)}
                onValueChange={(v) =>
                  void updateSettings({
                    defaultArtworkSize: Number(v) as ArtworkPresetSize,
                  })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="500">500 × 500 px</SelectItem>
                    <SelectItem value="1000">1000 × 1000 px</SelectItem>
                    <SelectItem value="1400">1400 × 1400 px</SelectItem>
                    <SelectItem value="3000">3000 × 3000 px</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-foreground">
              {t.settings.waveformColorMode}
            </label>
            <div className="max-w-xs">
              <Select
                value={settings.waveformColorMode ?? "3band"}
                onValueChange={(v) =>
                  void updateSettings({
                    waveformColorMode: v as "3band" | "rgb",
                  })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    <SelectItem value="3band">{t.settings.waveformMode3Band}</SelectItem>
                    <SelectItem value="rgb">{t.settings.waveformModeRgb}</SelectItem>
                  </SelectGroup>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="flex items-center justify-between rounded-md border border-border bg-surface-elevated px-3 py-2">
            <span className="text-xs">{t.settings.recursiveImport}</span>
            <Switch
              checked={settings.recursiveImport}
              onCheckedChange={(checked) =>
                void updateSettings({ recursiveImport: checked })
              }
            />
          </div>
        </div>

        <DialogFooter>
          <Button onClick={() => onOpenChange(false)}>{t.actions.close}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
