# Design — Hunch

> Mission, principles, architecture, and key decisions for
> contributors and maintainers.

---

## Mission

Hunch is a media filename parser built on Rust — not a port of
guessit, but a new tool with different goals.

guessit is a mature Python library with deep coverage of legacy
release conventions. Hunch respects that lineage but doesn't try
to replicate its outcomes. Instead, hunch is built for the future:

- **Match most of guessit's capabilities, not all its outputs.**
  guessit's test suite encodes years of edge cases, some of which
  reflect conventions that no longer exist or decisions we disagree
  with. Hunch aims for high coverage of real-world filenames, not
  test-for-test parity with guessit.

- **Evolve from real-world testing, not from a frozen fixture.**
  Hunch's test fixtures are living documents. When a real-world
  filename breaks expectations, the fixture grows. When a pattern
  turns out to be wrong, the fixture changes. Tests reflect what
  hunch *should* do, not what guessit *did* do.

- **Build for the future, not the past.** Reasonable backward
  compatibility matters, but it doesn't override correctness.
  When new evidence shows a better interpretation, hunch adopts
  it — with clear versioning and changelogs so users can adapt.

- **Rust as a platform choice, not a language preference.** Rust
  enables compile-time safety, single-binary deployment, and
  linear-time regex guarantees. These aren't nice-to-haves —
  they're structural advantages that shape the design (P3).

---

## Principles

Three foundational beliefs, in priority order, that drive every
design decision.

### P1: Easy to reason about

Users can trace why hunch produced a result. Contributors can add
patterns without understanding the engine.

This is the principle that prevents hunch from becoming guessit.
guessit is capable but hard to reason about — rebulk chains,
callbacks, validators, tags. Hunch chooses simplicity: fewer
concepts, self-contained modules, linear escalation paths. We'd
rather be slightly less capable than incomprehensible.

### P2: Predictable behavior

Same input, same output. Always.

Hunch is a deterministic function. Given the same filename, path,
and sibling context, it always produces the same result. When it
can't be confident, it says so honestly rather than guessing
silently. Users should always be able to understand *what to do*
when hunch is wrong.

A confident wrong answer is worse than an honest "I'm not sure."

### P3: Compile-time safety

Correctness is enforced before shipping, not at runtime.

No `unsafe` code, no runtime file loading, no external dependencies
at runtime. If it compiles, the binary is self-contained and the
regex engine is guaranteed linear-time. Runtime surprises are
structurally eliminated.

---

## Design Decisions

Each decision is derived from one or more principles. Some decisions
establish boundaries (library/CLI, data/code, engine/human); others
are standalone constraints.

### D1: Pure library, I/O-free (P2, P3)

The library (`hunch::hunch()`, `Pipeline::run()`) is a pure function:
filename, path, and sibling context in, metadata out. No network, no
database, no ML, no filesystem I/O. Deterministic by construction (P2).

The CLI is the only component that touches the filesystem: reading
directories for `--batch` and `--context`, printing to stdout/stderr.
This keeps the library embeddable, testable, and safe to call from
any context.

### D2: Vocabulary in TOML, logic in Rust (P1, P2, P3)

Simple pattern recognition ("is `x264` a codec?") lives in TOML
lookup tables — readable, auditable, contributors can add patterns
without deep Rust knowledge:

```toml
[exact]
x264 = "H.264"
hevc = "H.265"
```

Control flow (episode parsing, date detection, title extraction)
lives in Rust. The boundary is: if it's a vocabulary lookup, it's
TOML; if it needs branching or state, it's Rust.

#### When does a property go to TOML vs stay in Rust?

The D2 boundary in practice — use this table when adding a new
property or wondering why an existing one lives where it does:

| Question about your property | TOML | Rust |
|---|:---:|:---:|
| Fixed vocabulary lookup? (`x264` → `H.264`) | ✅ | |
| Single capture group → string substitution with `value = "{1}"`? | ✅ | |
| Needs >1 named capture group with semantic roles? | | ✅ |
| Requires post-match arithmetic? (WxH → ratio float) | | ✅ |
| Requires type conversion? (`trois` → 3, hex → bytes) | | ✅ |
| Cross-pattern coordination or span deduplication? | | ✅ |
| Validation beyond regex? (year range, CRC format) | | ✅ |
| Multiple regex variants with different output meanings? (YMD vs MDY) | | ✅ |

