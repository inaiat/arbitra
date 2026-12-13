#!/usr/bin/env python3
"""Evaluate paired edits from approved PRs. Labels are inferred, never sent to the model."""
import argparse
import ast
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.request import urlopen

# Repository, PR, approval, merge commit, SHA-256 of the diff, rule, sample size.
SOURCES = [
    ("pytest-dev/pytest", 7852, 501617769, "f81c6c00a9279ab17b29fe87d6215ace11cd7f43",
     "07997d25bf8c749b6f0ca2d3c2ccaa24cdb2a850726e163e7e41464f5da9ae36", "interpolation", 42),
    ("matplotlib/matplotlib", 24837, 1232365635, "bcfd5e60ee2b010ccfb334c19510a5ba553fbad9",
     "9180369922cc10f03bcc25e85d6428d18cb8a5eb4d701c3d3a6c181a438196f4", "interpolation", 18),
    ("pandas-dev/pandas", 23592, 173677128, "383d0525831d7301ae4ab26bb8c2d475ee4ab72a",
     "9d77d8c8e18f8f9869dde0722d0dd20f54b4c7c2f92f9d21c7ab384c760a23bf", "exceptions", 40),
]

RULES = {
    "interpolation": "Use f-strings for interpolation. Calling .format on a string literal violates this rule.",
    "exceptions": "Use pytest.raises with match for exception message checks. Avoid tm.assert_raises_regex.",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pairs(diff, rule):
    path = None
    previous = None
    rows = diff.decode().splitlines()
    for i, row in enumerate(rows):
        if row.startswith("diff --git"):
            path = None
        elif row.startswith("+++ b/"):
            path = row[6:]
        elif row.startswith("@@ "):
            hunk = re.match(r"@@ -(\d+)(?:,\d+)? \+(\d+)", row)
            old, new = map(int, hunk.groups())
            previous = None
        elif path and path.endswith(".py"):
            if row.startswith("-"):
                previous = row[1:].strip()
                old += 1
            elif row.startswith("+"):
                current = row[1:].strip()
                if (previous and not rows[i - 2].startswith('-') and
                        (i + 1 == len(rows) or not rows[i + 1].startswith('+')) and
                        matches(rule, previous, current)):
                    yield path, old - 1, new, previous, current
                new += 1
                previous = None
            elif row.startswith(" "):
                new += 1
                old += 1
                previous = None


def matches(rule, before, after):
    if rule == "exceptions":
        return (before.startswith("with tm.assert_raises_regex(") and before.endswith("):")
                and after.startswith("with pytest.raises(") and "match=" in after and after.endswith("):"))
    try:
        old = ast.parse(before)
        new = ast.parse(after)
    except SyntaxError:
        return False
    return (any(isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute)
                and n.func.attr == "format" and isinstance(n.func.value, ast.Constant)
                and isinstance(n.func.value.value, str) for n in ast.walk(old))
            and any(isinstance(n, ast.JoinedStr) for n in ast.walk(new)) and ".format(" not in after)


def corpus(diff_dir):
    seen = set()
    for repo, pr, approval, commit, checksum, rule, count in SOURCES:
        origin = f"https://github.com/{repo}"
        if diff_dir:
            data = (diff_dir / f"{pr}.diff").read_bytes()
        else:
            with urlopen(f"{origin}/commit/{commit}.diff", timeout=45) as response:
                data = response.read()
        if digest(data) != checksum:
            raise ValueError(f"Unexpected diff for {repo}#{pr}")
        candidates = sorted(pairs(data, rule), key=lambda p: digest(p[3].encode()))
        for path, old, new, before, after in candidates:
            if before in seen or after in seen or (pr == 7852 and not path.startswith("src/")):
                continue
            seen.update([before, after])
            yield dict(project=repo, commit=commit, path=path, rule=rule,
                       approval=f"{origin}/pull/{pr}#pullrequestreview-{approval}",
                       oldLine=old, newLine=new), before, after
            count -= 1
            if count == 0:
                break
        if count:
            raise ValueError(f"Missing {count} pairs from {repo}#{pr}")


