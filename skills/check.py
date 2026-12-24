"""Check the skill library: python check.py [--allow-missing]

--allow-missing: skills listed in INDEX.md but not written yet are counted, not reported.
Exit code 0 when everything holds, 1 when there are problems.
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent
EXPECTED = 145
MAX_DESCRIPTION = 200
RESERVED = {
    "debugging", "interface-design", "graphic-design", "code-review",
    "git-and-prs", "long-tasks", "research-and-writing",
}
NAME = re.compile(r"[a-z0-9]+(-[a-z0-9]+)*")
INDEX_LINE = re.compile(r"- `([^`]+)`: (.+)")
# A mention of a bundled file, such as references/locks.md or scripts/check.ps1
BUNDLED = re.compile(r"(?<![\w./\\-])((?:references|scripts)/[\w.-]*\w)")


def read(path, problems):
    raw = path.read_bytes()
    label = path.relative_to(ROOT).as_posix()
    if raw.startswith(b"\xef\xbb\xbf"):
        problems.append(f"{label}: has a byte order mark")
    try:
        return raw.decode("utf-8").replace("\r\n", "\n")
    except UnicodeDecodeError as error:
        problems.append(f"{label}: not valid UTF-8 ({error})")
        return raw.decode("utf-8", "replace").replace("\r\n", "\n")


def read_index(problems):
    entries, category = {}, None
    for number, line in enumerate(read(ROOT / "INDEX.md", problems).split("\n"), 1):
        if line.startswith("## "):
            category = line[3:].strip()
        elif line.startswith("- "):
            match = INDEX_LINE.fullmatch(line)
            if not match or category is None:
                problems.append(f"INDEX.md:{number}: line isn't in the form - `name`: description")
            elif match[1] in entries:
                problems.append(f"INDEX.md:{number}: {match[1]} is listed twice")
            else:
                entries[match[1]] = (category, match[2])
    return entries


def split_front_matter(text, label, problems):
    match = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if not match:
        problems.append(f"{label}: no front matter")
        return {}, text
    fields = {}
    for line in match[1].split("\n"):
        key, colon, value = line.partition(": ")
        if not colon or key != key.strip():
            problems.append(f"{label}: front matter line isn't 'key: value': {line!r}")
        elif key in fields:
            problems.append(f"{label}: {key} appears twice in the front matter")
        else:
            fields[key] = value.strip()
    if list(fields) != ["name", "description"]:
        problems.append(f"{label}: front matter fields are {list(fields)}, expected name and description")
    description = fields.get("description", "")
    # A YAML reader takes an unquoted ": " or " #" as syntax, so the value would be cut or rejected.
    if ": " in description or " #" in description or description[:1] in tuple("\"'[]{}>|*&!%@`#"):
        problems.append(f"{label}: description needs rewording to be plain YAML")
    return fields, text[match.end():]


def main():
    allow_missing = "--allow-missing" in sys.argv[1:]
    problems, skills = [], {}
    paragraphs = defaultdict(set)
    index = read_index(problems)

    for folder in sorted(ROOT.glob("*/*")):
        if not folder.is_dir():
            problems.append(f"{folder.relative_to(ROOT).as_posix()}: file outside a skill folder")
            continue
        name, category = folder.name, folder.parent.name
        label = f"{category}/{name}"
        for part in (name, category):
            if not NAME.fullmatch(part):
                problems.append(f"{label}: {part!r} isn't lowercase words joined by hyphens")
        if name in RESERVED:
            problems.append(f"{label}: the name is reserved")
        if name in skills:
            problems.append(f"{label}: the name is also used in {skills[name][0]}")
        main_file = folder / "SKILL.md"
        if not main_file.is_file():
            problems.append(f"{label}: no SKILL.md")
            continue

        fields, body = split_front_matter(read(main_file, problems), label, problems)
        description = fields.get("description", "")
        skills[name] = (category, description, len(body.split()))
        if fields.get("name") != name:
            problems.append(f"{label}: front matter name is {fields.get('name')!r}")
        if not description:
            problems.append(f"{label}: no description")
        if len(description) > MAX_DESCRIPTION:
            problems.append(f"{label}: description has {len(description)} characters")

        texts = [body]
        for extra in sorted(folder.rglob("*")):
            relative = extra.relative_to(folder).as_posix()
            if extra.is_dir() or relative == "SKILL.md":
                continue
            if relative.split("/")[0] not in ("references", "scripts"):
                problems.append(f"{label}: unexpected file {relative}")
            if relative not in body:
                problems.append(f"{label}: SKILL.md never mentions {relative}")
            if extra.suffix == ".md":
                texts.append(read(extra, problems))
        for text in texts:
            for mention in set(BUNDLED.findall(text)):
                if not (folder / mention).is_file():
                    problems.append(f"{label}: mentions {mention}, which doesn't exist")
            if text.count("\n```") % 2:
                problems.append(f"{label}: a code block isn't closed")
            for paragraph in re.split(r"\n\s*\n", text):
                plain = " ".join(paragraph.split())
                if len(plain) >= 40:
                    paragraphs[plain].add(label)

    for name, (category, description) in index.items():
        if len(description) > MAX_DESCRIPTION:
            problems.append(f"INDEX.md: {name} description has {len(description)} characters")
        if name not in skills:
            if not allow_missing:
                problems.append(f"INDEX.md: {name} has no folder")
        elif skills[name][:2] != (category, description):
            problems.append(f"INDEX.md: {name} differs from its SKILL.md or is under another category")
    for name in skills.keys() - index.keys():
        problems.append(f"INDEX.md: {name} is missing")

    if len(skills) != EXPECTED and not allow_missing:
        problems.append(f"there are {len(skills)} skills, expected {EXPECTED}")
    if len(index) != EXPECTED:
        problems.append(f"INDEX.md lists {len(index)} skills, expected {EXPECTED}")

    repeated = {text: where for text, where in paragraphs.items() if len(where) > 1}
    counts = defaultdict(int)
    for category, _, _ in skills.values():
        counts[category] += 1
    for category in dict.fromkeys(category for category, _ in index.values()):
        planned = sum(1 for other, _ in index.values() if other == category)
        print(f"{category:26} {counts[category]:3} of {planned}")
    lengths = sorted(words for _, _, words in skills.values())
    if lengths:
        print(f"{'total':26} {len(skills):3}   words per body: {lengths[0]} to {lengths[-1]}, "
              f"median {lengths[len(lengths) // 2]}")
    print(f"\nparagraphs in more than one skill: {len(repeated)}")
    for text, where in repeated.items():
        print(f"  {', '.join(sorted(where))}: {text[:100]}")
    print(f"problems: {len(problems)}")
    for problem in problems:
        print(f"  {problem}")
    return 1 if problems or repeated else 0


if __name__ == "__main__":
    sys.exit(main())
