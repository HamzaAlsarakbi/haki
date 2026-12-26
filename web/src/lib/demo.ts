import type {
  ChunkStatusItem,
  JobSummary,
  NodeStatusResponse,
  PlexEpisodeItem,
  PlexShowItem,
  PlexShowsResponse,
  ShowGlossary,
  SubtitleCue,
} from './api';

const ABU_JANTI_CUES: SubtitleCue[] = [
  {
    id: 1,
    start_ms: 207_000,
    end_ms: 208_500,
    speaker: 'Susu',
    ar: 'خسة؟',
    en: 'A lettuce?',
    cps: 6.7,
  },
  {
    id: 2,
    start_ms: 209_000,
    end_ms: 211_700,
    speaker: 'Abu Janti',
    ar: 'إي والله يا سوسو، ورقة خسة.',
    en: 'I swear, Susu, a lettuce leaf.',
    cps: 11.1,
  },
  {
    id: 3,
    start_ms: 212_000,
    end_ms: 214_000,
    speaker: 'Susu',
    ar: 'ولي عالكسرة إن شاء الله.',
    en: 'Ugh, what a letdown!',
    cps: 10.0,
  },
  {
    id: 4,
    start_ms: 214_300,
    end_ms: 216_800,
    speaker: 'Susu',
    ar: 'لك أنا بعرف الواحد إذا حب وعشق بيهدي',
    en: "When a guy's in love, he gifts...",
    cps: 13.6,
  },
  {
    id: 5,
    start_ms: 216_900,
    end_ms: 219_000,
    speaker: 'Susu',
    ar: 'طابة، كرة قدم، جرابات،',
    en: 'a ball, a soccer ball, socks,',
    cps: 14.3,
  },
  {
    id: 6,
    start_ms: 219_200,
    end_ms: 221_400,
    speaker: 'Susu',
    ar: 'صورة لشي لاعب،',
    en: 'a photo of some player,',
    cps: 10.5,
  },
  {
    id: 7,
    start_ms: 221_600,
    end_ms: 223_200,
    speaker: 'Susu',
    ar: 'إيه بس مو خسة!',
    en: 'not a lettuce!',
    cps: 8.8,
  },
  {
    id: 8,
    start_ms: 224_100,
    end_ms: 227_400,
    speaker: 'Abu Janti',
    ar: 'لك يا زلمة خليها على الله، السيارة واقفة بالشمس.',
    en: 'Leave it to God, man, the taxi is baking in the sun.',
    cps: 15.8,
  },
  {
    id: 9,
    start_ms: 228_000,
    end_ms: 230_900,
    speaker: 'Abu Laila',
    ar: 'اطلع يا ملك، الزباين ناطرين عند الساحة.',
    en: 'Hop in, King, fares are waiting by the square.',
    cps: 15.9,
  },
];

const REGRET_CUES: SubtitleCue[] = [
  {
    id: 1,
    start_ms: 261_000,
    end_ms: 262_900,
    speaker: 'Orwa',
    ar: 'إلى أين وصلنا يا الله؟',
    en: 'Where have we ended up, God?',
    cps: 14.7,
  },
  {
    id: 2,
    start_ms: 263_200,
    end_ms: 266_500,
    speaker: 'Orwa',
    ar: 'وماذا زرعنا لنحصد هذا الخراب كله؟',
    en: 'And what did we sow to reap all this ruin?',
    cps: 12.7,
  },
  {
    id: 3,
    start_ms: 269_000,
    end_ms: 272_100,
    speaker: 'Orwa',
    ar: 'لن تحصد القمح إن كنت قد زرعت شعيراً.',
    en: "You won't reap wheat if you sowed barley.",
    cps: 13.2,
  },
  {
    id: 4,
    start_ms: 272_400,
    end_ms: 275_700,
    speaker: 'Orwa',
    ar: 'ولن تحصد الشعير إن كنت قد زرعت شوكاً.',
    en: 'Nor will you reap barley if you sowed thorns.',
    cps: 13.3,
  },
  {
    id: 5,
    start_ms: 276_200,
    end_ms: 278_400,
    speaker: 'Orwa',
    ar: 'هذا أمر يعرفه حتى الأطفال الصغار.',
    en: 'Even little children know this.',
    cps: 14.5,
  },
  {
    id: 6,
    start_ms: 280_100,
    end_ms: 283_400,
    speaker: 'Orwa',
    ar: 'إذاً، علينا أن نغير شيئاً ما في صيغة السؤال.',
    en: 'So we must rephrase the question somehow.',
    cps: 12.4,
  },
  {
    id: 7,
    start_ms: 287_000,
    end_ms: 289_900,
    speaker: 'Orwa',
    ar: 'ما دام الجني هذه الكوارث كلها.',
    en: 'If the harvest is all these disasters.',
    cps: 13.4,
  },
];

