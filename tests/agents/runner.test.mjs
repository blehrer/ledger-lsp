// Drives `eval:agents` as the workflow does, with a fake model API behind
// the gateway (mise run test:agents).
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, before, test } from "node:test";
import { promisify } from "node:util";
import { fakeApi, KEY, USAGE } from "./fake-api.mjs";

const root = path.resolve(import.meta.dirname, "../..");
const out = fs.mkdtempSync(path.join(os.tmpdir(), "agents-test-"));
const MODEL = "claude-opus-5-6";
const ARMS = ["grep", "rg", "lsp-pre-003", "lsp-ast-grep"];
let api, results;

const cli = (...args) =>
  promisify(execFile)("node", ["bench/agents/run.mjs", ...args, "--out", out], {
    cwd: root,
    env: { ...process.env, GITHUB_STEP_SUMMARY: "", ANTHROPIC_API_KEY: KEY, AGENTS_UPSTREAM: `http://host.docker.internal:${api.port}` },
  });

before(async () => {
  api = await fakeApi();
  await cli("run", "--model", MODEL, "--task", "T01", "--task", "T09");
  results = JSON.parse(fs.readFileSync(path.join(out, "results/results.json"), "utf8"));
});
after(() => {
  api.server.close();
  fs.rmSync(out, { recursive: true, force: true });
});

const files = (dir) => fs.readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile())
  .map((e) => fs.readFileSync(path.join(e.parentPath, e.name), "utf8"));

test("every task runs under every arm, and records its measures", () => {
  assert.deepEqual(results.runs.map((r) => `${r.task} ${r.arm}`), [
    ...ARMS.map((arm) => `T01 ${arm}`),
    ...[...ARMS.slice(1), ARMS[0]].map((arm) => `T09 ${arm}`),
  ]);
  for (const run of results.runs) {
    // Two requests: the tool call, then the answer.
    assert.equal(run.tokens_read, 2 * (USAGE.input_tokens + USAGE.cache_read_input_tokens + USAGE.cache_creation_input_tokens));
    assert.equal(run.cache_read_tokens, 2 * USAGE.cache_read_input_tokens);
    assert.equal(run.output_tokens, 2 * USAGE.output_tokens);
    assert.equal(run.tool_calls, 1);
    assert.deepEqual(run.searches, { rg: 1, "ledger-lsp": 1, "ast-grep": 1 }); // what the probe runs
    assert.ok(run.wall_ms > 0 && run.cost_usd > 0);
  }
  assert.equal(results.model, MODEL);
  assert.deepEqual(results.arms["lsp-pre-003"].tools, { rg: "15.2.0", "ledger-lsp": "0.3.0" });
});

test("a run that the API refused is discarded and run again", () => {
  assert.equal(results.discarded.length, 1);
  assert.match(results.discarded[0].reason, /refused by the fake/);
  assert.equal(results.runs[0].attempt, 2);
});

test("each run is a fresh session, and only the arm decides its tools", () => {
  assert.equal(new Set(api.requests.map((r) => r.session)).size, results.runs.length + results.discarded.length);
  for (const { tools } of api.requests) assert.deepEqual(tools, ["Bash", "Read"]);
  for (const { arm, answer } of results.runs) {
    assert.match(answer, arm === "grep" ? /^rg: .*command not found$/m : /^rg: ripgrep 15\.2\.0/m);
    assert.match(answer, arm === "lsp-ast-grep" ? /^ast-grep: ast-grep 0\.51\.4$/m : /^ast-grep: .*command not found$/m);
    // 001:FR-009's definition and four citations, or one line of "not found".
    assert.match(answer, arm.startsWith("lsp-") ? /^ledger-lsp: 5$/m : /^ledger-lsp: 1$/m);
  }
});

test("the agent sees no answer keys, no network and no API key", () => {
  for (const { answer } of results.runs) {
    assert.match(answer, /^keys in reach: 0$/m);
    assert.match(answer, /^above: 0$/m);
    assert.match(answer, /^write: no$/m);
    assert.match(answer, /^github: no$/m);
    assert.match(answer, /^ip: no$/m);
    assert.match(answer, /^host: no$/m);
    assert.match(answer, /^gateway files: 404$/m);
  }
  for (const { key } of api.requests) assert.equal(key, KEY);
  for (const text of files(out)) assert.ok(!text.includes(KEY));
});

test("the grading sheet does not name an arm", () => {
  for (const text of files(path.join(out, "grading"))) {
    for (const arm of ["lsp-pre-003", "lsp-ast-grep"]) assert.ok(!text.includes(arm), arm);
  }
});

test("the report needs every grade, then gives each arm's share", async () => {
  assert.match((await cli("report")).stdout, /not graded/);
  const csv = path.join(out, "grading/grades.csv");
  const grade = (pick) => fs.writeFileSync(csv, `answer,grade\n${results.runs.map((r) => `${r.label},${pick(r)}`).join("\n")}\n`);

  grade((r) => (r.task === "T01" ? "correct" : ""));
  await assert.rejects(cli("report"), /T09-[A-D] needs a grade/);

  grade((r) => (r.arm === "rg" && r.task === "T09" ? "wrong" : "correct"));
  const { stdout } = await cli("report");
  assert.match(stdout, /^\| rg \| 2 of 15 \| 6,420 .* \| 1 \(50%\) \| 0 \(0%\) \| 1 \(50%\) \|$/m);
  assert.match(stdout, /^\| lsp-pre-003 \| 2 of 15 .* \| 2 \(100%\) \| 0 \(0%\) \| 0 \(0%\) \|$/m);
});
