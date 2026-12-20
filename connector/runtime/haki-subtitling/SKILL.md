---
name: haki-subtitling
description: Levantine Arabic TV show transcription, English subtitle translation, and continuity workflow for Haki MCP workers.
---

# Haki subtitling runtime guide

Follow this playbook whenever working on a chunk or stitch job through `haki-connector`.

## Step 1: Arabic transcription (direct audio)

1. Call `haki_claim_chunk` to claim a lease and receive `local_audio_path`, `duration_ms`, `vad_segments`, `prev_tail_cues`, and the show `glossary`.
2. Listen to `local_audio_path` natively using `read_file` with `AudioOptions`.
3. Transcribe every spoken Arabic line faithfully in the register spoken:
   - Keep Syrian Levantine dialect verbatim where characters speak colloquially (for example: `هلق`, `قديش`, `تقبرني`, `بلا هالموشح`, `عشقانك`).
   - Keep Modern Standard Arabic verbatim during literary narration.
   - Ignore background scores, radio songs, and distant ambient Adhan unless actively recited by a character.
4. Keep timestamps local to the chunk (`0` to `duration_ms`), split long monologues into 1 to 5 second subtitle cues, and label speakers from the glossary when clear (otherwise `"Unknown"`).
5. Propose any new recurring character names heard in the chunk via `glossary_proposals` in `haki_submit_chunk`.

## Step 2: English translation and continuity

1. Translate Levantine idioms, endearments, oaths, and sarcasm into natural English TV dialogue. Never translate Damascene idioms literally.
2. Preserve literary tone during narration.
3. Enforce subtitle formatting:
   - Maximum 2 lines per cue, target 42 characters or fewer per line.
   - Keep reading speed near or below 17 to 20 characters per second.
4. Use exact character spellings from the show glossary and harmonize speakers across chunk boundaries during `haki_claim_stitch` / `haki_submit_stitch`.
