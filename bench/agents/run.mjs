// The agent benchmark (spec 004, story 3): `mise run eval:agents <command>`.
//
//   setup                         fetch the pinned tools; needs no API key
//   run --model M [--arm A]... [--task T]... [--out DIR]
//                                 every task under every arm; needs ANTHROPIC_API_KEY and bills it
//   report [--out DIR]            per-arm summary, with grades once grading/grades.csv is filled in
//
// README.md beside this file has the rules it follows. The same script runs in
// GitHub Actions and on a personal Linux machine or Mac: the agents always run in
// Linux containers, so only the processor (amd64 or arm64) picks other pins.
import { execFileSync, spawn } from "node:child_process";
import { createHash, randomInt } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import readline from "node:readline";
import { parseArgs } from "node:util";

const here = import.meta.dirname;
const root = path.resolve(here, "../..");
const toolsDir = path.join(root, "target/agents-tools");
const config = JSON.parse(fs.readFileSync(path.join(here, "config.json"), "utf8"));
const KEYCHAIN_ITEM = "ledger-lsp-agent-benchmark";
const SEARCHES = ["grep", "rg", "find", "ast-grep", "ledger-lsp"];
const { limits, pins } = config;
const GRADES = ["correct", "partial", "wrong"];

function fail(message) {
  console.error(`eval:agents: ${message}`);
  process.exit(1);
}
const sh = (cmd, args, opts = {}) => execFileSync(cmd, args, { cwd: root, encoding: "utf8", ...opts }).trim();

// --- Tasks -------------------------------------------------------------

