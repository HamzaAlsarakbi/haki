<script lang="ts">
  import { fade, fly, slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { onMount } from 'svelte';
  import HakiLogo, { type LogoMode } from './lib/components/HakiLogo.svelte';
  import ChunkRibbon from './lib/components/ChunkRibbon.svelte';
  import {
    IS_DEMO,
    api,
    deriveRibbon,
    formatDurationMs,
    formatTimestampMs,
    isJobActive,
    triggerSrtDownload,
    type JobSummary,
    type NodeStatusResponse,
    type PlexEpisodeItem,
    type PlexShowItem,
    type ShowGlossary,
    type SubtitleCue,
  } from './lib/api';

  let plexConfigured = $state(true);
  let plexHost = $state('vault');
  let shows = $state<PlexShowItem[]>([]);
  let episodes = $state<PlexEpisodeItem[]>([]);
  let jobs = $state<JobSummary[]>([]);
  let glossary = $state<ShowGlossary | null>(null);
  let cues = $state<SubtitleCue[]>([]);
  let nodeStatus = $state<NodeStatusResponse>({
    online: false,
    node_id: null,
    status: 'offline',
    active_workers: 0,
    paused: false,
    last_seen_at: null,
  });

  let selectedNav = $state<string>('youtube');
  let selectedSeason = $state<number>(1);
  let activeTab = $state<'episodes' | 'glossary' | 'inspect'>('episodes');
  let inspectedJobId = $state<string | null>(null);
  let selectedCueId = $state<number>(1);
  let dirtyCueIds = $state<Record<number, boolean>>({});

  let loadingShows = $state(true);
  let loadingEpisodes = $state(false);
  let loadingCues = $state(false);
  let savingCues = $state(false);
  let rescanning = $state(false);
  let brandHovered = $state(false);
  let bootReveal = $state(true);
  let completeFlash = $state(false);
  let loadError = $state<string | null>(null);

  let ytUrlInput = $state('');
  let showFilter = $state('');
  let newCharAr = $state('');
  let newCharEn = $state('');
  let newCharNote = $state('');
  let toast = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  let prevActiveIds = new Set<string>();

  const ARABIC_RE = /[\u0600-\u06FF]/;

  let sortedFilteredShows = $derived.by(() => {
    const q = showFilter.trim().toLowerCase();
    const list = shows.filter((s) => {
      if (!q) return true;
      return (
        s.title.toLowerCase().includes(q) ||
        s.title_ar.toLowerCase().includes(q)
      );
    });
    return [...list].sort((a, b) => {
      const aSub = a.subtitled_count > 0 ? 1 : 0;
      const bSub = b.subtitled_count > 0 ? 1 : 0;
      if (aSub !== bSub) return bSub - aSub;
      const aAr = ARABIC_RE.test(a.title_ar) || ARABIC_RE.test(a.title) ? 1 : 0;
      const bAr = ARABIC_RE.test(b.title_ar) || ARABIC_RE.test(b.title) ? 1 : 0;
      if (aAr !== bAr) return bAr - aAr;
      return a.title.localeCompare(b.title);
    });
  });

  let currentShow = $derived(shows.find((s) => s.rating_key === selectedNav) ?? null);
  let ytJobs = $derived(jobs.filter((j) => j.source === 'youtube'));

  let seasons = $derived.by(() => {
    const uniq = Array.from(new Set(episodes.map((e) => e.season))).sort((a, b) => a - b);
    return uniq.length > 0 ? uniq : [1];
  });

  let seasonEpisodes = $derived(episodes.filter((e) => e.season === selectedSeason));

  let ytJobRows = $derived(
    ytJobs.map((job) => {
      const running = isJobActive(job.stage);
      return { job, running, ribbon: running ? deriveRibbon(job) : null };
    })
  );

  let seasonEpisodeRows = $derived(
    seasonEpisodes.map((ep) => {
      const job = ep.job;
      const running = job ? isJobActive(job.stage) : false;
      return { ep, job, running, ribbon: job && running ? deriveRibbon(job) : null };
    })
  );

  let activeJobs = $derived(jobs.filter((j) => isJobActive(j.stage)));

  let showCompletedJobs = $derived.by(() => {
    if (selectedNav === 'youtube') {
      return ytJobs.filter((j) => j.stage === 'done');
    }
    if (!currentShow) return [];
    return jobs.filter((j) => j.show_id === currentShow.show_id && j.stage === 'done');
  });

  let inspectedJob = $derived(
    jobs.find((j) => j.job_id === inspectedJobId) ?? showCompletedJobs[0] ?? null
  );

  let activeCue = $derived(cues.find((c) => c.id === selectedCueId) ?? cues[0] ?? null);

  let activePipelineStage = $derived.by((): LogoMode | null => {
    if (activeJobs.length === 0) return null;
    if (activeJobs.some((j) => j.stage === 'preparing' || j.stage === 'injecting')) return 'orbital';
    return 'listening';
  });

  let logoMode = $derived<LogoMode>(
    bootReveal ? 'reveal' : completeFlash ? 'complete' : activePipelineStage ?? 'idle'
  );

  function showToast(msg: string) {
    toast = msg;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast = null;
    }, 3500);
  }

  function triggerCompleteBloom() {
    completeFlash = true;
    setTimeout(() => {
      completeFlash = false;
    }, 1500);
  }

  async function refreshNode() {
    try {
      nodeStatus = await api.getNodeStatus();
    } catch {
      // keep last known status
    }
  }

  async function refreshJobs() {
    try {
      const res = await api.getJobs();
      const nextActive = new Set(res.jobs.filter((j) => isJobActive(j.stage)).map((j) => j.job_id));
      for (const oldId of prevActiveIds) {
        if (!nextActive.has(oldId)) {
          const finished = res.jobs.find((j) => j.job_id === oldId);
          if (finished?.stage === 'done') {
            triggerCompleteBloom();
            showToast(
              finished.plex_injected
                ? `${finished.episode_code ?? finished.title} injected into Plex on ${plexHost}.`
                : `${finished.episode_code ?? finished.title} subtitles ready.`
            );
            if (currentShow) {
              void loadShowDetails(currentShow);
            }
          }
        }
      }
      prevActiveIds = nextActive;
      jobs = res.jobs;

      // Sync latest job state onto currently displayed episodes without refetching Plex
      if (episodes.length > 0) {
        const byRk = new Map<string, JobSummary>();
        for (const j of res.jobs) {
          if (j.plex_rating_key && !byRk.has(j.plex_rating_key)) {
            byRk.set(j.plex_rating_key, j);
          }
        }
        episodes = episodes.map((ep) => ({
          ...ep,
          job: byRk.get(ep.rating_key) ?? ep.job,
        }));
      }
    } catch {
      // ignore transient poll errors
    }
  }

  async function loadPlexShows(preserveSelection = false) {
    loadingShows = !preserveSelection;
    loadError = null;
    try {
      const res = await api.getPlexShows();
      plexConfigured = res.configured;
      plexHost = res.host;
      shows = res.shows;
      if (!preserveSelection) {
        if (res.shows.length > 0) {
          const initial = sortedFilteredShows[0] ?? res.shows[0];
          selectedNav = initial.rating_key;
          await loadShowDetails(initial);
        } else {
          selectedNav = 'youtube';
        }
      } else if (currentShow) {
        await loadShowDetails(currentShow);
      }
    } catch (err) {
      loadError = err instanceof Error ? err.message : String(err);
      if (!preserveSelection) selectedNav = 'youtube';
    } finally {
      loadingShows = false;
    }
  }

  async function loadShowDetails(show: PlexShowItem) {
    loadingEpisodes = true;
    try {
      const [epRes, glossRes] = await Promise.all([
        api.getPlexEpisodes(show.rating_key),
        api.getGlossary(show.show_id).catch(() => null),
      ]);
      episodes = epRes.episodes;
      glossary = glossRes;
      const availSeasons = Array.from(new Set(epRes.episodes.map((e) => e.season))).sort((a, b) => a - b);
      if (availSeasons.length > 0 && !availSeasons.includes(selectedSeason)) {
        selectedSeason = availSeasons[0];
      }
    } catch (err) {
      showToast(`Failed to load ${show.title}: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      loadingEpisodes = false;
    }
  }

  async function loadCues(jobId: string) {
    inspectedJobId = jobId;
    loadingCues = true;
    dirtyCueIds = {};
    try {
      const res = await api.getJobSubtitles(jobId);
      cues = res.cues;
      selectedCueId = res.cues[0]?.id ?? 1;
    } catch (err) {
      showToast(`Failed to load cues: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      loadingCues = false;
    }
  }

  onMount(() => {
    const bootTimer = setTimeout(() => {
      bootReveal = false;
    }, 1150);

    void Promise.all([loadPlexShows(false), refreshJobs(), refreshNode()]);

    const poll = setInterval(() => {
      void refreshNode();
      if (activeJobs.length > 0 || selectedNav === 'youtube') {
        void refreshJobs();
      }
    }, IS_DEMO ? 1400 : 2500);

    return () => {
      clearTimeout(bootTimer);
      clearInterval(poll);
    };
  });

  async function selectShow(show: PlexShowItem) {
    selectedNav = show.rating_key;
    activeTab = 'episodes';
    inspectedJobId = null;
    cues = [];
    await loadShowDetails(show);
  }

  async function handleRescan() {
    rescanning = true;
    try {
      await loadPlexShows(true);
      await refreshJobs();
      showToast(`Plex library synced from ${plexHost} (${shows.length} shows).`);
    } finally {
      rescanning = false;
    }
  }

  async function queueEpisode(ep: PlexEpisodeItem) {
    if (nodeStatus.paused) {
      showToast('haki-node is paused. Resume it to start new episodes.');
      return;
    }
    try {
      const job = await api.createPlexJob(ep.rating_key, currentShow?.show_id, ep.title);
      prevActiveIds.add(job.job_id);
      jobs = [job, ...jobs];
      episodes = episodes.map((e) => (e.rating_key === ep.rating_key ? { ...e, job } : e));
      showToast(`Queued ${ep.code} for transcription and translation.`);
    } catch (err) {
      showToast(`Could not queue ${ep.code}: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function queueSeason() {
    if (!currentShow) return;
    if (nodeStatus.paused) {
      showToast('haki-node is paused. Resume it to start new episodes.');
      return;
    }
    try {
      const res = await api.createPlexSeasonJobs(
        currentShow.rating_key,
        selectedSeason,
        currentShow.show_id,
        currentShow.title
      );
      if (res.jobs.length === 0) {
        showToast(`Season ${selectedSeason} episodes are already queued or done.`);
        return;
      }
      for (const j of res.jobs) prevActiveIds.add(j.job_id);
      await refreshJobs();
      showToast(`Queued ${res.jobs.length} episode(s) in Season ${selectedSeason}.`);
    } catch (err) {
      showToast(`Season queue failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function queueYouTube(e: SubmitEvent) {
    e.preventDefault();
    const url = ytUrlInput.trim();
    if (!url) return;
    try {
      const job = await api.createYouTubeJob(url);
      prevActiveIds.add(job.job_id);
      jobs = [job, ...jobs];
      ytUrlInput = '';
      selectedNav = 'youtube';
      showToast('Queued YouTube URL for subtitle generation.');
    } catch (err) {
      showToast(`YouTube queue failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function handleRetry(jobId: string) {
    try {
      const job = await api.retryJob(jobId);
      prevActiveIds.add(job.job_id);
      await refreshJobs();
      showToast('Retrying failed chunks.');
    } catch (err) {
      showToast(`Retry failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function togglePause() {
    try {
      if (nodeStatus.paused) {
        await api.resumeNode();
        showToast('Resumed haki-node.');
      } else {
        await api.pauseNode();
        showToast('Paused haki-node. Active leases finish; no new claims.');
      }
      await refreshNode();
    } catch (err) {
      showToast(`Control request failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function approveProposals() {
    if (!currentShow) return;
    try {
      const res = await api.approveGlossary(currentShow.show_id);
      glossary = await api.getGlossary(currentShow.show_id);
      showToast(`Approved ${res.approved} character(s) into ${currentShow.title} glossary.`);
    } catch (err) {
      showToast(`Approve failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function addGlossaryEntry(e: SubmitEvent) {
    e.preventDefault();
    if (!currentShow || !newCharAr.trim() || !newCharEn.trim()) return;
    try {
      glossary = await api.addGlossaryEntry(currentShow.show_id, {
        ar: newCharAr.trim(),
        en: newCharEn.trim(),
        note: newCharNote.trim() || 'Added manually',
      });
      newCharAr = '';
      newCharEn = '';
      newCharNote = '';
      showToast('Saved entry to show glossary.');
    } catch (err) {
      showToast(`Save failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function removeGlossaryEntry(entryId?: number) {
    if (!currentShow || entryId === undefined) return;
    try {
      await api.deleteGlossaryEntry(currentShow.show_id, entryId);
      glossary = await api.getGlossary(currentShow.show_id);
      showToast('Removed glossary entry.');
    } catch (err) {
      showToast(`Delete failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function saveAndReinject() {
    if (!inspectedJob) return;
    savingCues = true;
    try {
      const dirtyIds = Object.keys(dirtyCueIds)
        .filter((k) => dirtyCueIds[Number(k)])
        .map(Number);
      for (const id of dirtyIds) {
        const cue = cues.find((c) => c.id === id);
        if (cue) {
          await api.patchJobCue(inspectedJob.job_id, id, { en: cue.en ?? '', ar: cue.ar });
        }
      }
      dirtyCueIds = {};
      const res = await api.injectJob(inspectedJob.job_id);
      await refreshJobs();
      triggerCompleteBloom();
      showToast(
        res.plex_injected
          ? `Saved SRTs and uploaded to Plex on ${plexHost}.`
          : 'Saved updated .en.srt and .ar.srt files.'
      );
    } catch (err) {
      showToast(`Save/inject failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      savingCues = false;
    }
  }
</script>

<div class="app">
  <aside class="rail">
    <div
      class="brand"
      role="button"
      tabindex="0"
      onmouseenter={() => (brandHovered = true)}
      onmouseleave={() => (brandHovered = false)}
      onclick={() => {
        bootReveal = true;
        setTimeout(() => (bootReveal = false), 1150);
      }}
      onkeydown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          bootReveal = true;
          setTimeout(() => (bootReveal = false), 1150);
        }
      }}
      title="Haki"
    >
      <HakiLogo size={36} mode={logoMode} hovered={brandHovered} uid="rail" />
      <span class="brand-name">Haki</span>
      <span class={['brand-tag', { demo: IS_DEMO }]}>{IS_DEMO ? 'Demo' : 'Tailscale'}</span>
    </div>

    <div>
      <div class="rail-label">
        <span>Plex TV Shows ({shows.length})</span>
        <span class={['plex-dot', { off: !plexConfigured }]}>{plexConfigured ? plexHost : 'unconfigured'}</span>
      </div>
      {#if shows.length > 8}
        <div class="rail-search">
          <input
            type="text"
            bind:value={showFilter}
            placeholder="Filter shows (English or Arabic)..."
            aria-label="Filter Plex TV shows"
          />
        </div>
      {/if}
      <div class="nav-list shows-scroll">
        {#if loadingShows}
          <div class="rail-empty">Loading library...</div>
        {:else if shows.length === 0}
          <div class="rail-empty">
            {plexConfigured ? 'No TV shows found on Plex.' : 'Set PLEX_URL and PLEX_TOKEN in .env.'}
          </div>
        {:else if sortedFilteredShows.length === 0}
          <div class="rail-empty">No matching shows.</div>
        {:else}
          {#each sortedFilteredShows as show (show.rating_key)}
            <button
              type="button"
              class="show-btn"
              aria-current={selectedNav === show.rating_key}
              onclick={() => void selectShow(show)}
            >
              <span class={['active-bar', { visible: selectedNav === show.rating_key }]}></span>
              <span class="show-titles">
                <span class="show-en">{show.title}</span>
                {#if show.title_ar}
                  <span class="show-ar">{show.title_ar}</span>
                {/if}
              </span>
              <span class="show-cov">{show.subtitled_count}/{show.episode_count}</span>
            </button>
          {/each}
        {/if}
      </div>
    </div>

    <div>
      <div class="rail-label"><span>Other Sources</span></div>
      <div class="nav-list">
        <button
          type="button"
          class="show-btn"
          aria-current={selectedNav === 'youtube'}
          onclick={() => (selectedNav = 'youtube')}
        >
          <span class={['active-bar', { visible: selectedNav === 'youtube' }]}></span>
          <span class="show-titles">
            <span class="show-en">YouTube Queue</span>
            <span class="show-ar">Direct URLs</span>
          </span>
          <span class="show-cov">{ytJobs.length}</span>
        </button>
      </div>
    </div>

    <div class="rail-footer">
      <div class="node-card">
        <div class="node-top">
          <span class="node-status">
            <span
              class={[
                'dot',
                {
                  paused: nodeStatus.paused,
                  working: !nodeStatus.paused && nodeStatus.active_workers > 0,
                  offline: !nodeStatus.online,
                },
              ]}
            ></span>
            <span>haki-node</span>
          </span>
          <button type="button" class="btn-ghost" onclick={togglePause}>
            {#if nodeStatus.paused}
              <svg class="ic" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <polygon points="6,4 20,12 6,20" />
              </svg>
              <span>Resume</span>
            {:else}
              <svg class="ic" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <rect x="6" y="4" width="4" height="16" rx="1" />
                <rect x="14" y="4" width="4" height="16" rx="1" />
              </svg>
              <span>Pause</span>
            {/if}
          </button>
        </div>
        <div class="node-meta">
          {#if !nodeStatus.online}
            offline · start haki-node.service
          {:else if nodeStatus.paused}
            paused · no new chunks
          {:else if nodeStatus.active_workers > 0}
            Neon · {nodeStatus.active_workers} active worker{nodeStatus.active_workers === 1 ? '' : 's'}
          {:else}
            Neon · online · idle
          {/if}
        </div>
      </div>
    </div>
  </aside>

  <main class="main">
    <header class="topbar">
      <form class="ingest-bar" onsubmit={queueYouTube}>
        <label for="yt-url" class="sr-only">YouTube URL</label>
        <span class="ingest-icon" aria-hidden="true">
          <svg class="ic-md" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
            <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
          </svg>
        </span>
        <input
          id="yt-url"
          type="text"
          bind:value={ytUrlInput}
          placeholder="Paste a YouTube episode URL..."
        />
        <button type="submit" class="ingest-submit" disabled={!ytUrlInput.trim()}>
          <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <line x1="12" y1="5" x2="12" y2="19" />
            <line x1="5" y1="12" x2="19" y2="12" />
          </svg>
          <span>Queue</span>
        </button>
      </form>

      <div class="topbar-actions">
        {#if IS_DEMO}
          <a
            class="btn-sm"
            href="https://github.com/HamzaAlsarakbi/haki"
            target="_blank"
            rel="noopener noreferrer"
          >
            <span>GitHub</span>
          </a>
        {/if}
        <button type="button" class="sync-btn" onclick={handleRescan} disabled={rescanning}>
          <svg
            class={['ic', { spin: rescanning }]}
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
            <path d="M3 3v5h5" />
            <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
            <path d="M16 16h5v5" />
          </svg>
          <span>{rescanning ? 'Syncing...' : 'Sync Plex'}</span>
          <span class="sync-host">{plexHost}</span>
        </button>
      </div>
    </header>

    <div class="stage">
      {#if loadError}
        <div class="err-banner">Plex connection error: {loadError}</div>
      {/if}

      {#if selectedNav === 'youtube' || !currentShow}
        <div in:fly={{ y: 10, duration: 220, easing: cubicOut }}>
          <div class="show-header">
            <div>
              <div class="show-kicker">Direct Ingest</div>
              <h1 class="show-h1">YouTube Queue</h1>
              <p class="show-synopsis">
                Paste any YouTube URL above to transcribe Levantine Arabic and export synced Arabic and English SRT files.
              </p>
            </div>
          </div>

          {#if ytJobs.length === 0}
            <p class="empty-note">No YouTube jobs yet. Paste a link in the bar above to start one.</p>
          {:else}
            <div class="ep-list">
              {#each ytJobRows as { job, running, ribbon } (job.job_id)}
                <div class={['ep-row', { running }]} in:fly={{ y: 8, duration: 220 }}>
                  <div class="ep-main">
                    <div class="ep-head">
                      <span class="ep-num">YT</span>
                      <div class="ep-info">
                        <div class="ep-title">{job.title}</div>
                        <div class="ep-meta">
                          {job.youtube_url ?? ''}{job.elapsed_s ? ` · ${job.cue_count} cues in ${job.elapsed_s}s` : ''}
                        </div>
                        {#if job.error_message}
                          <div class="ep-err">{job.error_message}</div>
                        {/if}
                      </div>
                    </div>
                    <div class="ep-tail">
                      <div class="tracks">
                        {#if job.stage === 'done'}
                          <span class="track-pill track-ok">EN · AR ready</span>
                        {:else if job.stage === 'failed'}
                          <span class="track-pill track-err">Failed</span>
                        {:else}
                          <span class="track-pill track-live">{job.stage}</span>
                        {/if}
                      </div>
                      {#if job.stage === 'done'}
                        <a
                          class="btn-sm"
                          href={IS_DEMO ? '#srt-en' : `/api/v1/jobs/${job.job_id}/srt/en`}
                          download={!IS_DEMO ? true : undefined}
                          onclick={(e) => {
                            if (IS_DEMO) {
                              e.preventDefault();
                              triggerSrtDownload(job.job_id, 'en');
                            }
                          }}
                        >EN .srt</a>
                        <a
                          class="btn-sm"
                          href={IS_DEMO ? '#srt-ar' : `/api/v1/jobs/${job.job_id}/srt/ar`}
                          download={!IS_DEMO ? true : undefined}
                          onclick={(e) => {
                            if (IS_DEMO) {
                              e.preventDefault();
                              triggerSrtDownload(job.job_id, 'ar');
                            }
                          }}
                        >AR .srt</a>
                      {:else if job.stage === 'failed'}
                        <button type="button" class="btn-sm" onclick={() => handleRetry(job.job_id)}>Retry</button>
                      {/if}
                    </div>
                  </div>
                  {#if ribbon}
                    <ChunkRibbon
                      stage={ribbon.stageLabel}
                      stat={ribbon.stat}
                      progress={ribbon.progress}
                      chunks={ribbon.chunks}
                      logoMode={ribbon.logoMode}
                      uid={job.job_id}
                    />
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {:else}
        {#key currentShow.rating_key}
          <div in:fly={{ y: 10, duration: 220, easing: cubicOut }}>
            <div class="show-header">
              <div>
                <div class="show-kicker">
                  Plex TV Library on {plexHost}{currentShow.year ? ` · ${currentShow.year}` : ''}
                </div>
                <h1 class="show-h1">
                  <span>{currentShow.title}</span>
                  {#if currentShow.title_ar}
                    <span class="ar-sub">{currentShow.title_ar}</span>
                  {/if}
                </h1>
                {#if currentShow.summary}
                  <p class="show-synopsis">{currentShow.summary}</p>
                {/if}
              </div>
              <div class="header-cta">
                <button
                  type="button"
                  class="btn-sm"
                  onclick={queueSeason}
                  disabled={nodeStatus.paused || seasonEpisodes.length === 0}
                >
                  <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <polygon points="5 3 19 12 5 21 5 3" />
                  </svg>
                  <span>Subtitle Season {selectedSeason}</span>
                </button>
              </div>
            </div>

            <div class="view-tabs" role="tablist">
              <button
                type="button"
                class="vtab"
                role="tab"
                aria-selected={activeTab === 'episodes'}
                onclick={() => (activeTab = 'episodes')}
              >
                Episodes ({seasonEpisodes.length})
              </button>
              <button
                type="button"
                class="vtab"
                role="tab"
                aria-selected={activeTab === 'glossary'}
                onclick={() => (activeTab = 'glossary')}
              >
                Show Glossary ({glossary?.characters.length ?? 0})
                {#if (glossary?.proposals.length ?? 0) > 0}
                  <span class="vtab-pill">+{glossary?.proposals.length} new</span>
                {/if}
              </button>
              <button
                type="button"
                class="vtab"
                role="tab"
                aria-selected={activeTab === 'inspect'}
                onclick={() => {
                  activeTab = 'inspect';
                  if (!inspectedJobId && showCompletedJobs[0]) {
                    void loadCues(showCompletedJobs[0].job_id);
                  }
                }}
              >
                Cue Inspector
              </button>
            </div>

            {#if activeTab === 'episodes'}
              {#if seasons.length > 1}
                <div class="season-bar">
                  {#each seasons as s (s)}
                    <button
                      type="button"
                      class={['season-pill', { active: selectedSeason === s }]}
                      onclick={() => (selectedSeason = s)}
                    >
                      Season {s}
                    </button>
                  {/each}
                </div>
              {/if}

              {#if loadingEpisodes}
                <p class="empty-note">Loading episodes from Plex...</p>
              {:else}
                <div class="ep-list" in:fade={{ duration: 150 }}>
                  {#each seasonEpisodeRows as { ep, job, running, ribbon }, idx (ep.rating_key)}
                    <div
                      class={['ep-row', { running }]}
                      in:fly={{ y: 8, duration: 200, delay: Math.min(idx * 25, 250), easing: cubicOut }}
                    >
                      <div class="ep-main">
                        <div class="ep-head">
                          <span class="ep-num">{ep.code}</span>
                          <div class="ep-info">
                            <div class="ep-title">{ep.title || ep.code}</div>
                            <div class="ep-meta">
                              {formatDurationMs(ep.duration_ms)} · {ep.file_name}
                              {#if job?.elapsed_s}
                                {` · ${job.cue_count} cues in ${job.elapsed_s}s`}
                              {/if}
                            </div>
                            {#if job?.error_message}
                              <div class="ep-err">{job.error_message}</div>
                            {/if}
                          </div>
                        </div>

                        <div class="ep-tail">
                          <div class="tracks">
                            {#if running && job}
                              <span class="track-pill track-live">{job.stage}</span>
                            {:else if job?.stage === 'failed'}
                              <span class="track-pill track-err">Failed</span>
                            {:else if job?.plex_injected || (ep.has_en_sub && ep.has_ar_sub)}
                              <span class="track-pill track-ok">
                                <svg class="ic-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                  <polyline points="20 6 9 17 4 12" />
                                </svg>
                                <span>In Plex · EN · AR</span>
                              </span>
                            {:else if ep.has_en_sub}
                              <span class="track-pill track-ok">In Plex · EN</span>
                            {:else if job?.stage === 'done'}
                              <span class="track-pill track-ok">SRTs Ready</span>
                            {:else}
                              <span class="track-pill track-miss">No English subs</span>
                            {/if}
                          </div>

                          {#if running}
                            <button type="button" class="btn-sm" disabled>Working...</button>
                          {:else if job?.stage === 'failed'}
                            <button type="button" class="btn-sm" onclick={() => handleRetry(job.job_id)}>
                              Retry
                            </button>
                          {:else if job?.stage === 'done'}
                            <button
                              type="button"
                              class="btn-sm"
                              onclick={() => {
                                activeTab = 'inspect';
                                void loadCues(job.job_id);
                              }}
                            >
                              Inspect cues
                            </button>
                          {:else}
                            <button
                              type="button"
                              class="btn-primary"
                              disabled={nodeStatus.paused}
                              onclick={() => queueEpisode(ep)}
                            >
                              <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <rect x="2" y="4" width="20" height="16" rx="2" />
                                <path d="M7 15h4" />
                                <path d="M15 15h2" />
                                <path d="M7 11h2" />
                                <path d="M13 11h4" />
                              </svg>
                              <span>Generate Subtitles</span>
                            </button>
                          {/if}
                        </div>
                      </div>

                      {#if ribbon && job}
                        <ChunkRibbon
                          stage={ribbon.stageLabel}
                          stat={ribbon.stat}
                          progress={ribbon.progress}
                          chunks={ribbon.chunks}
                          logoMode={ribbon.logoMode}
                          uid={job.job_id}
                        />
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            {:else if activeTab === 'glossary'}
              <div in:fade={{ duration: 150 }}>
                {#if (glossary?.proposals.length ?? 0) > 0}
                  <div class="glossary-banner" transition:slide={{ duration: 240, easing: cubicOut }}>
                    <div>
                      <strong>{glossary?.proposals.length} character(s) discovered automatically</strong>
                      <div class="banner-sub">
                        {glossary?.proposals.map((p) => `${p.en} (${p.ar})`).join(' · ')}
                      </div>
                    </div>
                    <button type="button" class="btn-primary" onclick={approveProposals}>
                      <span>Approve all</span>
                    </button>
                  </div>
                {/if}

                <table class="glossary-table">
                  <thead>
                    <tr>
                      <th>Arabic</th>
                      <th>English spelling</th>
                      <th>Role / dialect note</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each glossary?.characters ?? [] as entry (entry.id ?? entry.ar)}
                      <tr in:fly={{ y: 6, duration: 180 }}>
                        <td class="ar-cell">{entry.ar}</td>
                        <td class="en-cell">{entry.en}</td>
                        <td class="note-cell">{entry.note ?? ''}</td>
                        <td class="del-cell">
                          {#if entry.id !== undefined}
                            <button
                              type="button"
                              class="btn-ghost"
                              onclick={() => removeGlossaryEntry(entry.id)}
                            >
                              Remove
                            </button>
                          {/if}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>

                <form class="add-gloss" onsubmit={addGlossaryEntry}>
                  <input type="text" bind:value={newCharAr} placeholder="Arabic (e.g. أم هناء)" dir="rtl" />
                  <input type="text" bind:value={newCharEn} placeholder="English (e.g. Umm Hana'a)" />
                  <input type="text" bind:value={newCharNote} placeholder="Role or note (optional)" />
                  <button type="submit" class="btn-sm">Add entry</button>
                </form>
              </div>
            {:else}
              <div in:fade={{ duration: 150 }}>
                {#if !inspectedJob}
                  <p class="empty-note">Generate subtitles on an episode to inspect and edit cues here.</p>
                {:else}
                  <div class="inspector-head">
                    <div>
                      <strong>{currentShow.title} · {inspectedJob.episode_code ?? inspectedJob.title}</strong>
                      <span class="insp-sub">Edit any line below and re-inject into Plex on {plexHost}</span>
                    </div>
                    <div class="insp-actions">
                      <a
                        class="btn-sm"
                        href={IS_DEMO ? '#srt-en' : `/api/v1/jobs/${inspectedJob.job_id}/srt/en`}
                        download={!IS_DEMO ? true : undefined}
                        onclick={(e) => {
                          if (IS_DEMO && inspectedJob) {
                            e.preventDefault();
                            triggerSrtDownload(inspectedJob.job_id, 'en');
                          }
                        }}
                      >EN .srt</a>
                      <a
                        class="btn-sm"
                        href={IS_DEMO ? '#srt-ar' : `/api/v1/jobs/${inspectedJob.job_id}/srt/ar`}
                        download={!IS_DEMO ? true : undefined}
                        onclick={(e) => {
                          if (IS_DEMO && inspectedJob) {
                            e.preventDefault();
                            triggerSrtDownload(inspectedJob.job_id, 'ar');
                          }
                        }}
                      >AR .srt</a>
                      <button
                        type="button"
                        class="btn-primary"
                        disabled={savingCues}
                        onclick={saveAndReinject}
                      >
                        <span>{savingCues ? 'Uploading...' : 'Save & Re-inject to Plex'}</span>
                      </button>
                    </div>
                  </div>

                  {#if activeCue}
                    <div class="cinema-preview">
                      <div class="cinema-meta">
                        #{activeCue.id} · {formatTimestampMs(activeCue.start_ms)} · {activeCue.speaker ?? 'Unknown'} · {activeCue.cps} CPS
                      </div>
                      <div class="cinema-en">{activeCue.en ?? ''}</div>
                      <div class="cinema-ar">{activeCue.ar}</div>
                    </div>
                  {/if}

                  {#if loadingCues}
                    <p class="empty-note">Loading cues...</p>
                  {:else}
                    <div class="cue-list">
                      {#each cues as cue (cue.id)}
                        <div
                          class={['cue-row', { selected: activeCue?.id === cue.id }]}
                          role="button"
                          tabindex="0"
                          onclick={() => (selectedCueId = cue.id)}
                          onkeydown={(e) => {
                            if (e.key === 'Enter') selectedCueId = cue.id;
                          }}
                        >
                          <div class="cue-ts">
                            <span>#{cue.id} · {formatTimestampMs(cue.start_ms)}</span>
                            <span class="cue-spk">{cue.speaker ?? 'Unknown'}</span>
                          </div>
                          <input
                            class="cue-input"
                            type="text"
                            bind:value={cue.en}
                            onfocus={() => (selectedCueId = cue.id)}
                            oninput={() => {
                              dirtyCueIds[cue.id] = true;
                              const durS = Math.max(0.3, (cue.end_ms - cue.start_ms) / 1000);
                              const chars = (cue.en ?? '').replace(/\r?\n/g, '').length;
                              cue.cps = Math.round((chars / durS) * 10) / 10;
                            }}
                          />
                          <div class="ar-cell">{cue.ar}</div>
                        </div>
                      {/each}
                    </div>
                  {/if}
                {/if}
              </div>
            {/if}
          </div>
        {/key}
      {/if}
    </div>
  </main>
</div>

{#if toast}
  <div class="toast" role="status" transition:fly={{ y: 14, duration: 220, easing: cubicOut }}>
    {toast}
  </div>
{/if}

<style>
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
  }
  .ic { width: 13.5px; height: 13.5px; flex-shrink: 0; }
  .ic-xs { width: 11.5px; height: 11.5px; flex-shrink: 0; }
  .ic-md { width: 15px; height: 15px; flex-shrink: 0; }
  @keyframes spinIcon { to { transform: rotate(360deg); } }
  .spin { animation: spinIcon 0.8s linear infinite; }

  .app {
    display: grid;
    grid-template-columns: 256px minmax(0, 1fr);
    min-height: 100vh;
  }
  @media (max-width: 820px) {
    .app { grid-template-columns: 1fr; }
    .rail { border-right: none; border-bottom: 1px solid var(--hairline); }
  }
  .rail {
    background: var(--basalt-0);
    border-right: 1px solid var(--hairline);
    padding: 16px 12px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    position: sticky;
    top: 0;
    height: 100vh;
  }
  @media (max-width: 820px) {
    .rail { position: static; height: auto; }
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px;
    cursor: pointer;
    user-select: none;
  }
  .brand-name {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: var(--ink-1);
  }
  .brand-tag {
    font-size: 10.5px;
    color: var(--ink-3);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    margin-left: auto;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--hairline);
  }
  .brand-tag.demo {
    color: var(--brass-bright);
    background: var(--brass-soft);
    border-color: rgba(200, 150, 62, 0.38);
  }
  .rail-label {
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-3);
    padding: 0 8px 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .rail-empty {
    font-size: 12px;
    color: var(--ink-3);
    padding: 8px 10px;
  }
  .plex-dot {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10.5px;
    text-transform: none;
    letter-spacing: 0;
    color: var(--sage-ok);
  }
  .plex-dot::before {
    content: '';
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--sage-ok);
  }
  .plex-dot.off { color: var(--naranj-warn); }
  .plex-dot.off::before { background: var(--naranj-warn); }
  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .shows-scroll {
    max-height: 48vh;
    overflow-y: auto;
    padding-right: 2px;
  }
  .rail-search {
    padding: 0 4px 8px;
  }
  .rail-search input {
    width: 100%;
    background: var(--basalt-inset);
    border: 1px solid var(--hairline);
    border-radius: 7px;
    padding: 6px 9px;
    color: var(--ink-1);
    font-size: 12px;
  }
  .rail-search input:focus {
    outline: none;
    border-color: var(--qashani-bright);
  }
  .rail-search input::placeholder {
    color: var(--ink-3);
  }
  .show-btn {
    position: relative;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 8px 10px 8px 14px;
    color: var(--ink-2);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    transition: background 0.15s, color 0.15s, border-color 0.15s;
  }
  .show-btn:hover { background: var(--basalt-1); color: var(--ink-1); }
  .show-btn[aria-current='true'] {
    background: var(--basalt-1);
    border-color: var(--hairline-strong);
    color: var(--ink-1);
  }
  .active-bar {
    position: absolute;
    left: 4px;
    top: 8px;
    bottom: 8px;
    width: 2.5px;
    border-radius: 99px;
    background: var(--brass);
    transform: scaleY(0);
    opacity: 0;
    transition: transform 0.22s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.18s;
  }
  .active-bar.visible { transform: scaleY(1); opacity: 1; }
  .show-titles { display: flex; flex-direction: column; min-width: 0; }
  .show-en {
    font-size: 13.5px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .show-ar {
    font-size: 11.5px;
    color: var(--ink-3);
    direction: rtl;
    text-align: left;
  }
  .show-cov {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--ink-3);
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
  }
  .show-btn[aria-current='true'] .show-cov { color: var(--brass-bright); }
  .rail-footer { margin-top: auto; display: flex; flex-direction: column; gap: 10px; }
  .node-card {
    background: var(--basalt-1);
    border: 1px solid var(--hairline);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .node-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .node-status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-1);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--sage-ok);
    transition: background 0.2s;
  }
  .dot.working {
    background: var(--brass-bright);
    animation: pulseRing 1.5s ease-out infinite;
  }
  .dot.paused { background: var(--naranj-warn); }
  .dot.offline { background: var(--ink-4); }
  .node-meta { font-size: 11px; color: var(--ink-3); font-family: var(--font-mono); }

  .btn-ghost {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: transparent;
    color: var(--ink-2);
    border: 1px solid var(--hairline-strong);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: border-color 0.15s, color 0.15s;
  }
  .btn-ghost:hover { color: var(--ink-1); border-color: var(--brass); }

  .main { display: flex; flex-direction: column; min-width: 0; }
  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 12px 24px;
    border-bottom: 1px solid var(--hairline);
    background: linear-gradient(180deg, rgba(19, 25, 28, 0.72) 0%, rgba(14, 18, 20, 0.2) 100%);
  }
  @media (max-width: 720px) { .topbar { padding: 12px 16px; } }
  .ingest-bar {
    flex: 1;
    min-width: 240px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--basalt-inset);
    border: 1px solid var(--hairline-strong);
    border-radius: 9px;
    padding: 4px 5px 4px 11px;
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.35);
    transition: border-color 0.16s, box-shadow 0.16s;
  }
  .ingest-bar:focus-within {
    border-color: var(--qashani-bright);
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.35), 0 0 0 2px rgba(18, 132, 122, 0.18);
  }
  .ingest-icon { color: var(--ink-3); display: inline-flex; align-items: center; }
  .ingest-bar:focus-within .ingest-icon { color: var(--brass-bright); }
  .ingest-bar input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    outline: none;
    color: var(--ink-1);
    font-size: 13px;
    padding: 4px 0;
  }
  .ingest-bar input::placeholder { color: var(--ink-3); }
  .ingest-submit {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: var(--qashani);
    color: var(--ink-1);
    border: 1px solid rgba(200, 150, 62, 0.55);
    border-radius: 6px;
    padding: 5px 11px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .ingest-submit:hover:not(:disabled) { background: var(--qashani-bright); }
  .ingest-submit:disabled {
    background: var(--basalt-2);
    border-color: var(--hairline);
    color: var(--ink-3);
    cursor: default;
  }
  .topbar-actions { display: flex; align-items: center; gap: 8px; }
  .sync-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    background: var(--basalt-1);
    color: var(--ink-1);
    border: 1px solid var(--hairline-strong);
    border-radius: 9px;
    padding: 7px 12px;
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .sync-btn:hover:not(:disabled) { background: var(--basalt-2); border-color: var(--brass); }
  .sync-btn:disabled { opacity: 0.65; cursor: wait; }
  .sync-host {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--sage-ok);
    background: var(--sage-soft);
    border: 1px solid rgba(60, 163, 124, 0.25);
    padding: 1px 6px;
    border-radius: 99px;
  }

  .btn-sm {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--basalt-2);
    color: var(--ink-1);
    border: 1px solid var(--hairline-strong);
    border-radius: 7px;
    padding: 6px 11px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    text-decoration: none;
  }
  .btn-sm:hover:not(:disabled) { border-color: var(--qashani-bright); }
  .btn-sm:disabled { opacity: 0.5; cursor: not-allowed; }
  .btn-primary {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    background: var(--qashani);
    color: var(--ink-1);
    border: 1px solid var(--brass);
    border-radius: 7px;
    padding: 7px 14px;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .btn-primary:hover:not(:disabled) {
    background: var(--qashani-bright);
    box-shadow: 0 0 0 1px rgba(232, 190, 106, 0.35);
  }
  .btn-primary:disabled { opacity: 0.45; cursor: not-allowed; }

  .stage { padding: 26px 24px 64px; max-width: 960px; width: 100%; }
  @media (max-width: 720px) { .stage { padding: 20px 16px 56px; } }
  .err-banner {
    background: rgba(217, 119, 87, 0.12);
    border: 1px solid rgba(217, 119, 87, 0.4);
    color: #f3a68a;
    border-radius: 8px;
    padding: 10px 14px;
    font-size: 13px;
    margin-bottom: 16px;
  }
  .show-header {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
    padding-bottom: 20px;
    border-bottom: 1px solid var(--hairline);
  }
  .show-kicker {
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--brass-bright);
    margin-bottom: 4px;
  }
  .show-h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.025em;
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }
  .ar-sub { font-size: 20px; font-weight: 400; color: var(--ink-2); direction: rtl; }
  .show-synopsis { margin: 8px 0 0; color: var(--ink-2); font-size: 13.5px; max-width: 600px; }

  .view-tabs {
    display: flex;
    gap: 20px;
    margin-top: 16px;
    border-bottom: 1px solid var(--hairline);
  }
  .vtab {
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    padding: 8px 2px 10px;
    font-size: 13px;
    font-weight: 500;
    color: var(--ink-3);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .vtab:hover { color: var(--ink-2); }
  .vtab[aria-selected='true'] { color: var(--ink-1); border-bottom-color: var(--brass); }
  .vtab-pill {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 99px;
    background: var(--brass-soft);
    color: var(--brass-bright);
    font-weight: 600;
  }

  .season-bar { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 14px; }
  .season-pill {
    background: var(--basalt-1);
    color: var(--ink-2);
    border: 1px solid var(--hairline);
    border-radius: 6px;
    padding: 4px 10px;
    font-size: 12px;
    cursor: pointer;
  }
  .season-pill.active {
    background: var(--qashani-soft);
    border-color: var(--brass);
    color: var(--ink-1);
  }

  .ep-list { margin-top: 16px; display: flex; flex-direction: column; gap: 8px; }
  .ep-row {
    background: var(--basalt-1);
    border: 1px solid var(--hairline);
    border-radius: 10px;
    padding: 14px 16px;
  }
  .ep-row:hover { border-color: var(--hairline-strong); }
  .ep-row.running {
    animation: subtleGlow 2.4s ease-in-out infinite;
    background: linear-gradient(180deg, #141e21 0%, #12181b 100%);
  }
  .ep-main { display: flex; align-items: center; justify-content: space-between; gap: 14px; }
  .ep-head { display: flex; align-items: center; gap: 14px; min-width: 0; flex: 1; }
  .ep-tail { display: flex; align-items: center; gap: 10px; flex-shrink: 0; }
  @media (max-width: 720px) {
    .ep-main { flex-direction: column; align-items: stretch; gap: 12px; }
    .ep-tail { justify-content: space-between; padding-top: 10px; border-top: 1px solid var(--hairline); }
  }
  .ep-num {
    font-family: var(--font-mono);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ink-3);
    font-variant-numeric: tabular-nums;
    width: 52px;
    flex-shrink: 0;
  }
  .ep-info { min-width: 0; flex: 1; }
  .ep-title { font-size: 14.5px; font-weight: 600; color: var(--ink-1); overflow-wrap: anywhere; }
  .ep-meta {
    font-size: 12px;
    color: var(--ink-3);
    margin-top: 2px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  .ep-err { font-size: 11.5px; color: #f3a68a; margin-top: 4px; }
  .tracks { display: flex; align-items: center; gap: 6px; }
  .track-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 6px;
    letter-spacing: 0.02em;
  }
  .track-ok {
    background: var(--sage-soft);
    color: var(--sage-ok);
    border: 1px solid rgba(60, 163, 124, 0.28);
  }
  .track-miss { color: var(--ink-3); border: 1px solid var(--hairline); }
  .track-live {
    background: var(--brass-soft);
    color: var(--brass-bright);
    border: 1px solid rgba(200, 150, 62, 0.35);
  }
  .track-err {
    background: rgba(217, 119, 87, 0.15);
    color: #f3a68a;
    border: 1px solid rgba(217, 119, 87, 0.35);
  }

  .glossary-banner {
    margin-top: 16px;
    background: rgba(200, 150, 62, 0.09);
    border: 1px solid rgba(200, 150, 62, 0.34);
    border-radius: 10px;
    padding: 12px 16px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .banner-sub { font-size: 12px; color: var(--ink-2); margin-top: 2px; }
  .glossary-table { width: 100%; border-collapse: collapse; margin-top: 14px; font-size: 13px; }
  .glossary-table th, .glossary-table td {
    text-align: left;
    padding: 10px 10px;
    border-bottom: 1px solid var(--hairline);
  }
  .glossary-table th {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-3);
    font-weight: 500;
  }
  .ar-cell { direction: rtl; font-size: 14.5px; color: var(--ink-1); }
  .en-cell { font-weight: 500; }
  .note-cell { color: var(--ink-2); }
  .del-cell { text-align: right; }
  .add-gloss {
    margin-top: 14px;
    display: grid;
    grid-template-columns: 1fr 1fr 1.4fr auto;
    gap: 8px;
  }
  @media (max-width: 680px) { .add-gloss { grid-template-columns: 1fr; } }
  .add-gloss input {
    background: var(--basalt-inset);
    border: 1px solid var(--hairline);
    border-radius: 7px;
    padding: 7px 10px;
    color: var(--ink-1);
    font-size: 12.5px;
  }
  .add-gloss input:focus { outline: none; border-color: var(--qashani-bright); }

  .inspector-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    margin: 16px 0 12px;
  }
  .insp-sub { color: var(--ink-3); font-size: 12px; margin-left: 8px; }
  .insp-actions { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .cinema-preview {
    background: #080b0c;
    border: 1px solid var(--hairline-strong);
    border-radius: 10px;
    padding: 16px 20px;
    text-align: center;
    margin-bottom: 14px;
  }
  .cinema-meta {
    font-size: 11px;
    color: var(--brass-bright);
    font-family: var(--font-mono);
    margin-bottom: 6px;
  }
  .cinema-en { font-size: 18px; font-weight: 500; white-space: pre-line; line-height: 1.35; }
  .cinema-ar { font-size: 15px; color: #9ec5c1; direction: rtl; margin-top: 6px; }
  .cue-list { display: flex; flex-direction: column; gap: 6px; }
  .cue-row {
    background: var(--basalt-1);
    border: 1px solid var(--hairline);
    border-radius: 8px;
    padding: 10px 14px;
    display: grid;
    grid-template-columns: 98px 1fr 1fr;
    gap: 12px;
    align-items: center;
    cursor: pointer;
  }
  .cue-row:hover { border-color: var(--hairline-strong); }
  .cue-row.selected {
    border-color: rgba(200, 150, 62, 0.55);
    background: rgba(11, 99, 91, 0.14);
  }
  @media (max-width: 720px) { .cue-row { grid-template-columns: 1fr; gap: 6px; } }
  .cue-ts {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--brass-bright);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cue-spk { color: var(--ink-3); font-family: var(--font-sans); font-size: 11px; }
  .cue-input {
    width: 100%;
    background: var(--basalt-inset);
    border: 1px solid var(--hairline);
    border-radius: 6px;
    padding: 6px 9px;
    color: var(--ink-1);
    font-size: 13px;
  }
  .cue-input:focus { outline: none; border-color: var(--brass); }
  .empty-note { margin-top: 18px; color: var(--ink-3); font-size: 13px; }
  .toast {
    position: fixed;
    right: 22px;
    bottom: 22px;
    background: var(--basalt-2);
    border: 1px solid var(--brass);
    color: var(--ink-1);
    padding: 10px 16px;
    border-radius: 8px;
    font-size: 13px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    z-index: 40;
  }
</style>
