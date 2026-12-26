import { createDemoApi, downloadDemoSrt } from './demo';

export const IS_DEMO = import.meta.env.VITE_DEMO === '1';

export type ChunkState =
  | 'idle'
  | 'prep'
  | 'ar-working'
  | 'ar-done'
  | 'en-working'
  | 'en-done'
  | 'plex-ok';

export type JobStage =
  | 'queued'
  | 'preparing'
  | 'transcribing'
  | 'translating'
  | 'stitching'
  | 'aligning'
  | 'injecting'
  | 'done'
  | 'failed';

export interface ChunkStatusItem {
  chunk_id: string;
  stage: string;
  chunk_index: number;
  status: string;
}

export interface JobSummary {
  job_id: string;
  show_id: string;
  title: string;
  episode_code: string | null;
  source: string;
  plex_rating_key: string | null;
  youtube_url: string | null;
  duration_ms: number;
  stage: JobStage;
  error_message: string | null;
  chunks_total: number;
  chunks_done: number;
  cue_count: number;
  elapsed_s: number | null;
  plex_injected: boolean;
  chunks: ChunkStatusItem[];
  created_at: string;
  updated_at: string;
}

export interface PlexShowItem {
  rating_key: string;
  show_id: string;
  title: string;
  title_ar: string;
  year: number | null;
  summary: string;
  episode_count: number;
  subtitled_count: number;
}

export interface PlexShowsResponse {
  configured: boolean;
  host: string;
  shows: PlexShowItem[];
}

export interface PlexEpisodeItem {
  rating_key: string;
  season: number;
  episode: number;
  code: string;
  title: string;
  duration_ms: number;
  file_name: string;
  part_key: string;
  has_en_sub: boolean;
  has_ar_sub: boolean;
  job: JobSummary | null;
}

export interface CharacterEntry {
  id?: number;
  ar: string;
  en: string;
  note?: string;
  approved: boolean;
}

export interface ShowGlossary {
  show_id: string;
  title_ar: string;
  title_en: string;
  dialect: string;
  synopsis: string;
  characters: CharacterEntry[];
  proposals: CharacterEntry[];
  terms: Array<{ ar: string; en: string; note?: string }>;
}

export interface SubtitleCue {
  id: number;
  start_ms: number;
  end_ms: number;
  speaker?: string;
  ar: string;
  en?: string;
  cps: number;
}

export interface NodeStatusResponse {
  online: boolean;
  node_id: string | null;
  status: string;
  active_workers: number;
  paused: boolean;
  last_seen_at: string | null;
}

async function apiFetch<T>(path: string, init?: RequestInit): Promise<T> {
  const headers: Record<string, string> = {
    Accept: 'application/json',
    ...(init?.body ? { 'Content-Type': 'application/json' } : {}),
  };
  const res = await fetch(path, { ...init, headers });
  if (!res.ok) {
    let msg = `HTTP ${res.status}`;
    try {
      const err = (await res.json()) as { error?: string };
      if (err.error) msg = err.error;
    } catch {
      // keep default HTTP status message
    }
    throw new Error(msg);
  }
  return (await res.json()) as T;
}

const httpApi = {
  getPlexShows: () => apiFetch<PlexShowsResponse>('/api/v1/plex/shows'),
  getPlexEpisodes: (ratingKey: string) =>
    apiFetch<{ episodes: PlexEpisodeItem[] }>(`/api/v1/plex/shows/${encodeURIComponent(ratingKey)}/episodes`),
  getJobs: () => apiFetch<{ jobs: JobSummary[] }>('/api/v1/jobs'),
  getJob: (jobId: string) => apiFetch<JobSummary>(`/api/v1/jobs/${encodeURIComponent(jobId)}`),
  createPlexJob: (plexRatingKey: string, showId?: string, title?: string) =>
    apiFetch<JobSummary>('/api/v1/jobs', {
      method: 'POST',
      body: JSON.stringify({ source: 'plex', plex_rating_key: plexRatingKey, show_id: showId, title }),
    }),
  createPlexSeasonJobs: (showRatingKey: string, season: number, showId?: string, title?: string) =>
    apiFetch<{ jobs: JobSummary[] }>('/api/v1/jobs', {
      method: 'POST',
      body: JSON.stringify({ source: 'plex', show_rating_key: showRatingKey, season, show_id: showId, title }),
    }),
  createYouTubeJob: (youtubeUrl: string) =>
    apiFetch<JobSummary>('/api/v1/jobs', {
      method: 'POST',
      body: JSON.stringify({ source: 'youtube', youtube_url: youtubeUrl }),
    }),
  retryJob: (jobId: string) =>
    apiFetch<JobSummary>(`/api/v1/jobs/${encodeURIComponent(jobId)}/retry`, { method: 'POST' }),
  deleteJob: (jobId: string) =>
    apiFetch<{ deleted: boolean }>(`/api/v1/jobs/${encodeURIComponent(jobId)}`, { method: 'DELETE' }),
  getJobSubtitles: (jobId: string) =>
    apiFetch<{ job_id: string; cues: SubtitleCue[] }>(`/api/v1/jobs/${encodeURIComponent(jobId)}/subtitles`),
  patchJobCue: (jobId: string, cueId: number, patch: { ar?: string; en?: string }) =>
    apiFetch<{ updated: boolean }>(`/api/v1/jobs/${encodeURIComponent(jobId)}/subtitles/${cueId}`, {
      method: 'PATCH',
      body: JSON.stringify(patch),
    }),
  injectJob: (jobId: string) =>
    apiFetch<{ ok: boolean; plex_injected: boolean }>(`/api/v1/jobs/${encodeURIComponent(jobId)}/inject`, {
      method: 'POST',
    }),
  getGlossary: (showId: string) =>
    apiFetch<ShowGlossary>(`/api/v1/shows/${encodeURIComponent(showId)}/glossary`),
  addGlossaryEntry: (showId: string, entry: { ar: string; en: string; note: string }) =>
    apiFetch<ShowGlossary>(`/api/v1/shows/${encodeURIComponent(showId)}/glossary/entries`, {
      method: 'POST',
      body: JSON.stringify({ kind: 'character', ...entry }),
    }),
  deleteGlossaryEntry: (showId: string, entryId: number) =>
    apiFetch<{ deleted: boolean }>(`/api/v1/shows/${encodeURIComponent(showId)}/glossary/entries/${entryId}`, {
      method: 'DELETE',
    }),
  approveGlossary: (showId: string) =>
    apiFetch<{ approved: number }>(`/api/v1/shows/${encodeURIComponent(showId)}/glossary/approve`, {
      method: 'POST',
    }),
  getNodeStatus: () => apiFetch<NodeStatusResponse>('/api/v1/node/status'),
  pauseNode: () => apiFetch<{ paused: boolean }>('/api/v1/control/pause', { method: 'POST' }),
  resumeNode: () => apiFetch<{ paused: boolean }>('/api/v1/control/resume', { method: 'POST' }),
};