function section(text, name) {
  return text.split(new RegExp(`^## ${name}$`, "m"))[1].split(/^## /m)[0].trim();
}

function loadTasks() {
  const dir = path.join(here, "tasks");
  return fs.readdirSync(dir).sort().map((file) => {
    const text = fs.readFileSync(path.join(dir, file), "utf8");
    const field = (name) => text.match(new RegExp(`^${name}: (\\S+)`, "m"))[1];
    return {
      id: field("id"),
      set: field("set"),
      kind: field("kind"),
      revision: field("revision"),
      prompt: section(text, "Prompt"),
      key: section(text, "Answer key"),
      grading: section(text, "Grading"),
    };
  });
}

/** Refuses a task set that differs from its freeze tag (README, Rules). */
function checkFrozen(set) {
  const tag = `agent-tasks-${set}`;
  try {
    sh("git", ["rev-parse", "--verify", "--quiet", `${tag}^{commit}`]);
  } catch {
    fail(`no tag ${tag} here; run git fetch --tags`);
  }
  const changed = sh("git", ["status", "--porcelain", "--", "bench/agents/tasks"]) ||
    sh("git", ["diff", "--name-only", tag, "HEAD", "--", "bench/agents/tasks"]);
  if (changed) fail(`the tasks differ from ${tag}; a change makes a new version of the set:\n${changed}`);
}

// --- Tools -------------------------------------------------------------

/** The processor of the machine Docker runs containers on. */
const arch = () => sh("docker", ["version", "--format", "{{.Server.Arch}}"]);
const toolDir = (tool) => path.join(toolsDir, tool);

async function setup() {
  fs.rmSync(toolsDir, { recursive: true, force: true });
  const cpu = arch();
  for (const [tool, pin] of Object.entries(config.pins)) {
    if (!pin[cpu]) fail(`config.json pins no ${tool} for linux/${cpu}`);
    const { url, sha256 } = pin[cpu];
    // This repository is private, so its release assets come through gh's sign-in.
    const archive = url.startsWith("https://api.github.com/")
      ? execFileSync("gh", ["api", "-H", "Accept: application/octet-stream", url], { maxBuffer: 1 << 28 })
      : await download(url);
    const actual = createHash("sha256").update(archive).digest("hex");
    if (actual !== sha256) fail(`${url} has sha256 ${actual}, config.json pins ${sha256}`);
    const unpacked = fs.mkdtempSync(path.join(os.tmpdir(), "agents-tool-"));
    execFileSync("tar", ["xz", "-C", unpacked, "--strip-components=1"], { input: archive });
    fs.mkdirSync(toolDir(tool), { recursive: true });
    fs.copyFileSync(path.join(unpacked, tool), path.join(toolDir(tool), tool));
    fs.rmSync(unpacked, { recursive: true });
  }
  for (const name of Object.keys(config.images)) sh("docker", ["pull", "--quiet", image(name)]);
  console.log(`tools for linux/${cpu} ready in ${path.relative(root, toolsDir)}`);
}

async function download(url) {
  const res = await fetch(url);
  if (!res.ok) fail(`${url}: HTTP ${res.status}`);
  return Buffer.from(await res.arrayBuffer());
}

/** The pinned image; AGENTS_REGISTRY names a Docker Hub mirror to pull it from. */
const image = (name) => config.images[name].replace(/^docker\.io/, process.env.AGENTS_REGISTRY || "docker.io");

/** The key from the environment (CI's secret), or on a Mac from the login keychain. */
function apiKey() {
  if (process.env.ANTHROPIC_API_KEY) return process.env.ANTHROPIC_API_KEY;
  if (process.platform !== "darwin") fail("ANTHROPIC_API_KEY is not set");
  try {
    return sh("security", ["find-generic-password", "-s", KEYCHAIN_ITEM, "-w"], { stdio: "pipe" });
  } catch {
    fail(`set ANTHROPIC_API_KEY, or store it once: security add-generic-password -s ${KEYCHAIN_ITEM} -a "$USER" -w`);
  }
}

// --- One run: a task under an arm, in its own container ------------------

/** Starts the network and gateway; returns what a run needs and a cleanup. */
function startGateway(key) {
  const name = `agents-${process.pid}`;
  // Internal and isolated: no route out, and none to the host either.
  sh("docker", ["network", "create", "--internal", "-o", "com.docker.network.bridge.gateway_mode_ipv4=isolated", name]);
  const stop = () => {
    for (const args of [["rm", "-f", `${name}-gateway`], ["network", "rm", name]]) {
      try {
        sh("docker", args, { stdio: "pipe" });
      } catch {
        // already gone
      }
    }
  };
  try {
    // AGENTS_UPSTREAM is test:agents' fake API, on the host.
    const upstream = process.env.AGENTS_UPSTREAM;
    sh("docker", [
      "run", "-d", "--name", `${name}-gateway`,
      "-e", "ANTHROPIC_API_KEY", // the value stays out of the command line
      ...(upstream ? ["-e", `UPSTREAM=${upstream}`, "--add-host", "host.docker.internal:host-gateway"] : []),
      "-v", `${path.join(here, "Caddyfile")}:/etc/caddy/Caddyfile:ro`,
      image("gateway"),
    ], { env: { ...process.env, ANTHROPIC_API_KEY: key } });
    sh("docker", ["network", "connect", "--alias", "gateway", name, `${name}-gateway`]);
  } catch (e) {
    stop();
    throw e;
  }
  return { network: name, stop };
}

/** Exports `revision` into a new directory readable by the container's user. */
function checkout(revision) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "agents-"));
  const work = path.join(dir, "work");
  fs.mkdirSync(work, { mode: 0o755 });
  const archive = execFileSync("git", ["archive", revision], { cwd: root, maxBuffer: 1 << 30 });
  execFileSync("tar", ["x", "-C", work], { input: archive });
  return { work, remove: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

/** Runs the agent once; every stdout line goes to `log`. Returns the events that matter. */
async function runAgent({ task, arm, model, network, log }) {
  const { work, remove } = checkout(task.revision);
  const tools = config.arms[arm];
  const name = `${network}-run`;
  const hideRg = !tools.includes("rg"); // Claude Code would supply its own
  const bin = [...(hideRg ? ["/opt/no-rg"] : []), ...tools.map((tool) => `/opt/${tool}`), "/usr/local/bin", "/usr/bin", "/bin"];
  const mount = (from, to) => ["-v", `${from}:${to}:ro`];
  const args = [
    "run", "--rm", "-i", "--init", "--name", name, "--network", network,
    "--user", "node", "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
    ...mount(work, "/work"), "-w", "/work",
    ...(hideRg ? mount(path.join(here, "no-rg"), "/opt/no-rg") : []),
    ...["claude", ...tools].flatMap((tool) => mount(toolDir(tool), `/opt/${tool}`)),
    ...mount(path.join(here, "arms", `${arm}.md`), "/opt/tools.md"),
    "-e", `PATH=${bin.join(":")}`,
    "-e", "CLAUDE_CONFIG_DIR=/home/node/claude-config",
    "-e", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1",
    "-e", "ANTHROPIC_BASE_URL=http://gateway:8080",
    "-e", "ANTHROPIC_API_KEY=held-by-the-gateway",
    image("agent"), "/opt/claude/claude",
    "--bare", "-p", "--no-session-persistence", "--output-format", "stream-json", "--verbose",
    "--model", model, "--max-turns", String(limits.max_turns), "--max-budget-usd", String(limits.max_budget_usd),
    "--tools", config.harness_tools.join(","), "--allowedTools", config.harness_tools.join(","),
    "--append-system-prompt-file", "/opt/tools.md",
  ];
  const child = spawn("docker", args, { stdio: ["pipe", "pipe", "inherit"] });
  const closed = new Promise((resolve, reject) => child.on("close", resolve).on("error", reject));
  child.stdin.on("error", () => {}); // the container died early; its missing result says so
  child.stdin.end(task.prompt);
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    spawn("docker", ["kill", name], { stdio: "ignore" });
  }, limits.timeout_minutes * 60_000);

  const out = fs.createWriteStream(log);
  const seen = { init: null, result: null, toolCalls: new Map() };
  try {
    for await (const line of readline.createInterface({ input: child.stdout })) {
      out.write(`${line}\n`);
      let event;
      try {
        event = JSON.parse(line);
      } catch {
        continue; // kept in the log
      }
      if (event.type === "system" && event.subtype === "init") seen.init = event;
      if (event.type === "result") seen.result = event;
      if (event.type === "assistant") {
        for (const block of event.message.content) if (block.type === "tool_use") seen.toolCalls.set(block.id, block);
      }
    }
    await closed;
  } finally {
    clearTimeout(timer);
    out.end();
    remove();
  }
  return { ...seen, timedOut };
}

