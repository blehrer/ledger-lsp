# /// script
# requires-python = "==3.13.*"
# ///
"""The agent benchmark (spec 004, story 3): `mise run eval:agents <command>`.

README.md beside this file has the rules it follows. The same script runs in
GitHub Actions and on a personal Linux machine or Mac: the agents always run
in Linux containers, so only the processor (amd64 or arm64) picks other pins.
"""

import argparse
import csv
import hashlib
import io
import json
import os
import random
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tarfile
import tempfile
import threading
from collections import Counter
from contextlib import contextmanager
from datetime import UTC, datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TOOLS = ROOT / "target/agents-tools"
CONFIG = json.loads((HERE / "config.json").read_text())
LIMITS = CONFIG["limits"]
PINS = CONFIG["pins"]
ARMS = CONFIG["arms"]
KEYCHAIN_ITEM = "ledger-lsp-agent-benchmark"
SEARCHES = ["grep", "rg", "find", "ledger-lsp"]
# A search command where a command starts: after a line start, |, ;, &, ( or `, or xargs.
SEARCH_COMMAND = re.compile(rf"(?:^|[|;&(`\n]|\bxargs)\s*({'|'.join(SEARCHES)})(?=\s)")
GRADES = ["correct", "partial", "wrong"]
# Running out of turns or budget is a run without an answer; an API error is no run.
OUT_OF_LIMIT = ["error_max_turns", "error_max_budget_usd"]


def fail(message):
    sys.exit(f"eval:agents: {message}")


def sh(*args, **options):
    """A command's stdout; its stderr is shown unless the caller captures it."""
    return subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True, **options).stdout.strip()


def fetch(*args):
    """A command's stdout as bytes."""
    return subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout


# --- Tasks ---------------------------------------------------------------


def load_task(path):
    text = path.read_text()

    def field(name):
        return re.search(rf"^{name}: (\S+)", text, re.M)[1]

    def section(name):
        return re.search(rf"^## {name}\n(.*?)(?=^## |\Z)", text, re.M | re.S)[1].strip()

    return {
        **{name: field(name) for name in ("id", "set", "kind", "revision")},
        "prompt": section("Prompt"),
        "key": section("Answer key"),
        "grading": section("Grading"),
    }


def check_frozen(set_version):
    """Refuses a task set that differs from its freeze tag (README, Rules)."""
    tag = f"agent-tasks-{set_version}"
    if not sh("git", "tag", "--list", tag):
        fail(f"no tag {tag} here; run git fetch --tags")
    tasks = "bench/agents/tasks"
    changed = sh("git", "status", "--porcelain", "--", tasks) or sh("git", "diff", "--name-only", tag, "HEAD", "--", tasks)
    if changed:
        fail(f"the tasks differ from {tag}; a change makes a new version of the set:\n{changed}")


# --- Tools ---------------------------------------------------------------


def arch():
    """The processor of the machine Docker runs containers on."""
    return sh("docker", "version", "--format", "{{.Server.Arch}}")


def image(name):
    """The pinned image; AGENTS_REGISTRY names a Docker Hub mirror to pull it from."""
    return CONFIG["images"][name].replace("docker.io", os.environ.get("AGENTS_REGISTRY") or "docker.io", 1)


def setup(_args):
    shutil.rmtree(TOOLS, ignore_errors=True)
    cpu = arch()
    for tool, pin in PINS.items():
        if cpu not in pin:
            fail(f"config.json pins no {tool} for linux/{cpu}")
        url, sha256 = pin[cpu]["url"], pin[cpu]["sha256"]
        archive = fetch("curl", "--fail", "--silent", "--show-error", "--location", url)
        actual = hashlib.sha256(archive).hexdigest()
        if actual != sha256:
            fail(f"{url} has sha256 {actual}, config.json pins {sha256}")
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            # Every archive holds the binary one directory down.
            member = next(m for m in tar if m.isfile() and Path(m.name).parts[1:] == (tool,))
            binary = TOOLS / tool / tool
            binary.parent.mkdir(parents=True)
            binary.write_bytes(tar.extractfile(member).read())
            binary.chmod(0o755)
    for name in CONFIG["images"]:
        sh("docker", "pull", "--quiet", image(name))
    print(f"tools for linux/{cpu} ready in {TOOLS.relative_to(ROOT)}")


