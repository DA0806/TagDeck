import { en, type TranslationDict } from "./en";
import { es } from "./es";
import { useSettingsStore } from "@/stores/settingsStore";

const DICTIONARIES: Record<"en" | "es", TranslationDict> = { en, es };

export function useTranslation() {
  const language = useSettingsStore((s) => s.settings.language);
  return DICTIONARIES[language];
}