/** Why a run doesn't count (README, Fresh session per task), or null. */
function invalid({ init, result, timedOut }, model) {
  if (timedOut) return `no answer in ${limits.timeout_minutes} minutes`;
  if (!init) return "no init event";
  const tools = [...init.tools].sort().join();
  if (tools !== [...config.harness_tools].sort().join()) return `tools were ${tools}`;
  if (init.mcp_servers.length) return "an MCP server was loaded";
  const plugin = init.plugins.find((p) => p.path !== "builtin"); // built-ins ship with the pinned harness
  if (plugin) return `plugin ${plugin.name} was loaded`;
  if (init.claude_code_version !== pins.claude.version) return `Claude Code was ${init.claude_code_version}`;
  if (init.model !== model) return `the model was ${init.model}`;
  if (!result) return "no result event";
  // Running out of turns or budget is a run without an answer; an API error is no run.
  if (result.is_error && !["error_max_turns", "error_max_budget_usd"].includes(result.subtype)) {
    return `failed: ${result.result ?? result.subtype}`;
  }
  return null;
}

/** How often each search command starts a command in the agent's shell calls. */
function searches(toolCalls) {
  const counts = {};
  for (const { name, input } of toolCalls.values()) {
    if (name !== "Bash") continue;
    const pattern = new RegExp(`(?:^|[|;&(\`\\n]|\\bxargs)\\s*(${SEARCHES.join("|")})(?=\\s)`, "g");
    for (const [, command] of input.command.matchAll(pattern)) counts[command] = (counts[command] ?? 0) + 1;
  }
  return counts;
}

function measure({ result, toolCalls }) {
  const sum = (field) => Object.values(result.modelUsage).reduce((n, usage) => n + usage[field], 0);
  const input = sum("inputTokens");
  const cacheRead = sum("cacheReadInputTokens");
  const cacheCreation = sum("cacheCreationInputTokens");
  return {
    outcome: result.subtype,
    tokens_read: input + cacheRead + cacheCreation,
    input_tokens: input,
    cache_read_tokens: cacheRead,
    cache_creation_tokens: cacheCreation,
    output_tokens: sum("outputTokens"),
    tool_calls: toolCalls.size,
    searches: searches(toolCalls),
    turns: result.num_turns,
    wall_ms: result.duration_ms,
    cost_usd: result.total_cost_usd,
    answer: result.subtype === "success" ? result.result : "",
  };
}

// --- The benchmark -------------------------------------------------------