def api_key():
    """The key from the environment (CI's secret), or on a Mac from the login keychain."""
    if key := os.environ.get("ANTHROPIC_API_KEY"):
        return key
    if sys.platform != "darwin":
        fail("ANTHROPIC_API_KEY is not set")
    try:
        return sh("security", "find-generic-password", "-s", KEYCHAIN_ITEM, "-w", stderr=subprocess.DEVNULL)
    except subprocess.CalledProcessError:
        fail(f'set ANTHROPIC_API_KEY, or store it once: security add-generic-password -s {KEYCHAIN_ITEM} -a "$USER" -w')


# --- One run: a task under an arm, in its own container --------------------


def docker_quietly(*args):
    """For cleanup, where the container or network may already be gone."""
    subprocess.run(["docker", *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


@contextmanager
def gateway(key):
    """The agents' network with the gateway on it. Yields the network's name."""
    network = f"agents-{os.getpid()}"
    name = f"{network}-gateway"
    # AGENTS_UPSTREAM is test:agents' fake API, on the host.
    upstream = os.environ.get("AGENTS_UPSTREAM")
    fake = ["-e", f"UPSTREAM={upstream}", "--add-host", "host.docker.internal:host-gateway"] if upstream else []
    try:
        # Internal and isolated: no route out, and none to the host either.
        sh("docker", "network", "create", "--internal", "-o", "com.docker.network.bridge.gateway_mode_ipv4=isolated", network)
        sh(
            "docker", "run", "-d", "--name", name,
            "-e", "ANTHROPIC_API_KEY",  # the value stays out of the command line
            *fake,
            "-v", f"{HERE / 'Caddyfile'}:/etc/caddy/Caddyfile:ro",
            image("gateway"),
            env={**os.environ, "ANTHROPIC_API_KEY": key},
        )
        sh("docker", "network", "connect", "--alias", "gateway", network, name)
        yield network
    finally:
        docker_quietly("rm", "-f", f"{network}-run", name)
        docker_quietly("network", "rm", network)


def rule_file(arm):
    """What the arm adds to the system prompt; the bare arm has no file."""
    path = HERE / "arms" / f"{arm}.md"
    return path if path.exists() else None


def agent_command(arm, model, work, network):
    tools = ARMS[arm]["tools"]
    mounts = {work: "/work"} | {TOOLS / tool: f"/opt/{tool}" for tool in ["claude", *tools]}
    on_path = tools
    added = []
    if path := rule_file(arm):
        mounts[path] = "/opt/rule.md"
        added += ["--append-system-prompt-file", "/opt/rule.md"]
    if plugin := ARMS[arm].get("plugin"):
        mounts[HERE / "plugins" / plugin] = "/opt/plugin"
        added += ["--plugin-dir", "/opt/plugin"]
        on_path = []  # the plugin runs the tool, by its full path
    env = {
        "PATH": ":".join([*(f"/opt/{tool}" for tool in on_path), "/usr/local/bin", "/usr/bin", "/bin"]),
        "CLAUDE_CONFIG_DIR": "/home/node/claude-config",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        "ANTHROPIC_BASE_URL": "http://gateway:8080",
        "ANTHROPIC_API_KEY": "held-by-the-gateway",
    }
    return [
        "docker", "run", "--rm", "-i", "--init", "--name", f"{network}-run", "--network", network,
        "--user", "node", "--cap-drop", "ALL", "--security-opt", "no-new-privileges", "-w", "/work",
        *(arg for source, target in mounts.items() for arg in ("-v", f"{source}:{target}:ro")),
        *(arg for name, value in env.items() for arg in ("-e", f"{name}={value}")),
        image("agent"), "/opt/claude/claude",
        "-p", "--no-session-persistence", "--output-format", "stream-json", "--verbose",
        "--model", model,
        "--max-turns", str(LIMITS["max_turns"]), "--max-budget-usd", str(LIMITS["max_budget_usd"]),
        # Nobody is there to approve a call.
        "--allowedTools", ",".join([*CONFIG["allowed_tools"], *ARMS[arm].get("plugin_tools", [])]),
        # The model API runs web searches itself, so the network rule can't stop them.
        "--disallowedTools", ",".join(CONFIG["disallowed_tools"]),
        *added,
    ]  # fmt: skip


def run_agent(task, arm, model, network, log):
    """Runs the agent once, with every stdout line kept in `log`. Returns the events that matter."""
    seen = {"init": None, "result": None, "tool_calls": {}, "timed_out": False}

    def time_out():
        seen["timed_out"] = True
        docker_quietly("kill", f"{network}-run")

    with tempfile.TemporaryDirectory(prefix="agents-") as temp, log.open("w") as out:
        work = Path(temp, "work")
        work.mkdir()
        with tarfile.open(fileobj=io.BytesIO(fetch("git", "archive", task["revision"]))) as tar:
            tar.extractall(work, filter="data")
        work.chmod(0o755)  # readable by the container's user
        agent = subprocess.Popen(
            agent_command(arm, model, work, network), stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8"
        )
        timer = threading.Timer(LIMITS["timeout_minutes"] * 60, time_out)
        timer.start()
        try:
            try:
                agent.stdin.write(task["prompt"])
                agent.stdin.close()
            except BrokenPipeError:
                pass  # the container died early; its missing result says so
            for line in agent.stdout:
                out.write(line)
                try:
                    event = json.loads(line)
                except json.JSONDecodeError:
                    continue  # kept in the log
                match event:
                    case {"type": "system", "subtype": "init"}:
                        seen["init"] = event
                        if why_bad_session(event, arm, model):
                            docker_quietly("kill", f"{network}-run")  # it would only cost money
                    case {"type": "result"}:
                        seen["result"] = event
                    case {"type": "assistant"}:
                        for block in event["message"]["content"]:
                            if block["type"] == "tool_use":
                                seen["tool_calls"][block["id"]] = block
            agent.wait()
        finally:
            timer.cancel()
    return seen


def why_bad_session(init, arm, model):
    """Why a session didn't start as the arm says, or None. On a slow start,
    Claude Code can open it before the plugin's server is up, without the LSP tool."""
    if sorted(init["tools"]) != sorted([*CONFIG["harness_tools"], *ARMS[arm].get("plugin_tools", [])]):
        return f"tools were {init['tools']}"
    if init["mcp_servers"]:
        return "an MCP server was loaded"
    # Built-in plugins ship with the pinned harness.
    plugins = [p["name"] for p in init["plugins"] if p["path"] != "builtin"]
    if plugins != [name for name in [ARMS[arm].get("plugin")] if name]:
        return f"plugins were {plugins}"
    if init["claude_code_version"] != PINS["claude"]["version"]:
        return f"Claude Code was {init['claude_code_version']}"
    if init["model"] != model:
        return f"the model was {init['model']}"
    return None


def why_invalid(seen, arm, model):
    """Why a run doesn't count (README, Fresh session per task), or None."""
    init, result = seen["init"], seen["result"]
    if seen["timed_out"]:
        return f"no answer in {LIMITS['timeout_minutes']} minutes"
    if not init:
        return "no init event"
    if reason := why_bad_session(init, arm, model):
        return reason
    if not result:
        return "no result event"
    if result["is_error"] and result["subtype"] not in OUT_OF_LIMIT:
        return f"failed: {result.get('result', result['subtype'])}"
    return None


def searches_in(call):
    match call:
        case {"name": "Bash", "input": {"command": command}}:
            return SEARCH_COMMAND.findall(command)
        case {"name": "LSP"}:
            return ["LSP"]
    return []


def measure(seen):
    result, calls = seen["result"], seen["tool_calls"].values()

    def total(field):
        return sum(usage[field] for usage in result["modelUsage"].values())

    parts = {
        "input_tokens": total("inputTokens"),
        "cache_read_tokens": total("cacheReadInputTokens"),
        "cache_creation_tokens": total("cacheCreationInputTokens"),
    }
    return {
        "outcome": result["subtype"],
        "tokens_read": sum(parts.values()),
        **parts,
        "output_tokens": total("outputTokens"),
        "tool_calls": len(calls),
        "searches": Counter(search for call in calls for search in searches_in(call)),
        "turns": result["num_turns"],
        "wall_ms": result["duration_ms"],
        "cost_usd": result["total_cost_usd"],
        "answer": result["result"] if result["subtype"] == "success" else "",
    }


# --- The benchmark ---------------------------------------------------------


def run(args):
    if not (TOOLS / "claude").exists():
        fail("run setup first")
    out = args.out
    if (out / "results").exists():
        fail(f"{out} already holds a run; pass another --out")
    every_task = [load_task(path) for path in sorted((HERE / "tasks").glob("*.md"))]
    if unknown := set(args.task or []) - {task["id"] for task in every_task}:
        fail(f"no task {', '.join(sorted(unknown))}")
    tasks = [task for task in every_task if not args.task or task["id"] in args.task]
    arms = args.arm or list(ARMS)
    set_version = every_task[0]["set"]
    check_frozen(set_version)
    key = api_key()

    where = "GitHub Actions" if os.environ.get("GITHUB_ACTIONS") else f"a personal machine ({sys.platform})"
    results = {
        "set": set_version,
        "set_size": len(every_task),
        "revision": every_task[0]["revision"],
        "runner_commit": sh("git", "rev-parse", "HEAD"),
        "started": datetime.now(UTC).isoformat(timespec="seconds"),
        "model": args.model,
        "harness": f"Claude Code {PINS['claude']['version']}",
        "platform": f"linux/{arch()} on {where}",
        "limits": LIMITS,
        "arms": {
            arm: {
                "tools": {tool: PINS[tool]["version"] for tool in ARMS[arm]["tools"]},
                "plugin": ARMS[arm].get("plugin"),
                "rule_sha256": hashlib.sha256(rule.read_bytes()).hexdigest() if (rule := rule_file(arm)) else None,
            }
            for arm in arms
        },
        "runs": [],
        "discarded": [],
    }
    transcripts = out / "results/transcripts"
    transcripts.mkdir(parents=True)

    def save():
        (out / "results/results.json").write_text(json.dumps(results, indent=2) + "\n")

    # A cancelled CI job sends SIGTERM; exit through the gateway's cleanup.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    with gateway(key) as network:
        for i, task in enumerate(tasks):
            # The arm that goes first rotates, so none always meets a warm cache or a busy hour.
            first = i % len(arms)
            for arm in arms[first:] + arms[:first]:
                for attempt in (1, 2):
                    log = transcripts / f"{task['id']}.{arm}.{attempt}.jsonl"
                    seen = run_agent(task, arm, args.model, network, log)
                    label = {"task": task["id"], "kind": task["kind"], "arm": arm, "attempt": attempt}
                    if reason := why_invalid(seen, arm, args.model):
                        results["discarded"].append({**label, "reason": reason})
                        print(f"{task['id']} {arm}: discarded, {reason}", flush=True)
                        continue
                    measures = measure(seen)
                    results["runs"].append({**label, **measures})
                    print(
                        f"{task['id']} {arm}: {measures['outcome']}, {measures['tokens_read']} tokens read, "
                        f"{measures['tool_calls']} tool calls",
                        flush=True,
                    )
                    break
                save()
    write_grading_sheet(results, tasks, out / "grading")
    save()
    if missing := len(tasks) * len(arms) - len(results["runs"]):
        fail(f"{missing} runs gave no result after 2 attempts; see discarded in results.json")


def write_grading_sheet(results, tasks, folder):
    """The sheet names no arm: letters are drawn at random per task, and only results.json maps them back."""

    def quote(text):
        return "\n".join(f"> {line}".rstrip() for line in text.split("\n"))

    sheet = [
        f"# Grading sheet, task set {results['set']}",
        "Grade each answer against its key as `correct`, `partial` or `wrong` in `grades.csv`. "
        "The letters are shuffled for every task. Don't open the results until you are done: they name the arms.",
    ]
    rows = ["answer,grade"]
    for task in tasks:
        runs = [r for r in results["runs"] if r["task"] == task["id"]]
        random.shuffle(runs)
        sheet += [f"## {task['id']}", quote(task["prompt"]), "### Key", task["key"], "### How to grade", task["grading"]]
        for letter, r in zip("ABCDEFGH", runs, strict=False):
            r["label"] = f"{task['id']}-{letter}"
            sheet += [f"### Answer {r['label']}", quote(r["answer"] or "(no answer: the run hit its limit)")]
            rows.append(f"{r['label']},")
    folder.mkdir()
    (folder / "grading.md").write_text("\n\n".join(sheet) + "\n")
    (folder / "grades.csv").write_text("\n".join(rows) + "\n")


# --- Report ----------------------------------------------------------------


def read_grades(path, runs):
    """The grades by answer label, or None while none is filled in."""
    if not path.exists():
        return None  # the run was cut short
    with path.open(newline="") as file:
        grades = {row["answer"].strip(): (row["grade"] or "").strip() for row in csv.DictReader(file)}
    if not any(grades.values()):
        return None
    for r in runs:
        if grades.get(r["label"]) not in GRADES:
            fail(f"{path}: {r['label']} needs a grade: {', '.join(GRADES)}")
    return grades


def table(header, rows):
    return "\n".join(f"| {' | '.join(map(str, row))} |" for row in [header, ["---"] * len(header), *rows])


def seconds(ms):
    return f"{ms / 1000:.1f} s"


def report(args):
    results = json.loads((args.out / "results/results.json").read_text())
    if not results["runs"]:
        fail("no run gave a result")
    grades = read_grades(args.out / "grading/grades.csv", results["runs"])

    summary = []
    for arm in results["arms"]:
        runs = [r for r in results["runs"] if r["arm"] == arm]
        done = f"{len(runs)} of {results['set_size']}"
        if not runs:
            summary.append([arm, done, *[""] * 9])
            continue

        def median(field, runs=runs):
            return statistics.median(r[field] for r in runs)

        searches = sum((Counter(r["searches"]) for r in runs), Counter())
        graded = Counter(grades[r["label"]] for r in runs) if grades else None
        summary.append([
            arm,
            done,
            f"{median('tokens_read'):,.0f}",
            f"{median('output_tokens'):,.0f}",
            f"{median('tool_calls'):g}",
            ", ".join(f"{command} {searches[command]}" for command in [*SEARCHES, "LSP"] if searches[command]),
            seconds(median("wall_ms")),
            f"${sum(r['cost_usd'] for r in runs):.2f}",
            *(f"{graded[g]} ({graded[g] / len(runs):.0%})" if graded else "not graded" for g in GRADES),
        ])

    versions = [
        f"- `{arm}`: {', '.join(' '.join(tool) for tool in v['tools'].items()) or 'Claude Code as shipped'}"
        for arm, v in results["arms"].items()
    ]
    per_task = [
        [
            r["task"], r["kind"], r["arm"], f"{r['tokens_read']:,}", r["tool_calls"], seconds(r["wall_ms"]),
            *([grades[r["label"]]] if grades else []),
        ]
        for r in results["runs"]
    ]  # fmt: skip
    text = "\n\n".join([
        f"## Agent benchmark, task set {results['set']}",
        f"{results['started'][:10]} · {results['model']} · {results['harness']} · repository revision "
        f"`{results['revision'][:7]}` · runner `{results['runner_commit'][:7]}` · {results['platform']}",
        "\n".join(versions),
        table(
            ["Arm", "Tasks", "Tokens read", "Output tokens", "Tool calls", "Searches", "Wall time", "Cost", *map(str.title, GRADES)],
            summary,
        ),
        "Tokens read, output tokens, tool calls and wall time are medians per task; cost is the arm's total. "
        "Searches counts the search commands the arm's agents ran in all. "
        "Tokens read is uncached input, cache reads and cache writes together.",
        *([f"Discarded runs: {len(results['discarded'])}; results.json says why."] if results["discarded"] else []),
        "### Per task",
        table(["Task", "Kind", "Arm", "Tokens read", "Tool calls", "Wall time", *(["Grade"] if grades else [])], per_task),
    ])
    print(text)
    if summary_file := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary_file, "a") as file:
            file.write(text + "\n")


def main():
    parser = argparse.ArgumentParser(prog="mise run eval:agents", description="The agent benchmark (bench/agents/README.md)")
    commands = parser.add_subparsers(required=True)
    out = argparse.ArgumentParser(add_help=False)
    out.add_argument("--out", type=Path, default=ROOT / "bench-results/agents", help="the run's directory")

    commands.add_parser("setup", help="fetch the pinned tools; needs no API key").set_defaults(command=setup)
    p = commands.add_parser("run", parents=[out], help="every task under every arm; bills the API key")
    p.add_argument("--model", required=True, help="a full model id, the same for every arm")
    p.add_argument("--arm", action="append", choices=ARMS, help="repeat for more; all by default")
    p.add_argument("--task", action="append", metavar="ID", help="repeat for more; all by default")
    p.set_defaults(command=run)
    p = commands.add_parser("report", parents=[out], help="per-arm summary, with grades once grades.csv is filled in")
    p.set_defaults(command=report)

    args = parser.parse_args()
    args.command(args)


if __name__ == "__main__":
    main()
