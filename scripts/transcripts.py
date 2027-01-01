"""What the transcript scripts share: which Claude Code sessions to read, their
events, and the command line. Read-only."""
import glob
import json
import os
import sys
import time
from datetime import datetime, timezone

ROOT = os.path.expanduser("~/.claude/projects")


def text_of(content):
    if isinstance(content, str):
        return content
    return "".join(p.get("text", "") for p in content or [] if isinstance(p, dict))


def read_events(path, marks):
    """The events of one transcript whose line holds one of `marks`."""
    with open(path, errors="ignore") as lines:
        for line in lines:
            if not any(m in line for m in marks):
                continue
            try:
                yield json.loads(line)
            except ValueError:
                continue


def recent(days):
    """Transcripts written in the last `days`, largest first, and that date."""
    cut = time.time() - days * 86400
    paths = glob.glob(f"{ROOT}/*/*.jsonl") + glob.glob(f"{ROOT}/*/*/subagents/**/*.jsonl", recursive=True)
    paths = sorted((p for p in paths if os.path.getmtime(p) >= cut), key=os.path.getsize, reverse=True)
    return paths, datetime.fromtimestamp(cut, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")


def command_line(doc, main, self_test):
    """[days] | --self-test | --help"""
    arg = sys.argv[1] if len(sys.argv) > 1 else "30"
    if arg == "--self-test":
        self_test()
        print("ok")
    elif arg.isdigit():
        main(int(arg))
    elif arg in ("-h", "--help"):
        print(doc.strip())
    else:
        sys.exit(doc.strip())