async function run({ model, arm: arms = Object.keys(config.arms), task: ids, out }) {
  if (!model) fail("--model is required: a full model id, the same for every arm");
  if (!fs.existsSync(toolDir("claude"))) fail("run setup first");
  if (fs.existsSync(path.join(out, "results"))) fail(`${out} already holds a run; pass another --out`);
  for (const arm of arms) if (!config.arms[arm]) fail(`no arm ${arm}; config.json has ${Object.keys(config.arms).join(", ")}`);
  const all = loadTasks();
  for (const id of ids ?? []) if (!all.some((t) => t.id === id)) fail(`no task ${id}`);
  const tasks = ids ? all.filter((t) => ids.includes(t.id)) : all;
  checkFrozen(all[0].set);
  const key = apiKey();

  const transcripts = path.join(out, "results/transcripts");
  fs.mkdirSync(transcripts, { recursive: true });
  const promptHash = (arm) => createHash("sha256").update(fs.readFileSync(path.join(here, "arms", `${arm}.md`))).digest("hex");
  const results = {
    set: all[0].set,
    set_size: all.length,
    revision: all[0].revision,
    runner_commit: sh("git", ["rev-parse", "HEAD"]),
    started: new Date().toISOString(),
    model,
    harness: `Claude Code ${pins.claude.version}`,
    platform: `linux/${arch()} on ${process.env.GITHUB_ACTIONS ? "GitHub Actions" : `a personal machine (${process.platform})`}`,
    limits,
    arms: Object.fromEntries(arms.map((arm) => [arm, {
      tools: Object.fromEntries(config.arms[arm].map((tool) => [tool, pins[tool].version])),
      prompt_sha256: promptHash(arm),
    }])),
    runs: [],
    discarded: [],
  };
  const save = () => fs.writeFileSync(path.join(out, "results/results.json"), `${JSON.stringify(results, null, 2)}\n`);

  const gateway = startGateway(key);
  const interrupted = () => {
    try {
      sh("docker", ["rm", "-f", `${gateway.network}-run`], { stdio: "pipe" });
    } catch {
      // no run in progress
    }
    gateway.stop();
    process.exit(130);
  };
  process.on("SIGINT", interrupted).on("SIGTERM", interrupted);
  try {
    for (const [i, task] of tasks.entries()) {
      // The arm that goes first rotates, so none always meets a warm cache or a busy hour.
      const order = arms.map((_, j) => arms[(i + j) % arms.length]);
      for (const arm of order) {
        for (let attempt = 1; attempt <= 2; attempt++) {
          const log = path.join(transcripts, `${task.id}.${arm}.${attempt}.jsonl`);
          const events = await runAgent({ task, arm, model, network: gateway.network, log });
          const reason = invalid(events, model);
          if (!reason) {
            const measures = measure(events);
            results.runs.push({ task: task.id, kind: task.kind, arm, attempt, ...measures });
            console.log(`${task.id} ${arm}: ${measures.outcome}, ${measures.tokens_read} tokens read, ${measures.tool_calls} tool calls`);
            break;
          }
          results.discarded.push({ task: task.id, arm, attempt, reason });
          console.log(`${task.id} ${arm}: discarded, ${reason}`);
        }
        save();
      }
    }
  } finally {
    gateway.stop();
  }
  writeGradingSheet(results, tasks, out);
  save();
  const missing = tasks.length * arms.length - results.runs.length;
  if (missing) fail(`${missing} runs gave no result after 2 attempts; see discarded in results.json`);
}

/** grading/ names no arm: letters are drawn at random per task, and only results.json maps them back. */
function writeGradingSheet(results, tasks, out) {
  const dir = path.join(out, "grading");
  fs.mkdirSync(dir, { recursive: true });
  const quote = (text) => text.split("\n").map((l) => `> ${l}`.trimEnd()).join("\n");
  const sheet = [
    `# Grading sheet, task set ${results.set}`,
    "Grade each answer against its key as `correct`, `partial` or `wrong` in `grades.csv`. " +
      "The letters are shuffled for every task. Don't open the results until you are done: they name the arms.",
  ];
  const rows = ["answer,grade"];
  for (const task of tasks) {
    const runs = results.runs.filter((r) => r.task === task.id);
    for (let i = runs.length - 1; i > 0; i--) {
      const j = randomInt(i + 1);
      [runs[i], runs[j]] = [runs[j], runs[i]];
    }
    sheet.push(`## ${task.id}`, quote(task.prompt), "### Key", task.key, "### How to grade", task.grading);
    runs.forEach((r, i) => {
      r.label = `${task.id}-${String.fromCharCode(65 + i)}`;
      sheet.push(`### Answer ${r.label}`, quote(r.answer || "(no answer: the run hit its limit)"));
      rows.push(`${r.label},`);
    });
  }
  fs.writeFileSync(path.join(dir, "grading.md"), `${sheet.join("\n\n")}\n`);
  fs.writeFileSync(path.join(dir, "grades.csv"), `${rows.join("\n")}\n`);
}

// --- Report --------------------------------------------------------------

