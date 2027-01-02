"""Reading the workflow files as text, for the guards on them."""

import itertools
import re
from collections import namedtuple
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"
Step = namedtuple("Step", "name condition script text")


def code(name):
    lines = (WORKFLOWS / name).read_text().splitlines()
    return "\n".join(line for line in lines if not line.lstrip().startswith("#"))


def jobs(name):
    """The text of each job of a workflow, by job id, without comment lines."""
    block = code(name).split("\njobs:\n", 1)[1]
    parts = re.split(r"^  ([\w-]+):\n", block, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def triggers(text):
    """Names of the events under the `on:` key."""
    block = re.search(r"^on:\n((?:[ ].*\n|\n)*)", text, re.M).group(1)
    return re.findall(r"^  ([a-z_]+):", block, re.M)


def trigger_block(name, trigger, key):
    """The text under `inputs:` or `secrets:` of one event, empty if the event has no such key."""
    event = re.search(rf"^  {trigger}:\n((?:    .*\n|\n)*)", code(name) + "\n", re.M).group(1)
    return _first(rf"^    {key}:\n((?:      .*\n|\n)*)", event)


def steps(job_text):
    """The steps of a job; the name, the condition and the script are empty where a step has none."""
    texts = re.split(r"^      - ", job_text.split("    steps:\n", 1)[1], flags=re.M)[1:]
    return [Step(_first(r"\Aname: (.+)", text), _first(r"^        if: (.+)", text),
                 _first(r"^        run: (.*\n?(?:          .*\n?|\n)*)", text), text) for text in texts]


def _first(pattern, text):
    found = re.search(pattern, text, re.M)
    return found.group(1) if found else ""


def step_script(name, step, job=None):
    """The shell text of the `run: |` block of the named step; with `job`, the first such step from that job on."""
    lines = (WORKFLOWS / name).read_text().splitlines()
    first = lines.index(f"  {job}:") if job else 0
    start = next(i for i in range(first, len(lines)) if lines[i].strip() == f"- name: {step}")
    run = next(i for i in range(start, len(lines)) if lines[i].strip() == "run: |")
    indent = len(lines[run]) - len(lines[run].lstrip()) + 2
    body = itertools.takewhile(lambda line: not line.strip() or line.startswith(" " * indent), lines[run + 1:])
    return "\n".join(line[indent:] for line in body) + "\n"


def local_calls():
    """(file, job id, called file, job text) for each job that calls a workflow of this repository."""
    for path in sorted(WORKFLOWS.glob("*.yml")):
        for job, text in jobs(path.name).items():
            called = re.search(r"^    uses: \./\.github/workflows/(\S+)$", text, re.M)
            if called:
                yield path.name, job, called.group(1), text


def step_env(name, step):
    """The entries of the `env:` block of the named step, values as written."""
    text = code(name).split(f"      - name: {step}\n", 1)[1].split("\n      - ", 1)[0]
    block = re.search(r"^        env:\n((?:          .*\n)*)", text, re.M).group(1)
    return dict(line.strip().split(": ", 1) for line in block.splitlines())