const AHL_AL_GHARAM_CUES: SubtitleCue[] = [
  {
    id: 1,
    start_ms: 142_000,
    end_ms: 144_800,
    speaker: 'Narrator',
    ar: 'بعض الحكايا بتخلص قبل ما نلحق نفهم ليش بلشت.',
    en: 'Some stories end before we even grasp why they began.',
    cps: 18.9,
  },
  {
    id: 2,
    start_ms: 145_400,
    end_ms: 148_200,
    speaker: 'Rami',
    ar: 'وين مسافر هلق والليل على أبوابه؟',
    en: 'Where are you heading now with night falling?',
    cps: 16.1,
  },
  {
    id: 3,
    start_ms: 148_800,
    end_ms: 151_600,
    speaker: 'Nour',
    ar: 'لا تسألني قديش بقيت ناطرة، ما عاد تفرق.',
    en: "Don't ask how long I waited. It doesn't matter anymore.",
    cps: 19.6,
  },
  {
    id: 4,
    start_ms: 152_300,
    end_ms: 154_700,
    speaker: 'Rami',
    ar: 'تقبرني، اسمعيني دقيقة وحدة بس.',
    en: 'Please, just hear me out for one minute.',
    cps: 16.7,
  },
];

function computeCps(text: string, startMs: number, endMs: number): number {
  const durS = Math.max(0.3, (endMs - startMs) / 1000);
  const chars = text.replace(/\r?\n/g, '').length;
  return Math.round((chars / durS) * 10) / 10;
}

function makeChunks(
  prefix: string,
  stage: 'transcribe' | 'translate',
  count: number,
  doneCount: number,
  leasedCount: number
): ChunkStatusItem[] {
  return Array.from({ length: count }, (_, idx) => {
    let status = 'pending';
    if (idx < doneCount) status = 'done';
    else if (idx < doneCount + leasedCount) status = 'leased';
    return {
      chunk_id: `${prefix}_${stage}_${idx + 1}`,
      stage,
      chunk_index: idx + 1,
      status,
    };
  });
}

function formatSrtTs(ms: number): string {
  const hours = Math.floor(ms / 3_600_000);
  const rem1 = ms % 3_600_000;
  const mins = Math.floor(rem1 / 60_000);
  const rem2 = rem1 % 60_000;
  const secs = Math.floor(rem2 / 1000);
  const millis = rem2 % 1000;
  return `${String(hours).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')},${String(millis).padStart(3, '0')}`;
}

function renderSrt(cues: SubtitleCue[], lang: 'en' | 'ar'): string {
  const lines: string[] = [];
  let n = 1;
  for (const cue of cues) {
    const text = (lang === 'en' ? cue.en ?? '' : cue.ar).trim();
    if (!text) continue;
    lines.push(`${n}\n${formatSrtTs(cue.start_ms)} --> ${formatSrtTs(cue.end_ms)}\n${text}`);
    n += 1;
  }
  return `${lines.join('\n\n')}\n`;
}

function clone<T>(v: T): T {
  return structuredClone(v);
}

interface DemoState {
  paused: boolean;
  nextEntryId: number;
  nextJobNum: number;
  shows: PlexShowItem[];
  episodesByShow: Record<string, PlexEpisodeItem[]>;
  jobs: JobSummary[];
  cuesByJob: Record<string, SubtitleCue[]>;
  glossaries: Record<string, ShowGlossary>;
  tickCounter: number;
}