**Examples on each side:**

- ✅ **Vocabulary in TOML**: `audio_channels`, `audio_codec`,
  `audio_profile`, `color_depth`, `container`, `country`, `edition`,
  `episode_details`, `episode_format`, `frame_rate`, `other`,
  `screen_size`, `source`, `streaming_service`, `video_api`,
  `video_codec`, `video_profile` — plus the hybrid pair below.
- ✅ **Rust only** (inline regex): `date`, `episodes`, `release_group`,
  `title`, `part`, `website`, `episode_count`, `bonus`, `extras`,
  `media_ids`, `uuid`, `year`, `version`, `crc32`, `aspect_ratio`,
  `size`, `bit_rate` — the module's docstring says why.
- 🔀 **Hybrid** (TOML vocabulary + Rust logic): `subtitle_language`,
  `language` — simple markers in TOML, positional/algorithmic patterns
  in Rust. Module docstring names the TOML companion.

If you find yourself wanting to add `min`/`max`/`format`/`transform`
keys to a TOML schema to express logic, **stop**: that's the table
telling you the property belongs in Rust. Inventing a Rust→TOML→Rust
DSL is a category error (Zen: "Simple is better than complex").

### D3: Single self-contained binary (P3)

All TOML rules are `include_str!`-ed at compile time. No runtime
config files, no data directories. `cargo install hunch` gives you
everything.

### D4: Linear-time regex only (P3)

The `regex` crate (not `fancy_regex`) ensures linear-time matching.
The tokenizer eliminates the need for lookaround by isolating tokens
before matching. ReDoS is structurally impossible.

### D5: Zero `unsafe` (P3)

The entire codebase is safe Rust. No `unsafe`, no FFI.

### D6: Dumb engine, smart context (P1, P2)

The Rust engine is a simple pattern matcher — TOML lookups and regex,
nothing clever. When the engine can't decide (is "French" a language
or a title word?), it defers to **context**:

- **Directory structure:** `tv/`, `movie/`, `Season 1/` in the path
- **Sibling filenames:** cross-file invariance reveals titles
- **Token position:** relative to unambiguous anchors (SxxExx, 1080p)

Prefer context over heuristics. Heuristics are fragile; context is
structural. When context is also insufficient, surface the ambiguity
to the human (D7).

Current heuristic classes, roughly ordered by how strongly hunch
should rely on them:

| Heuristic class | Strength | Status |
|---|---|---|
| Structural patterns (`S01E02`, `1x03`) | Strong | Foundational — keep |
| Cross-file invariance, parent path context | Strong | Foundational — keep |
| TOML vocabulary (codecs, sources, editions) | Strong | Foundational — keep |
| Zone map (title zone vs tech zone) | Strong | Foundational — keep |
| CJK bracket positional rules | Medium | Useful but convention-dependent |
| Positional fallback ladders | Medium | Acceptable, but order-sensitive |
| Bare number as episode | Weak | Fallback only; lower confidence |
| Digit decomposition (`0106` → `S01E06`) | Weak | Transitional; prefer context |
| Ambiguous path-word inference | Weak | Fragile; context should replace |

This table is not a ban on heuristics. Filename parsing is inherently
heuristic. The purpose is to distinguish:

- heuristics that are foundational and expected to remain
- heuristics that are acceptable fallbacks but should stay bounded
- heuristics that are transitional and should yield to better context

Contributors should treat **weak** heuristics as non-authoritative by
default. If a weak heuristic fires, it should ideally either:

- be overridden by stronger structural/context signals, or
- reduce confidence and surface ambiguity rather than silently winning

### D7: Surface ambiguity to the user (P1, P2)

When multiple valid interpretations exist and neither the engine nor
available context can distinguish them, hunch is transparent about
the uncertainty rather than guessing.