export const api = IS_DEMO ? createDemoApi() : httpApi;

export function triggerSrtDownload(jobId: string, lang: 'en' | 'ar'): void {
  if (IS_DEMO) {
    downloadDemoSrt(jobId, lang);
  }
}

export function isJobActive(stage: JobStage): boolean {
  return (
    stage === 'queued' ||
    stage === 'preparing' ||
    stage === 'transcribing' ||
    stage === 'translating' ||
    stage === 'stitching' ||
    stage === 'aligning' ||
    stage === 'injecting'
  );
}

export function formatDurationMs(ms: number): string {
  if (!ms || ms <= 0) return '—';
  const totalSec = Math.round(ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${mins}m ${String(secs).padStart(2, '0')}s`;
}

export function formatTimestampMs(ms: number): string {
  const totalSec = Math.floor(ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

export function deriveRibbon(job: JobSummary): {
  stageLabel: string;
  stat: string;
  progress: number;
  chunks: ChunkState[];
  logoMode: 'orbital' | 'listening' | 'complete';
} {
  const trChunks = job.chunks.filter((c) => c.stage === 'transcribe');
  const enChunks = job.chunks.filter((c) => c.stage === 'translate');
  const tileCount = Math.max(1, trChunks.length || enChunks.length || 10);

  if (job.stage === 'queued' || job.stage === 'preparing') {
    return {
      stageLabel: 'Audio prep · ffmpeg extract & silence split',
      stat: 'preparing audio',
      progress: 8,
      chunks: Array<ChunkState>(tileCount).fill('prep'),
      logoMode: 'orbital',
    };
  }

  if (job.stage === 'transcribing') {
    const done = trChunks.filter((c) => c.status === 'done').length;
    const leased = trChunks.filter((c) => c.status === 'leased').length;
    const total = Math.max(1, trChunks.length);
    const pct = 12 + Math.round((done / total) * 48);
    const tiles: ChunkState[] = trChunks.map((c) => {
      if (c.status === 'done') return 'ar-done';
      if (c.status === 'leased') return 'ar-working';
      return 'prep';
    });
    return {
      stageLabel: `Step 1 · Arabic transcription (${leased} active · Neon)`,
      stat: `${done} / ${total} chunks`,
      progress: pct,
      chunks: tiles.length > 0 ? tiles : Array<ChunkState>(tileCount).fill('ar-working'),
      logoMode: 'listening',
    };
  }

  if (job.stage === 'translating') {
    const done = enChunks.filter((c) => c.status === 'done').length;
    const leased = enChunks.filter((c) => c.status === 'leased').length;
    const total = Math.max(1, enChunks.length);
    const pct = 62 + Math.round((done / total) * 32);
    const tiles: ChunkState[] = enChunks.map((c) => {
      if (c.status === 'done') return 'en-done';
      if (c.status === 'leased') return 'en-working';
      return 'ar-done';
    });
    return {
      stageLabel: `Step 2 · English translation (${leased} active · ${job.cue_count} cues)`,
      stat: `${done} / ${total} batches`,
      progress: pct,
      chunks: tiles.length > 0 ? tiles : Array<ChunkState>(tileCount).fill('en-working'),
      logoMode: 'listening',
    };
  }

  if (job.stage === 'injecting' || job.stage === 'stitching' || job.stage === 'aligning') {
    return {
      stageLabel: job.source === 'plex' ? 'Uploading .en.srt & .ar.srt to Plex' : 'Rendering .en.srt & .ar.srt',
      stat: `${job.cue_count} cues`,
      progress: 96,
      chunks: Array<ChunkState>(Math.min(tileCount, 10)).fill('en-done'),
      logoMode: 'orbital',
    };
  }

  return {
    stageLabel: job.plex_injected ? 'Injected into Plex' : 'Subtitles ready',
    stat: `${job.cue_count} cues`,
    progress: 100,
    chunks: Array<ChunkState>(Math.min(tileCount, 10)).fill('plex-ok'),
    logoMode: 'complete',
  };
}