function createInitialState(): DemoState {
  const now = new Date().toISOString();

  const jobAbu10: JobSummary = {
    job_id: 'demo_abu_10',
    show_id: 'plex_abu_janti',
    title: 'Episode 10',
    episode_code: 'S01E10',
    source: 'plex',
    plex_rating_key: 'rk_abu_10',
    youtube_url: null,
    duration_ms: 2_780_000,
    stage: 'done',
    error_message: null,
    chunks_total: 10,
    chunks_done: 10,
    cue_count: 636,
    elapsed_s: 225.4,
    plex_injected: true,
    chunks: makeChunks('demo_abu_10', 'translate', 8, 8, 0),
    created_at: now,
    updated_at: now,
  };

  const jobAbu11: JobSummary = {
    job_id: 'demo_abu_11',
    show_id: 'plex_abu_janti',
    title: 'Episode 11',
    episode_code: 'S01E11',
    source: 'plex',
    plex_rating_key: 'rk_abu_11',
    youtube_url: null,
    duration_ms: 2_767_000,
    stage: 'translating',
    error_message: null,
    chunks_total: 8,
    chunks_done: 3,
    cue_count: 548,
    elapsed_s: null,
    plex_injected: false,
    chunks: [
      ...makeChunks('demo_abu_11', 'transcribe', 10, 10, 0),
      ...makeChunks('demo_abu_11', 'translate', 8, 3, 2),
    ],
    created_at: now,
    updated_at: now,
  };

  const jobAbu12: JobSummary = {
    job_id: 'demo_abu_12',
    show_id: 'plex_abu_janti',
    title: 'Episode 12',
    episode_code: 'S01E12',
    source: 'plex',
    plex_rating_key: 'rk_abu_12',
    youtube_url: null,
    duration_ms: 2_769_000,
    stage: 'transcribing',
    error_message: null,
    chunks_total: 10,
    chunks_done: 3,
    cue_count: 0,
    elapsed_s: null,
    plex_injected: false,
    chunks: makeChunks('demo_abu_12', 'transcribe', 10, 3, 3),
    created_at: now,
    updated_at: now,
  };

  const jobRegret1: JobSummary = {
    job_id: 'demo_regret_1',
    show_id: 'plex_regret',
    title: 'Pilot',
    episode_code: 'S01E01',
    source: 'plex',
    plex_rating_key: 'rk_regret_1',
    youtube_url: null,
    duration_ms: 2_542_000,
    stage: 'done',
    error_message: null,
    chunks_total: 10,
    chunks_done: 10,
    cue_count: 350,
    elapsed_s: 186.6,
    plex_injected: true,
    chunks: makeChunks('demo_regret_1', 'translate', 8, 8, 0),
    created_at: now,
    updated_at: now,
  };

  const jobAhl10: JobSummary = {
    job_id: 'demo_ahl_10',
    show_id: 'plex_ahl',
    title: 'Traveling Where?',
    episode_code: 'S01E10',
    source: 'plex',
    plex_rating_key: 'rk_ahl_10',
    youtube_url: null,
    duration_ms: 3_028_000,
    stage: 'done',
    error_message: null,
    chunks_total: 11,
    chunks_done: 11,
    cue_count: 618,
    elapsed_s: 358.5,
    plex_injected: true,
    chunks: makeChunks('demo_ahl_10', 'translate', 8, 8, 0),
    created_at: now,
    updated_at: now,
  };

  const jobAhl11: JobSummary = {
    job_id: 'demo_ahl_11',
    show_id: 'plex_ahl',
    title: 'O My Love',
    episode_code: 'S01E11',
    source: 'plex',
    plex_rating_key: 'rk_ahl_11',
    youtube_url: null,
    duration_ms: 3_051_000,
    stage: 'done',
    error_message: null,
    chunks_total: 11,
    chunks_done: 11,
    cue_count: 602,
    elapsed_s: 191.3,
    plex_injected: true,
    chunks: makeChunks('demo_ahl_11', 'translate', 8, 8, 0),
    created_at: now,
    updated_at: now,
  };

  const shows: PlexShowItem[] = [
    {
      rating_key: 'show_abu_janti',
      show_id: 'plex_abu_janti',
      title: 'Abu Janti',
      title_ar: 'أبو جانتي',
      year: 2010,
      summary:
        'A Damascene taxi driver known as the King of Taxis navigates colorful passengers across Damascus in a sharp Levantine comedy-drama.',
      episode_count: 5,
      subtitled_count: 1,
    },
    {
      rating_key: 'show_regret',
      show_id: 'plex_regret',
      title: 'Regret',
      title_ar: 'الندم',
      year: 2016,
      summary:
        'Orwa, a television screenwriter in Damascus, looks back across a decade of family fracture and social upheaval.',
      episode_count: 3,
      subtitled_count: 1,
    },
    {
      rating_key: 'show_ahl',
      show_id: 'plex_ahl',
      title: 'Those Who Fall in Love',
      title_ar: 'أهل الغرام',
      year: 2006,
      summary:
        'Each standalone episode follows a different Levantine love story tested by circumstance, family pressure, or pride.',
      episode_count: 4,
      subtitled_count: 2,
    },
  ];

  const episodesByShow: Record<string, PlexEpisodeItem[]> = {
    show_abu_janti: [
      {
        rating_key: 'rk_abu_10',
        season: 1,
        episode: 10,
        code: 'S01E10',
        title: 'Episode 10',
        duration_ms: 2_780_000,
        file_name: 'Abu.Janti.S01E10.1080p.mkv',
        part_key: '/library/parts/1010/file.mkv',
        has_en_sub: true,
        has_ar_sub: true,
        job: jobAbu10,
      },
      {
        rating_key: 'rk_abu_11',
        season: 1,
        episode: 11,
        code: 'S01E11',
        title: 'Episode 11',
        duration_ms: 2_767_000,
        file_name: 'Abu.Janti.S01E11.1080p.mkv',
        part_key: '/library/parts/1011/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: jobAbu11,
      },
      {
        rating_key: 'rk_abu_12',
        season: 1,
        episode: 12,
        code: 'S01E12',
        title: 'Episode 12',
        duration_ms: 2_769_000,
        file_name: 'Abu.Janti.S01E12.1080p.mkv',
        part_key: '/library/parts/1012/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: jobAbu12,
      },
      {
        rating_key: 'rk_abu_13',
        season: 1,
        episode: 13,
        code: 'S01E13',
        title: 'Episode 13',
        duration_ms: 2_773_000,
        file_name: 'Abu.Janti.S01E13.1080p.mkv',
        part_key: '/library/parts/1013/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
      {
        rating_key: 'rk_abu_14',
        season: 1,
        episode: 14,
        code: 'S01E14',
        title: 'Episode 14',
        duration_ms: 2_690_000,
        file_name: 'Abu.Janti.S01E14.1080p.mkv',
        part_key: '/library/parts/1014/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
    ],
    show_regret: [
      {
        rating_key: 'rk_regret_1',
        season: 1,
        episode: 1,
        code: 'S01E01',
        title: 'Pilot',
        duration_ms: 2_542_000,
        file_name: 'Regret.S01E01.1080p.mkv',
        part_key: '/library/parts/2001/file.mkv',
        has_en_sub: true,
        has_ar_sub: true,
        job: jobRegret1,
      },
      {
        rating_key: 'rk_regret_2',
        season: 1,
        episode: 2,
        code: 'S01E02',
        title: 'Episode 2',
        duration_ms: 2_615_000,
        file_name: 'Regret.S01E02.1080p.mkv',
        part_key: '/library/parts/2002/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
      {
        rating_key: 'rk_regret_3',
        season: 1,
        episode: 3,
        code: 'S01E03',
        title: 'Episode 3',
        duration_ms: 2_590_000,
        file_name: 'Regret.S01E03.1080p.mkv',
        part_key: '/library/parts/2003/file.mkv',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
    ],
    show_ahl: [
      {
        rating_key: 'rk_ahl_10',
        season: 1,
        episode: 10,
        code: 'S01E10',
        title: 'Traveling Where?',
        duration_ms: 3_028_000,
        file_name: 'Ahl.Al.Gharam.S01E10.mp4',
        part_key: '/library/parts/3010/file.mp4',
        has_en_sub: true,
        has_ar_sub: true,
        job: jobAhl10,
      },
      {
        rating_key: 'rk_ahl_11',
        season: 1,
        episode: 11,
        code: 'S01E11',
        title: 'O My Love',
        duration_ms: 3_051_000,
        file_name: 'Ahl.Al.Gharam.S01E11.mp4',
        part_key: '/library/parts/3011/file.mp4',
        has_en_sub: true,
        has_ar_sub: true,
        job: jobAhl11,
      },
      {
        rating_key: 'rk_ahl_12',
        season: 1,
        episode: 12,
        code: 'S01E12',
        title: "Desert's Rose",
        duration_ms: 3_064_000,
        file_name: 'Ahl.Al.Gharam.S01E12.mp4',
        part_key: '/library/parts/3012/file.mp4',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
      {
        rating_key: 'rk_ahl_201',
        season: 2,
        episode: 1,
        code: 'S02E01',
        title: 'The Quiet Alley',
        duration_ms: 2_890_000,
        file_name: 'Ahl.Al.Gharam.S02E01.mp4',
        part_key: '/library/parts/3201/file.mp4',
        has_en_sub: false,
        has_ar_sub: false,
        job: null,
      },
    ],
  };

  const glossaries: Record<string, ShowGlossary> = {
    plex_abu_janti: {
      show_id: 'plex_abu_janti',
      title_ar: 'أبو جانتي',
      title_en: 'Abu Janti',
      dialect: 'levantine-syrian',
      synopsis: 'Damascus taxi driver comedy-drama.',
      characters: [
        { id: 1, ar: 'أبو جانتي', en: 'Abu Janti', note: 'Lead taxi driver, Damascene vernacular', approved: true },
        { id: 2, ar: 'أبو ليلى', en: 'Abu Laila', note: 'Close friend and regular passenger', approved: true },
        { id: 3, ar: 'عواطف', en: 'Awatef', note: 'Abu Janti mother', approved: true },
      ],
      proposals: [
        { ar: 'سوسو', en: 'Susu', note: 'Discovered in S01E10', approved: false },
        { ar: 'سعيد', en: 'Saeed', note: 'Discovered in S01E11', approved: false },
        { ar: 'أبو النور', en: 'Abu Al-Nour', note: 'Discovered in S01E11', approved: false },
      ],
      terms: [],
    },
    plex_regret: {
      show_id: 'plex_regret',
      title_ar: 'الندم',
      title_en: 'Regret',
      dialect: 'levantine-syrian',
      synopsis: 'Damascus family and literary drama.',
      characters: [
        { id: 4, ar: 'عروة', en: 'Orwa', note: 'Screenwriter narrator, alternates MSA and Damascene', approved: true },
        { id: 5, ar: 'هناء', en: "Hana'a", note: 'Orwa partner', approved: true },
      ],
      proposals: [
        { ar: 'أم عوض', en: 'Umm Awad', note: 'Discovered in S01E01', approved: false },
        { ar: 'عبدو', en: 'Abdo', note: 'Discovered in S01E01', approved: false },
        { ar: 'سليم', en: 'Salim', note: 'Discovered in S01E01', approved: false },
        { ar: 'أبو فارس', en: 'Abu Fares', note: 'Discovered in S01E01', approved: false },
        { ar: 'رشا', en: 'Rasha', note: 'Discovered in S01E01', approved: false },
      ],
      terms: [],
    },
    plex_ahl: {
      show_id: 'plex_ahl',
      title_ar: 'أهل الغرام',
      title_en: 'Those Who Fall in Love',
      dialect: 'levantine-syrian',
      synopsis: 'Levantine romance anthology.',
      characters: [
        { id: 6, ar: 'رامي', en: 'Rami', note: 'S01E10 lead', approved: true },
        { id: 7, ar: 'نور', en: 'Nour', note: 'S01E10 lead', approved: true },
      ],
      proposals: [],
      terms: [],
    },
  };

  return {
    paused: false,
    nextEntryId: 20,
    nextJobNum: 100,
    shows,
    episodesByShow,
    jobs: [jobAbu12, jobAbu11, jobAbu10, jobRegret1, jobAhl11, jobAhl10],
    cuesByJob: {
      demo_abu_10: clone(ABU_JANTI_CUES),
      demo_regret_1: clone(REGRET_CUES),
      demo_ahl_10: clone(AHL_AL_GHARAM_CUES),
      demo_ahl_11: clone(AHL_AL_GHARAM_CUES),
    },
    glossaries,
    tickCounter: 0,
  };
}

let cachedState: DemoState | null = null;

function getState(): DemoState {
  if (!cachedState) cachedState = createInitialState();
  return cachedState;
}

function recomputeShowCounts() {
  const state = getState();
  for (const show of state.shows) {
    const eps = state.episodesByShow[show.rating_key] ?? [];
    show.episode_count = eps.length;
    show.subtitled_count = eps.filter((ep) => ep.has_en_sub || ep.job?.stage === 'done').length;
  }
}

function advanceJob(job: JobSummary) {
  const state = getState();
  const now = new Date().toISOString();
  if (job.stage === 'preparing' || job.stage === 'queued') {
    job.stage = 'transcribing';
    job.chunks_total = 10;
    job.chunks_done = 0;
    job.chunks = makeChunks(job.job_id, 'transcribe', 10, 0, 3);
    job.updated_at = now;
    return;
  }

  if (job.stage === 'transcribing') {
    const tr = job.chunks.filter((c) => c.stage === 'transcribe');
    const leasedIdx = tr.findIndex((c) => c.status === 'leased');
    if (leasedIdx !== -1) {
      tr[leasedIdx].status = 'done';
      const nextPending = tr.find((c) => c.status === 'pending');
      if (nextPending) nextPending.status = 'leased';
    }
    const doneCount = tr.filter((c) => c.status === 'done').length;
    job.chunks_done = doneCount;
    job.updated_at = now;
    if (doneCount >= tr.length) {
      job.stage = 'translating';
      job.cue_count = job.show_id === 'plex_regret' ? 384 : 582;
      const enChunks = makeChunks(job.job_id, 'translate', 8, 0, 3);
      job.chunks = [...tr, ...enChunks];
      job.chunks_total = enChunks.length;
      job.chunks_done = 0;
    }
    return;
  }

  if (job.stage === 'translating') {
    const tr = job.chunks.filter((c) => c.stage === 'transcribe');
    const en = job.chunks.filter((c) => c.stage === 'translate');
    const leasedIdx = en.findIndex((c) => c.status === 'leased');
    if (leasedIdx !== -1) {
      en[leasedIdx].status = 'done';
      const nextPending = en.find((c) => c.status === 'pending');
      if (nextPending) nextPending.status = 'leased';
    }
    const doneCount = en.filter((c) => c.status === 'done').length;
    job.chunks_done = doneCount;
    job.chunks = [...tr, ...en];
    job.updated_at = now;
    if (doneCount >= en.length) {
      job.stage = 'injecting';
    }
    return;
  }

  if (job.stage === 'injecting') {
    job.stage = 'done';
    job.elapsed_s = Number((184 + (state.tickCounter % 95) + 0.4).toFixed(1));
    job.plex_injected = job.source === 'plex';
    job.updated_at = now;

    if (!state.cuesByJob[job.job_id]) {
      const template =
        job.show_id === 'plex_regret'
          ? REGRET_CUES
          : job.show_id === 'plex_ahl'
            ? AHL_AL_GHARAM_CUES
            : ABU_JANTI_CUES;
      state.cuesByJob[job.job_id] = clone(template);
    }

    if (job.plex_rating_key) {
      for (const eps of Object.values(state.episodesByShow)) {
        for (const ep of eps) {
          if (ep.rating_key === job.plex_rating_key) {
            ep.has_en_sub = true;
            ep.has_ar_sub = true;
            ep.job = job;
          }
        }
      }
      recomputeShowCounts();
    }
  }
}

function stepSimulation() {
  const state = getState();
  if (state.paused) return;
  state.tickCounter += 1;
  const active = state.jobs.filter(
    (j) =>
      j.stage === 'queued' ||
      j.stage === 'preparing' ||
      j.stage === 'transcribing' ||
      j.stage === 'translating' ||
      j.stage === 'injecting'
  );
  // Advance up to 2 active jobs per poll tick so visitors see live concurrency
  for (const job of active.slice(0, 2)) {
    advanceJob(job);
  }
}

function activeWorkerCount(): number {
  const state = getState();
  if (state.paused) return 0;
  let total = 0;
  for (const j of state.jobs) {
    if (j.stage === 'preparing') total += 1;
    else if (j.stage === 'transcribing') {
      total += j.chunks.filter((c) => c.stage === 'transcribe' && c.status === 'leased').length;
    } else if (j.stage === 'translating') {
      total += j.chunks.filter((c) => c.stage === 'translate' && c.status === 'leased').length;
    } else if (j.stage === 'injecting') {
      total += 1;
    }
  }
  return Math.min(5, total);
}

export function downloadDemoSrt(jobId: string, lang: 'en' | 'ar'): void {
  const state = getState();
  const cues = state.cuesByJob[jobId] ?? ABU_JANTI_CUES;
  const job = state.jobs.find((j) => j.job_id === jobId);
  const stem = (job?.episode_code ?? job?.title ?? jobId).replace(/[^a-zA-Z0-9._-]+/g, '_');
  const content = renderSrt(cues, lang);
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `${stem}.${lang}.srt`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function createDemoApi() {
  const state = getState();
  return {
    getPlexShows: async (): Promise<PlexShowsResponse> => {
      recomputeShowCounts();
      return {
        configured: true,
        host: 'demo-sandbox',
        shows: clone(state.shows),
      };
    },

    getPlexEpisodes: async (ratingKey: string): Promise<{ episodes: PlexEpisodeItem[] }> => {
      const eps = state.episodesByShow[ratingKey] ?? [];
      return { episodes: clone(eps) };
    },

    getJobs: async (): Promise<{ jobs: JobSummary[] }> => {
      stepSimulation();
      return { jobs: clone(state.jobs) };
    },

    getJob: async (jobId: string): Promise<JobSummary> => {
      const job = state.jobs.find((j) => j.job_id === jobId);
      if (!job) throw new Error('Job not found');
      return clone(job);
    },

    createPlexJob: async (
      plexRatingKey: string,
      showId?: string,
      title?: string
    ): Promise<JobSummary> => {
      let targetEp: PlexEpisodeItem | null = null;
      let resolvedShowId = showId ?? 'plex_abu_janti';
      for (const [srk, eps] of Object.entries(state.episodesByShow)) {
        const found = eps.find((e) => e.rating_key === plexRatingKey);
        if (found) {
          targetEp = found;
          const show = state.shows.find((s) => s.rating_key === srk);
          if (show) resolvedShowId = show.show_id;
          break;
        }
      }

      const now = new Date().toISOString();
      const jobId = `demo_job_${++state.nextJobNum}`;
      const job: JobSummary = {
        job_id: jobId,
        show_id: resolvedShowId,
        title: title ?? targetEp?.title ?? 'Episode',
        episode_code: targetEp?.code ?? null,
        source: 'plex',
        plex_rating_key: plexRatingKey,
        youtube_url: null,
        duration_ms: targetEp?.duration_ms ?? 2_700_000,
        stage: 'preparing',
        error_message: null,
        chunks_total: 10,
        chunks_done: 0,
        cue_count: 0,
        elapsed_s: null,
        plex_injected: false,
        chunks: makeChunks(jobId, 'transcribe', 10, 0, 0),
        created_at: now,
        updated_at: now,
      };
      state.jobs.unshift(job);
      if (targetEp) targetEp.job = job;
      return clone(job);
    },

    createPlexSeasonJobs: async (
      showRatingKey: string,
      season: number,
      showId?: string
    ): Promise<{ jobs: JobSummary[] }> => {
      const eps = (state.episodesByShow[showRatingKey] ?? []).filter(
        (e) => e.season === season && !e.job && !e.has_en_sub
      );
      const created: JobSummary[] = [];
      for (const ep of eps) {
        const now = new Date().toISOString();
        const jobId = `demo_job_${++state.nextJobNum}`;
        const job: JobSummary = {
          job_id: jobId,
          show_id: showId ?? 'plex_abu_janti',
          title: ep.title,
          episode_code: ep.code,
          source: 'plex',
          plex_rating_key: ep.rating_key,
          youtube_url: null,
          duration_ms: ep.duration_ms,
          stage: 'preparing',
          error_message: null,
          chunks_total: 10,
          chunks_done: 0,
          cue_count: 0,
          elapsed_s: null,
          plex_injected: false,
          chunks: makeChunks(jobId, 'transcribe', 10, 0, 0),
          created_at: now,
          updated_at: now,
        };
        state.jobs.unshift(job);
        ep.job = job;
        created.push(clone(job));
      }
      return { jobs: created };
    },

    createYouTubeJob: async (youtubeUrl: string): Promise<JobSummary> => {
      const now = new Date().toISOString();
      const jobId = `demo_yt_${++state.nextJobNum}`;
      const job: JobSummary = {
        job_id: jobId,
        show_id: 'youtube',
        title: 'Damascus Street Interview (YouTube Demo)',
        episode_code: null,
        source: 'youtube',
        plex_rating_key: null,
        youtube_url: youtubeUrl,
        duration_ms: 1_240_000,
        stage: 'preparing',
        error_message: null,
        chunks_total: 6,
        chunks_done: 0,
        cue_count: 0,
        elapsed_s: null,
        plex_injected: false,
        chunks: makeChunks(jobId, 'transcribe', 6, 0, 0),
        created_at: now,
        updated_at: now,
      };
      state.jobs.unshift(job);
      return clone(job);
    },

    retryJob: async (jobId: string): Promise<JobSummary> => {
      const job = state.jobs.find((j) => j.job_id === jobId);
      if (!job) throw new Error('Job not found');
      job.stage = 'preparing';
      job.error_message = null;
      return clone(job);
    },

    deleteJob: async (jobId: string): Promise<{ deleted: boolean }> => {
      state.jobs = state.jobs.filter((j) => j.job_id !== jobId);
      return { deleted: true };
    },

    getJobSubtitles: async (
      jobId: string
    ): Promise<{ job_id: string; cues: SubtitleCue[] }> => {
      const cues = state.cuesByJob[jobId] ?? ABU_JANTI_CUES;
      return { job_id: jobId, cues: clone(cues) };
    },

    patchJobCue: async (
      jobId: string,
      cueId: number,
      patch: { ar?: string; en?: string }
    ): Promise<{ updated: boolean }> => {
      const list = state.cuesByJob[jobId];
      if (list) {
        const cue = list.find((c) => c.id === cueId);
        if (cue) {
          if (patch.ar !== undefined) cue.ar = patch.ar;
          if (patch.en !== undefined) {
            cue.en = patch.en;
            cue.cps = computeCps(patch.en, cue.start_ms, cue.end_ms);
          }
        }
      }
      return { updated: true };
    },

    injectJob: async (jobId: string): Promise<{ ok: boolean; plex_injected: boolean }> => {
      const job = state.jobs.find((j) => j.job_id === jobId);
      if (job) job.plex_injected = job.source === 'plex';
      return { ok: true, plex_injected: job?.source === 'plex' };
    },

    getGlossary: async (showId: string): Promise<ShowGlossary> => {
      const g = state.glossaries[showId];
      if (!g) {
        return {
          show_id: showId,
          title_ar: '',
          title_en: showId,
          dialect: 'levantine-syrian',
          synopsis: '',
          characters: [],
          proposals: [],
          terms: [],
        };
      }
      return clone(g);
    },

    addGlossaryEntry: async (
      showId: string,
      entry: { ar: string; en: string; note: string }
    ): Promise<ShowGlossary> => {
      const g = state.glossaries[showId];
      if (!g) throw new Error('Show glossary not found');
      g.characters.push({
        id: ++state.nextEntryId,
        ar: entry.ar,
        en: entry.en,
        note: entry.note,
        approved: true,
      });
      return clone(g);
    },

    deleteGlossaryEntry: async (
      showId: string,
      entryId: number
    ): Promise<{ deleted: boolean }> => {
      const g = state.glossaries[showId];
      if (g) {
        g.characters = g.characters.filter((c) => c.id !== entryId);
      }
      return { deleted: true };
    },

    approveGlossary: async (showId: string): Promise<{ approved: number }> => {
      const g = state.glossaries[showId];
      if (!g) return { approved: 0 };
      const count = g.proposals.length;
      for (const p of g.proposals) {
        g.characters.push({
          id: ++state.nextEntryId,
          ar: p.ar,
          en: p.en,
          note: p.note,
          approved: true,
        });
      }
      g.proposals = [];
      return { approved: count };
    },

    getNodeStatus: async (): Promise<NodeStatusResponse> => ({
      online: true,
      node_id: 'demo-node',
      status: state.paused ? 'paused' : 'online',
      active_workers: activeWorkerCount(),
      paused: state.paused,
      last_seen_at: new Date().toISOString(),
    }),

    pauseNode: async (): Promise<{ paused: boolean }> => {
      state.paused = true;
      return { paused: true };
    },

    resumeNode: async (): Promise<{ paused: boolean }> => {
      state.paused = false;
      return { paused: false };
    },
  };
}