Current mechanism:
- **Confidence** says how much the name gave to go by. It is at most
  Medium when a value is only a guess from a bare number, and Low
  when there is no title or nothing to anchor it.
- **Trace logging** shows which matches were dropped and why
  (enable with `RUST_LOG=hunch=trace`).
- The CLI prints a **generic hint** when confidence is Low,
  suggesting `--context` for cross-file disambiguation.

Future (not yet implemented):
- A `conflicts` field on `HunchResult` carrying the losing
  alternatives and pattern-specific disambiguation hints.
- The CLI printing **actionable hints** per ambiguity pattern
  (e.g., "organize into `movie/` or `tv/`").

**Example:** `Detective.Conan.Movie.10.mkv` — "Movie" followed by
a number is genuinely ambiguous. It could be the 10th movie in a
franchise (common in CJK media where movies and TV series coexist
in the same directory) or episode 10 of something with "Movie" in
the title. Adding a "if preceded by Movie, treat as Film" rule
just replaces one wrong guess with a different wrong guess. The
correct response: lower confidence, surface the conflict, let the
user organize files into `movie/` or `tv/` for unambiguous
classification.

Known ambiguity patterns:

| Pattern | Interpretations | User resolution |
|---|---|---|
| `Movie N` | Film #N vs. episode N | Organize into `movie/` or `tv/` |
| `YYYY` in title position | Year vs. title word | Cross-file context |
| Bare number after title | Episode vs. version vs. part | Use structural markers |
| CJK mixed collections | Movies + TV in same dir | Directory structure |

The escalation chain (D6 → D7):
```
Unambiguous pattern (S01E02)  →  engine decides
Context resolves it (tv/ dir) →  context decides
Heuristic guess (bare number) →  engine guesses, confidence at most Medium
Genuine ambiguity (Movie 10)  →  Low confidence, human decides
```

### D8: 5 features, not 15 (P1)

guessit uses `rebulk`, a pattern engine with chains, rules, tags,
formatters, handlers, and validators (~15 features). Hunch's TOML
engine has 5 features and expresses ~90% of rebulk's patterns:

| Feature | Rebulk | Hunch |
|---|---|---|
| Exact lookup | `string_match()` | `[exact]`, `[exact_sensitive]` |
| Regex | `regex_match()` | `[[patterns]]` |
| Side effects | Callbacks + chains | `side_effects = [...]` |
| Neighbor checks | `previous`/`next` callbacks | `not_before`/`not_after`, `requires_*` |
| Zone scoping | Rule tags + validators | `zone_scope` field |

The remaining 10% (multi-span patterns with arbitrary gaps) are edge
cases where cross-file context is the principled solution, not more
clever Rust code. We'd rather cover 90% simply than 100% opaquely.

### D9: Self-contained property matchers (P1)

Property matchers come in two classes:

**Vocabulary matchers** are fully self-contained: one file, one
signature (`fn find_matches(input: &str) -> Vec<MatchSpan>`),
testable in isolation. You don't need to understand the pipeline
to understand how `video_codec` or `year` matching works. Adding
a new vocabulary property means adding a TOML file and registering
it — not understanding a dependency graph.

Examples: video_codec (TOML), audio_codec (TOML), year, crc32,
uuid, date, language, bit_rate.

**Positional matchers** inherently depend on resolved match
positions from Pass 1. Title extraction *must* see what other
properties have been claimed; release_group *must* know which
spans are already taken. Their self-containment is at the module
level (one directory, own tests), not the function level.

Examples: title, release_group, episode_title, alternative_title.

**Derived properties** are a small special case: not matched from the
input at all, but computed at result-build time from another property's
value. Currently the only one is `Property::Mimetype`, derived from
`Container` (e.g., `mkv` → `video/x-matroska`). Derived properties never
appear in `MatchSpan` output — they're populated as the final step in
`HunchResult` construction. Add new derived properties with care: the
invariant is "if the source property is `None`, the derived property is
`None`" (no fabrication).

