export type WaveformMode = "3band" | "rgb";

export interface WaveformPalette {
  low: string;
  mid: string;
  high: string;
}

export interface WaveformBands {
  low: number[];
  mid: number[];
  high: number[];
}

export interface BandScalars {
  low: number;
  mid: number;
  high: number;
}

export interface BinMetrics {
  minAmplitude: number[];
  maxAmplitude: number[];
  absPeak: number[];
  trueRms: number[];
  sampleCount: number[];
}

export interface WaveformData {
  trackId: string;
  durationMs: number;
  sampleRate: number;
  channels: number;
  samplesPerBin: number;
  totalBins: number;
  analyzedBins: number;
  totalFramesDecoded: number;
  complete: boolean;
  algorithmVersion: string;
  bands: WaveformBands;
  rawBands: WaveformBands;
  normalizationFactors: BandScalars;
  bandPeaks: BandScalars;
  bandRmsSummary: BandScalars;
  binMetrics: BinMetrics;
}

export type WaveformProgressStatus =
  | "queued"
  | "processing"
  | "complete"
  | "failed"
  | "cancelled";

export interface WaveformProgressEvent {
  requestId: string;
  trackId: string;
  path: string;
  status: WaveformProgressStatus;
  progressRatio: number;
  waveform: WaveformData | null;
  error: string | null;
}

export interface WaveformStartResponse {
  requestId: string;
  trackId: string;
  cacheHit: boolean;
  waveform: WaveformData | null;
}
