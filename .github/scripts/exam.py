#!/usr/bin/env python3
"""Score hunch on the names in Sonarr's and Radarr's own parser tests.

Usage: exam.py <hunch binary> [<older hunch binary> ...] [--practice]

People who never saw hunch wrote these names and their answers, so the score
shows whether hunch gets better at names it wasn't tuned on. To keep it that
way, the names are split in two by a hash:

- The practice half is for finding patterns to fix. `--practice` prints the
  names hunch gets wrong.
- The exam half is only ever counted. Don't print or read its names.

The names are under GPL-3.0. This script downloads them each time; don't copy
them into this repository. Write names of your own for the same pattern in
tests/fixtures/hunch.yml.
"""

import collections
import concurrent.futures
import hashlib
import json
import re
import subprocess
import sys
import unicodedata
import urllib.request

PARSER_TESTS = "src/NzbDrone.Core.Test/ParserTests"
SOURCES = {
    f"https://raw.githubusercontent.com/Sonarr/Sonarr/f8e9c8e6c363f4d8a225332f772afcff858f1109/{PARSER_TESTS}": [
        "SingleEpisodeParserFixture.cs",
        "MultiEpisodeParserFixture.cs",
        "AbsoluteEpisodeNumberParserFixture.cs",
        "DailyEpisodeParserFixture.cs",
    ],
    f"https://raw.githubusercontent.com/Radarr/Radarr/6aaf5d3880c5a8bf090c00e437ac3b313c8f2425/{PARSER_TESTS}": [
        "ParserFixture.cs",
    ],
}

# Names seen before the split was made (2026-12-22), as hashes. They count as
# practice whatever half they would be in.
SEEN = set(
    """
    85c4a7a1 24cf9e31 5669e494 4feadf77 47067d75 b352f227 31ef9b91 1f3cb611 b4156d16 d14b22d9
    c2f9a184 3ad6ca02 a9c48568 1eb0c7a6 a5c7e7d7 a880bc1b 037848db 331cfe72 3abb195f ad678d9d
    5e92995c ad2fc050 27f4441c 32669b65 ba06246a 02942e17 093217d9 f9f86f2f c65712b2 60835167
    7e3aa43e 750f9eba 3c55ec35 3811afe6 b941b881 a6d7d9e9 88158d43 7742349c d2374ad5 49e6e2b8
    37685253
    """.split()
)


def digest(name):
    return hashlib.sha256(name.encode()).hexdigest()


def is_practice(name):
    return digest(name)[:8] in SEEN or int(digest(name), 16) % 2 == 0


def arguments(text):
    """The C# literals in the arguments of a [TestCase]."""
    literal = r'@?"(?:[^"\\]|\\.)*"|new\s*(?:int)?\[\]\s*\{[^}]*\}|null|true|false|-?\d+(?:\.\d+)?'
    for token in re.findall(literal, text):
        if token[0] in '@"':
            yield re.sub(r"\\(.)", r"\1", token.lstrip("@")[1:-1])
        elif token.startswith("new"):
            yield [int(n) for n in re.findall(r"\d+", token[token.index("{") :])]
        else:
            yield {"null": None, "true": True, "false": False}.get(token, token)


def test_cases(source):
    """(test name, {parameter: value}) for every [TestCase] in a C# file."""
    pending = []
    for line in source.splitlines():
        if case := re.match(r"\s*\[TestCase\((.*)\)\]", line):
            pending.append(list(arguments(case[1])))
        elif method := re.search(r"public void (\w+)\((.*)\)", line):
            names = [p.split()[-1] for p in method[2].split(",") if p.strip()]
            for values in pending:
                yield method[1], dict(zip(names, values))
            pending = []


def expected(test, case):
    """(group, answer) for the tests that state one, else None."""
    number = lambda key: int(float(case[key]))
    if test == "should_parse_single_episode":
        return "one episode", {"season": {number("seasonNumber")}, "episode": [{number("episodeNumber")}]}
    if test == "should_parse_multiple_episodes":
        return "several episodes", {"season": {number("season")}, "episode": [set(case["episodes"])]}
    if test == "should_parse_absolute_numbers":
        absolute = {number("absoluteEpisodeNumber")}
        if number("episodeNumber"):
            return "anime, one episode", {
                "season": {number("seasonNumber")},
                "episode": [{number("episodeNumber")}, absolute],
            }
        return "anime, one episode", {"episode": [absolute]}
    if test == "should_parse_multi_episode_absolute_numbers":
        run = range(number("firstAbsoluteEpisodeNumber"), number("lastAbsoluteEpisodeNumber") + 1)
        return "anime, several episodes", {"episode": [set(run)]}
    if test in ("should_parse_daily_episode", "should_parse_daily_episode_with_multiple_parts"):
        date = f"{number('year'):04}-{number('month'):02}-{number('day'):02}"
        return "daily shows", {"date": date, "season": set(), "episode": [set()]}
    if test in ("should_parse_movie_title", "should_parse_german_movie", "should_parse_anime_movie_title"):
        answer = {"season": set(), "episode": [set()]}
        if "year" in case:  # 0 means no year
            answer["year"] = {number("year")} - {0}
        return "films", answer
    return None