### D10: Refactor before accreting (P1)

The pattern that turned guessit hard to reason about was not any single
bad decision — it was accretion. One callback, one validator, one tag,
and suddenly the engine has fifteen features and three ways to do
everything.

Hunch resists this by treating certain shapes as **tripwires**: when
they appear, refactor *before* adding the next instance. The cost of
refactoring at three is low; the cost at ten is high.

**Tripwires:**

- **A new fallback for title extraction.** The fallbacks already share an
  interface (`TitleStrategy`, in `src/properties/title/strategies/`). Add a
  strategy there, never another branch in `extract_title`.
- **3rd cleaning mode for any property.** If `clean_X` and
  `clean_X_preserve_Y` exist and you need a third variant, decompose
  `clean_X` into composable transforms instead.
- **3rd post-hoc `absorb_*` corrector.** Post-hoc absorption is a
  symptom that the matcher produced a match it shouldn't have. Prefer
  marking the underlying match `reclaimable` (which is the principled
  mechanism `MatchSpan` already supports) so the existing
  `absorb_reclaimable` step handles it generically.
- **2nd boolean flag on a function.** If a function gains a second
  `bool` parameter to switch behavior, it's two functions wearing one
  hat. Split it.
- **2nd context-dependent semantic for a shared helper.** If a helper
  like `find_title_boundary` is correct for some callers and wrong for
  others, either parameterize the semantic explicitly or inline the logic
  at each call site.

The rule is not "never add another one" — sometimes there really are
six distinct cases. The rule is: at the moment you would add
the Nth, stop and ask whether the existing N-1 should share more
structure first. If they should, refactor; *then* add the Nth on the
new foundation.

This principle is enforced in code review, not by tooling. Reviewers
flagging tripwire violations is the load-bearing mechanism.

### D11: Title precedence — self-description beats context beats residue (P1, P2)

D6 says to prefer context over heuristics. D11 settles what happens
when a file's own title extraction and a cross-file signal disagree.
`pick_final_title` (`src/pipeline/mod.rs`) decides, in this order:

1. **Strong extraction.** The filename described its own title with an
   explicit structural marker (bracket group, year/episode anchor,
   structural separator). The author is self-describing; hunch does not
   second-guess them, and any hint is discarded.
2. **Hint.** No strong self-description. The cross-file signal wins:
   sibling invariance first, then ancestor-directory fallback (the
   caller has already ranked these).
3. **Weak extraction.** No hint either. Use the residual text left in
   the title zone.
4. **Nothing.** No title is emitted rather than inventing one.

Each extractor tags its result `Strong` or `Weak` (`TitleConfidence`).
A new title strategy must pick a tier honestly: `Strong` only if a
syntactic marker bounds the title, not merely because it is the
leftover text. Weak signals losing to context is the point of D6, so
do not promote a residual strategy to `Strong` to win an argument with
a hint; fix the context instead.

The protocol deliberately ranks a file's explicit self-description
above context, even though D6's table rates context as Strong too. The
two are not in conflict: invariance and path context settle files that
*don't* say what their title is.

---

## Architecture Overview

The problem decomposes into three sub-problems:

| Sub-problem | Approach | Example |
|---|---|---|
| **Recognition** — is `x264` a codec? | TOML lookup tables + regex | `x264 → H.264` |
| **Disambiguation** — is `French` a language or title? | Zone inference | Position relative to tech anchors |
| **Extraction** — where does the title end? | Context-driven (gaps + siblings) | Unclaimed text between matches |

### Pipeline

```
Input: "The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv"
  │
  ├─ 1. Tokenize     → ["The", "Walking", "Dead", "S05E03", "720p", ...]
  ├─ 2. Zone map     → title_zone: [0..3], tech_zone: [3..end]
  │
  ══ PASS 1: Match & Resolve ══════════════════════════════════
  ├─ 3. TOML rules   → match tokens against the files in src/rules/
  ├─ 4. Algorithmic  → episodes, dates, years (Rust code)
  ├─ 5. Conflicts    → priority + length tiebreaking
  ├─ 6. Zone filter  → suppress ambiguous matches in title zone
  │
  ══ PASS 2: Positional Extraction ════════════════════════════
  ├─ 7. Release group → "-DEMAND" (uses resolved match positions)
  ├─ 8. Title        → "The Walking Dead" (unclaimed title zone)
  ├─ 9. Episode title, media type, confidence
  │
  └─ 10. HunchResult → JSON
```

