#!/usr/bin/env python3
"""Creates the issues from docs/GOOD_FIRST_ISSUES.md on GitHub. Add --dry-run to only list them."""
import pathlib, re, subprocess, sys

text = (pathlib.Path(__file__).parent.parent / "docs/GOOD_FIRST_ISSUES.md").read_text()
issues = [(m[1], m[2].split(", "), m[3].strip()) for m in re.finditer(r"^## ([^\n]+)\n\nLabels: ([^\n]+)\n\n(.+?)(?=^## |\Z)", text, re.M | re.S)]
gh = (lambda *args: print("gh", *args[:3], "...")) if "--dry-run" in sys.argv else (lambda *args: subprocess.run(["gh", *args], check=True))
colors = {"good first issue": "7057ff", "rules": "FF8B3D", "fixes": "6FE0B2", "watch": "FFC24B", "cli": "8CA5A3", "linux": "8CA5A3", "platforms": "8CA5A3", "documentation": "0075ca"}
for label in sorted({label for _, labels, _ in issues for label in labels}):
    gh("label", "create", label, "--color", colors[label], "--force")
for title, labels, body in issues:
    gh("issue", "create", "--title", title, "--body", body, *(arg for label in labels for arg in ("--label", label)))
print(f"{len(issues)} issues")