def plain(text):
    text = unicodedata.normalize("NFKC", str(text)).casefold()
    return re.sub(r"[\W_]+", " ", text).strip()


def values(result, key):
    value = result.get(key)
    return [] if value is None else value if isinstance(value, list) else [value]


def wrong_fields(name, title, answer, result):
    numbers = lambda key: {int(v) for v in values(result, key)}
    got = plain((values(result, "title") or [""])[0])
    # Sonarr keeps a year, a country or `S2` in the title. hunch reports them
    # on their own.
    extras = [str(y) for y in numbers("year")] + [plain(c) for c in values(result, "country")]
    extras += [f"s{n:0{width}}" for n in numbers("season") for width in (1, 2)]
    wrong = [] if plain(title) in {got} | {f"{got} {extra}" for extra in extras} else ["title"]
    # Sonarr takes season 1 when the name has none. hunch reports no season.
    if "season" in answer and numbers("season") not in (answer["season"], answer["season"] - {1}):
        wrong.append("season")
    # A daily show may also number its episodes: `20201013 Ep7432`.
    numbered = {int(n) for n in re.findall(r"(?i)\bEp?(\d+)", name)}
    if "date" in answer and numbers("episode") and numbers("episode") <= numbered:
        pass
    elif numbers("episode") not in answer["episode"] and (
        not numbers("absolute_episode") or numbers("absolute_episode") not in answer["episode"]
    ):
        wrong.append("episode")
    if "date" in answer and result.get("date") != answer["date"]:
        wrong.append("date")
    if "year" in answer and numbers("year") != answer["year"]:
        wrong.append("year")
    return wrong


def parse(binary, name):
    run = subprocess.run([binary, "-j", "--", name], capture_output=True, timeout=30)
    return json.loads(run.stdout) if run.stdout else {}


def main():
    binaries = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not binaries:
        sys.exit(__doc__)

    cases = {}
    for base, files in SOURCES.items():
        for file in files:
            with urllib.request.urlopen(f"{base}/{file}", timeout=30) as response:
                source = response.read().decode("utf-8-sig")
            for test, case in test_cases(source):
                if case.get("postTitle") and (found := expected(test, case)):
                    cases[case["postTitle"]] = (*found, case["title"])

    right = collections.Counter()
    total = collections.Counter()
    failures = []
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for binary in binaries:
            results = pool.map(lambda name: parse(binary, name), cases)
            for (name, (group, answer, title)), result in zip(cases.items(), results):
                half = "practice" if is_practice(name) else "exam"
                wrong = wrong_fields(name, title, answer, result)
                for key in (group, "all"):
                    total[half, key] += binary == binaries[0]
                    right[binary, half, key] += not wrong
                if wrong and half == "practice" and binary == binaries[0]:
                    failures.append((group, name, title, wrong, result))

    groups = list(dict.fromkeys(group for group, *_ in cases.values())) + ["all"]
    for half in ("practice", "exam"):
        print(f"\n{half:26}names" + "".join(f"{b.split('/')[-1][-14:]:>16}" for b in binaries))
        for group in groups:
            n = total[half, group]
            rates = "".join(f"{100 * right[b, half, group] / max(n, 1):15.1f}%" for b in binaries)
            print(f"  {group:24}{n:5}{rates}")

    if "--practice" in sys.argv:
        shown = ("title", "season", "episode", "absolute_episode", "date", "year", "episode_title")
        for group, name, title, wrong, result in sorted(failures, key=lambda f: f[0]):
            got = {k: result[k] for k in shown if k in result}
            print(f"\n[{group}] {name}\n    wrong: {', '.join(wrong)}; title should be {title!r}\n    got: {got}")


if __name__ == "__main__":
    main()
