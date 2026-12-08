# Simulating X's For You ranker with an LLM

## Source of truth
- Repo `xai-org/x-algorithm`. Weights are in `home-mixer/params/param.rs`. The formula is in `xai-value-model/scoring.rs`: Final = Σ weight_i × P(action_i), plus dwell heads. Phoenix losses are in `phoenix/xrex/models/loss_recsys.py`.
- Key weights: favorite 0.708, reply 5.0, repost 1.0, quote 5.0, share 2.118, share_via_dm 5.0, share_via_copy_link 20.0. Click, profile and follow-author weights are positive. not_interested, mute, block and report are large negatives. Re-sync from param.rs before trusting old numbers.

## Building the simulator
- Ask the LLM (Opus via `claude -p --json-schema`) for per-action probabilities for a *niche viewer* of this specific account. Give it realistic probability ranges.
- Negative actions are rare (a report is over 1000× less likely than a like), which is why their weights are big. Ranges that are too high make every score negative.
- Score = weighted sum per 1,000 impressions, **excluding the dwell-time heads**. Their units aren't pinned down in the public code; at face value they swamp everything, and agreement with real results was better without them. Report reading seconds separately.
- Dock the score for AI-sounding text and lint penalties.

## Context that made it work (measured on 48 blind real posts)
- With the bare prompt, agreement with real engagement was about chance.
- Adding an audience note raised clear-pair accuracy to about 63–66%. The note says the author is small, most viewers are followers or same-circle builders, specific easy-to-answer posts draw replies, and vague one-liners and off-topic posts get scrolled past.
- Adding the account's measured "works / doesn't work" patterns kept accuracy there.
- 10 anchor posts with real outcomes beat 5.
- Text alone does not predict view counts (Spearman ≈ 0).

## Calibration metric
- Use **clear-pair accuracy**: among pairs where one post earned ≥2× and >20 points per 1,000 views more, the share the simulator orders correctly (0.5 is chance). It's steadier than Spearman on small, noisy accounts.
- Use a deterministic split (sort by id, every 4th post becomes an anchor) so experiments are comparable. Run variants in parallel as separate processes, mindful of plan limits.

## Noise control
- Average 2 parallel runs (ensemble) when picking a winner.
- Put candidates and yardsticks in the **same call**. Cross-call comparisons are invalid.
