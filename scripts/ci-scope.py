#!/usr/bin/env python3
"""Classifies the CI diff: docs_only=true dispenses build and tests.

Anything not proven independent of build, contracts, packaging and tests runs
the full suite. Markdown is only inert because alloy.css excludes it from the
Tailwind content scan.
"""

import os
import subprocess

# Audited one by one; a new file under docs/ is not documentation until listed.
AUDITED = {
    b".github/pull_request_template.md",
    b"docs/NOTAS-USO.md",
}


def is_documentation(path):
    return path in AUDITED or (b"/" not in path and path.endswith(b".md"))


def docs_only(event):
    # Only a pull request may take the shortcut. A documentation-only push to
    # main would report green on top of an earlier push that broke it, and a
    # release tag (also a push) is always validated in full.
    if event != "pull_request":
        return False
    result = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD", "--"],
        capture_output=True,
    )
    if result.returncode != 0 or not result.stdout:
        return False
    return all(map(is_documentation, result.stdout.rstrip(b"\0").split(b"\0")))


def main():
    value = docs_only(os.environ["GITHUB_EVENT_NAME"])
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        print(f"docs_only={str(value).lower()}", file=output)
    if value:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            print(
                "Documentation-only change. Build and project tests are not applicable.",
                file=summary,
            )


if __name__ == "__main__":
    main()