def prepare(root, samples, size):
    catalog = root / ".agents/traits"
    catalog.mkdir(parents=True)
    cases = {}
    for rule, requirement in RULES.items():
        (root / rule).mkdir()
        for i in range(size):
            name = f"{rule}-{i}"
            (catalog / f"{name}.md").write_text(
                f"---\nname: {name}\nsubject: Only the Python statement immediately after '# sample {i}'.\n"
                f"requirement: {json.dumps(requirement)}\npurpose: Consistent Python usage.\n"
                f'paths: ["{rule}/*.py"]\n---\n', encoding="utf-8")
        # Separate both sides of every pair. Shuffle using only the source digest.
        for side in [0, 1]:
            rows = []
            for pair, before, after in samples:
                if pair["rule"] != rule:
                    continue
                index = (int(digest(before.encode()), 16) + side) % 2
                code = [before, after][index]
                rows.append((digest(code.encode()), code, pair, index))
            rows.sort()
            if len(rows) % size:
                raise ValueError("Batch size must divide both sample counts")
            for offset in range(0, len(rows), size):
                file = rows[offset][0][:16] + ".py"
                lines = []
                for i, (sha, code, pair, index) in enumerate(rows[offset:offset + size]):
                    lines.extend([f"# sample {i}", code])
                    cases[file, f"{rule}-{i}"] = dict(**pair, sha256=sha, targetLine=len(lines),
                                                       expected=["violation", "compliant"][index])
                    if rule == "exceptions":
                        lines.append("    pass")
                (root / rule / file).write_text("\n".join(lines) + "\n", encoding="utf-8")
    if len(cases) != 200:
        raise ValueError("Expected exactly 200 unique inputs")
    return cases


def metrics(cases):
    return {
        "pairs": len(cases) // 2,
        "falsePositives": sum(c["expected"] == "compliant" and c["outcome"] == "violation" for c in cases),
        "misses": sum(c["expected"] == "violation" and c["outcome"] in ("compliant", "not-applicable")
                      for c in cases),
        "inconclusive": sum(c["outcome"] == "inconclusive" for c in cases),
        "notApplicable": sum(c["outcome"] == "not-applicable" for c in cases),
        "exactViolations": sum(c["expected"] == c["outcome"] == "violation" and c.get("exactLine", False)
                               for c in cases),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--diff-dir", type=Path, help="Use pre-downloaded <PR>.diff files")
    parser.add_argument("--model", help="Run Arbitra through Codex. Omit to only verify and list the corpus.")
    parser.add_argument("--batch-size", type=int, choices=[1, 5, 10], default=10)
    parser.add_argument("--arbitra", default="arbitra")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        cases = prepare(root, list(corpus(args.diff_dir)), args.batch_size)
        output = dict(model=args.model, batchSize=args.batch_size, labels="inferred from approved PRs")
        if args.model:
            binary = Path(shutil.which(args.arbitra) or args.arbitra).resolve()
            (root / "arbitra.toml").write_text(
                f'[decision_model]\nprovider="codex"\nmodel={json.dumps(args.model)}\n'
                'effort="low"\ntimeout_secs=180\n[language_model]\nprovider="codex"\n', encoding="utf-8")
            result = subprocess.check_output([binary, "check", "*/*.py", "--fail-on", "never",
                                              "--format", "json"], cwd=root)
            report = json.loads(result)
            if report["summary"]["assessments"] != len(cases):
                raise ValueError("Incomplete assessment coverage")
            run, = json.loads(subprocess.check_output([binary, "history", "--limit", "1", "--json"], cwd=root))
            for file in run["files"]:
                for decision in file["decisions"]:
                    case = cases[Path(file["path"]).name, decision["traitName"]]
                    case["outcome"] = decision["classification"]
            for file in report["files"]:
                for chunk in file["chunks"]:
                    for finding in chunk["findings"]:
                        case = cases[Path(file["path"]).name, finding["traitName"]]
                        assessment = finding["assessment"]
                        if case["outcome"] != assessment["classification"]:
                            raise ValueError("History disagrees with the finding")
                        evidence = assessment["evidence"]
                        case["exactLine"] = (evidence.get("startLine") == case["targetLine"]
                                              == evidence.get("endLine"))
            output["summary"] = report["summary"]
            output["overall"] = metrics(cases.values())
            for key in ("project", "rule"):
                output[key] = {value: metrics([c for c in cases.values() if c[key] == value])
                               for value in sorted({c[key] for c in cases.values()})}
        output["cases"] = list(cases.values())
        print(json.dumps(output, indent=2))


if __name__ == "__main__":
    main()
