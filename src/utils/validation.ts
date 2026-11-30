export function validateBpm(value: string): { valid: boolean; numeric: number | null; error: string | null } {
  const trimmed = value.trim();
  if (!trimmed) return { valid: true, numeric: null, error: null };
  const parsed = Number.parseFloat(trimmed.replace(",", "."));
  if (!Number.isFinite(parsed) || parsed <= 0 || parsed > 999.99) {
    return { valid: false, numeric: null, error: "BPM must be between 1 and 999.99" };
  }
  return { valid: true, numeric: Math.round(parsed * 100) / 100, error: null };
}

export function validatePositiveInt(
  value: string,
  min = 1,
  max = 9999,
): { valid: boolean; numeric: number | null; error: string | null } {
  const trimmed = value.trim();
  if (!trimmed) return { valid: true, numeric: null, error: null };
  if (!/^\d+$/.test(trimmed)) {
    return { valid: false, numeric: null, error: `Must be an integer (${min}-${max})` };
  }
  const num = Number.parseInt(trimmed, 10);
  if (num < min || num > max) {
    return { valid: false, numeric: null, error: `Must be between ${min} and ${max}` };
  }
  return { valid: true, numeric: num, error: null };
}

export function validateIsrc(value: string): { valid: boolean; error: string | null } {
  const trimmed = value.trim();
  if (!trimmed) return { valid: true, error: null };
  const normalized = trimmed.replaceAll("-", "").toUpperCase();
  if (!/^[A-Z]{2}[A-Z0-9]{3}\d{7}$/.test(normalized)) {
    return { valid: false, error: "ISRC should match CCXXXYYNNNNN (12 chars)" };
  }
  return { valid: true, error: null };
}