**Why two passes?** Release group and title extraction need to know
what's already been claimed by tech properties. Pass 1 resolves all
tech matches; Pass 2 uses those positions for structural extraction.

---

## Implementation Details

### Zone map — anchors first, matching second

The v0.1 pipeline matched everything, then pruned mistakes. This lost
information (a pruned match can't be restored as title content).

The zone map inverts the flow:
1. Find unambiguous **anchors** (SxxExx, 1080p, x264, BluRay)
2. Derive **zones** (title zone = before first anchor, tech zone = after)
3. Match with **zone awareness** (ambiguous tokens suppressed in title zone)

**Anchor confidence tiers:**

| Tier | Examples | Confidence |
|---|---|---|
| 1: Structural | `S01E02`, `1080p`, `.mkv` | Always unambiguous |
| 2: Tech vocab | `x264`, `BluRay`, `DTS` | Almost always unambiguous |
| 3: Positional | Year-like numbers (1920–2029) | Ambiguous — use context |

Tier 1 and 2 anchors are unambiguous (D6). Tier 3 tokens like
year-like numbers are genuinely ambiguous — "2001" in
"2001.A.Space.Odyssey.1968" is title, not year. The engine uses basic
positional heuristics as a fallback, but the principled solution is
**cross-file context**: if "2001" opens the name and all siblings share
it, it's title. Anywhere else, as in `Show (2008) - S01E01`, a shared
year stays the year. Confidence scoring signals when context would help.

### Cross-file context

The title is the **invariant text** across sibling files:

```
(BD)十二国記 第01話「月の影 影の海　一章」(1440x1080 x264-10bpp flac).mkv
(BD)十二国記 第02話「月の影 影の海　二章」(1440x1080 x264-10bpp flac).mkv
     ^^^^^^^^ invariant = title
              ^^^^  variant = episode number
                    ^^^^^^^^^^^^^^^^ variant = episode title
```

**Algorithm:**
1. Run Pass 1 on target + each sibling
2. Find unclaimed text gaps (regions between resolved matches)
3. Compute common prefix of corresponding gaps → title
4. Run Pass 2 with resolved title

**Hard boundary:** The library takes sibling filenames as `&[&str]` —
caller-provided data, not filesystem access. The CLI reads directories
via `--context` and `--batch`.

### Confidence scoring

`HunchResult::confidence()` returns `High | Medium | Low`:

| Signal | Confidence |
|---|---|
| Sibling files agree on the title (a title inherited from a parent folder does not count) | High |
| ≥3 tech anchors + title ≥2 chars | High |
| Database id (`{imdb-…}`, `{tmdb-…}`, `{tvdb-…}`) + title ≥2 chars | High |
| ≥3 tech anchors, but a season or episode is only a guess from a bare number | Medium |
| 1 or 2 tech anchors + title ≥2 chars | Medium |
| No tech anchor | Low |
| No title or title ≤1 char | Low |

Tech anchors are the video codec, audio codec, screen size, source, season
and episode.

Confidence is honest about uncertainty (P2). When the engine can't
decide, it says so — and the CLI suggests using `--context` to
provide structural context instead of guessing harder.

hunch always gives a result, because a best-effort answer is better than
none. It doesn't report the interpretations it dropped (see D7, "Future").

---

## TOML Rule Format

```toml
property = "video_codec"
zone_scope = "unrestricted"   # "unrestricted" | "tech_only" | "after_anchor"

[exact]                       # Case-insensitive exact token lookups
x264 = "H.264"
hevc = "H.265"

[exact_sensitive]              # Case-sensitive (ambiguous short tokens)
NZ = "NZ"

[[patterns]]                   # Regex patterns
match = '(?i)^[xh][-.]?265$'
value = "H.265"

[[patterns]]                   # Capture templates
match = '(?i)^(\d{3,4})x(\d{3,4})$'
value = "{2}p"                # Capture group 2 → "1080p"

[[patterns]]                   # Side effects
match = '(?i)^dvd[-. ]?rip$'
value = "DVD"
side_effects = [{ property = "other", value = "Rip" }]

[[patterns]]                   # Neighbor constraints
match = '(?i)^hd$'
value = "HD"
not_before = ["tv", "dvd", "cam", "rip"]
# Also: not_after, requires_after, requires_before, requires_nearby
```

Match order: case-sensitive exact → case-insensitive exact → regex
(first match wins). One combined search per file first finds out whether
any of its regexes match, because most tokens match none.

---

## Module Map

```
src/
├── lib.rs              # Public API: hunch(), hunch_with_context()
├── main.rs             # CLI binary (behind "cli" feature)
├── hunch_result.rs     # HunchResult + Confidence + typed accessors
├── tokenizer.rs        # Input → TokenStream (separators, brackets)
├── zone_map.rs         # Anchor detection + zone boundaries
├── pipeline/
│   ├── mod.rs            # Two-pass orchestration
│   ├── matching.rs       # Token-level TOML rule matching
│   ├── context.rs        # Cross-file invariance detection
│   ├── token_context.rs  # Structure-aware disambiguation
│   ├── zone_rules.rs     # Post-match zone filtering
│   ├── invariance.rs     # Sibling-set title invariance algorithm
│   ├── pass2_helpers.rs  # Shared helpers for Pass-2 extractors, confidence
│   ├── title_words.rs    # Title words that are also tags (The Menu)
│   ├── folder_years.rs   # Which folder's year is the film's or show's
│   ├── proper_count.rs   # PROPER/REPACK release-version derivation
│   └── rule_registry.rs  # Compile-time rule→matcher registry
├── matcher/
│   ├── span.rs         # MatchSpan + Property enum
│   ├── engine.rs       # Conflict resolution (priority + length)
│   ├── rule_loader.rs  # TOML → RuleSet parser
│   └── regex_utils.rs  # BoundedRegex (strips lookarounds)
├── properties/         # Property matchers
│   ├── episodes/       # S01E02, 1x03, ranges, anime (algorithmic)
│   ├── title/          # Title extraction (algorithmic)
│   ├── release_group/  # Positional heuristics (algorithmic)
│   └── ...             # year, date, language, extras, etc.
└── rules/              # TOML data files (compile-time embedded
                        # via include_str! by pipeline/rule_registry.rs)

tests/                  # Integration + regression + constraint tests
```

---

## Adding a New Property

1. Create `src/rules/<name>.toml` with `property`, `[exact]`, `[[patterns]]`.
2. Add a `LazyLock<RuleSet>` static in `pipeline/rule_registry.rs`.
3. Register it in `build_toml_rules` there, with property + priority +
   segment scope.
4. Add a `YourProp` variant with its name to the list in `matcher/span.rs`,
   and an example to the user manual.
5. Add integration tests.
6. Only create `properties/<name>.rs` if the property needs algorithmic
   logic that tokens can't express.

---

## Conflict Resolution

1. **Priority tiers** (`src/priority.rs`): file extension (10) > structural
   markers (5) > compound patterns (3) > keywords (2) > word lookups (1) >
   standard tokens (0) > guesses (-1) > positional fallbacks (-2). Directory
   matches get a -5 penalty.
2. **Overlap:** Higher priority wins; ties broken by longer span.
3. **Multi-value:** a property with several values, such as Episode, Language
   or Other, is serialized as a JSON array.

---

## Security Model

- TOML rules embedded at compile time — no runtime file I/O
- `regex` crate only — linear-time, ReDoS structurally impossible
- Zero `unsafe`, zero FFI, zero network
- All patterns reviewed as code changes (TOML files are versioned)
- Bracket depth guard (max 3) prevents stack overflow from malicious input