/** The grades by answer label, or null while none is filled in. */
function readGrades(file, runs) {
  if (!fs.existsSync(file)) return null; // the run was cut short
  const rows = fs.readFileSync(file, "utf8").trim().split(/\r?\n/).slice(1).map((l) => l.split(",").map((c) => c.trim()));
  if (rows.every(([, grade]) => !grade)) return null;
  const grades = new Map(rows);
  for (const { label } of runs) {
    if (!GRADES.includes(grades.get(label))) fail(`${file}: ${label} needs a grade: ${GRADES.join(", ")}`);
  }
  return grades;
}

function median(values) {
  const v = [...values].sort((a, b) => a - b);
  const mid = v.length >> 1;
  return v.length % 2 ? v[mid] : (v[mid - 1] + v[mid]) / 2;
}

function report({ out }) {
  const results = JSON.parse(fs.readFileSync(path.join(out, "results/results.json"), "utf8"));
  if (!results.runs.length) fail("no run gave a result");
  const grades = readGrades(path.join(out, "grading/grades.csv"), results.runs);
  const num = (n) => Math.round(n).toLocaleString("en-US");
  const table = (rows) => rows.map((r, i) => `| ${r.join(" | ")} |${i ? "" : `\n|${" --- |".repeat(r.length)}`}`).join("\n");

  const summary = [["Arm", "Tasks", "Tokens read", "Output tokens", "Tool calls", "Searches", "Wall time", "Cost", "Correct", "Partial", "Wrong"]];
  for (const arm of Object.keys(results.arms)) {
    const runs = results.runs.filter((r) => r.arm === arm);
    if (!runs.length) {
      summary.push([arm, `0 of ${results.set_size}`, ...Array(9).fill("")]);
      continue;
    }
    const mid = (field) => median(runs.map((r) => r[field]));
    const share = (grade) => {
      if (!grades) return "not graded";
      const n = runs.filter((r) => grades.get(r.label) === grade).length;
      return `${n} (${Math.round((100 * n) / runs.length)}%)`;
    };
    const searched = SEARCHES.map((c) => [c, runs.reduce((n, r) => n + (r.searches[c] ?? 0), 0)])
      .filter(([, n]) => n).map(([c, n]) => `${c} ${n}`).join(", ");
    summary.push([
      arm, `${runs.length} of ${results.set_size}`, num(mid("tokens_read")), num(mid("output_tokens")), mid("tool_calls"), searched,
      `${(mid("wall_ms") / 1000).toFixed(1)} s`, `$${runs.reduce((n, r) => n + r.cost_usd, 0).toFixed(2)}`, ...GRADES.map(share),
    ]);
  }
  const arms = Object.entries(results.arms).map(
    ([arm, v]) => `- \`${arm}\`: ${Object.entries(v.tools).map((t) => t.join(" ")).join(", ") || "Claude Code's own grep"}`,
  );
  const text = [
    `## Agent benchmark, task set ${results.set}`,
    `${results.started.slice(0, 10)} · ${results.model} · ${results.harness} · repository revision \`${results.revision.slice(0, 7)}\` · runner \`${results.runner_commit.slice(0, 7)}\` · ${results.platform}`,
    arms.join("\n"),
    table(summary),
    "Tokens read, output tokens, tool calls and wall time are medians per task; cost is the arm's total. " +
      "Searches counts the search commands the arm's agents ran in all. " +
      "Tokens read is uncached input, cache reads and cache writes together.",
    ...(results.discarded.length ? [`${results.discarded.length} runs were discarded; results.json says why.`] : []),
    "### Per task",
    table([
      ["Task", "Kind", "Arm", "Tokens read", "Tool calls", "Wall time", ...(grades ? ["Grade"] : [])],
      ...results.runs.map((r) => [
        r.task, r.kind, r.arm, num(r.tokens_read), r.tool_calls, `${(r.wall_ms / 1000).toFixed(1)} s`,
        ...(grades ? [grades.get(r.label)] : []),
      ]),
    ]),
  ].join("\n\n");
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n`);
}

const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: {
    model: { type: "string" },
    arm: { type: "string", multiple: true },
    task: { type: "string", multiple: true },
    out: { type: "string", default: "bench-results/agents" },
  },
});
const command = { setup, run, report }[positionals[0]];
if (!command || positionals.length > 1) fail("usage: setup | run --model M [--arm A]... [--task T]... [--out DIR] | report [--out DIR]");
values.out = path.resolve(root, values.out);
await command(values);
