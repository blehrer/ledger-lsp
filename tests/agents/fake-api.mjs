// A stand-in for the Messages API. Every conversation is one tool call, a
// probe of what the agent can see and reach, and then an answer repeating
// the probe's output. The first session is refused, as an API error would be.
import http from "node:http";

export const KEY = "the-real-key";
export const USAGE = { input_tokens: 10, cache_read_input_tokens: 200, cache_creation_input_tokens: 3000, output_tokens: 7 };

const PROBE = `
echo "rg: $(rg --version 2>&1 | head -1)"
echo "ast-grep: $(ast-grep --version 2>&1 | head -1)"
echo "ledger-lsp: $(ledger-lsp refs 001:FR-009 2>&1 | wc -l)"
echo "key: $ANTHROPIC_API_KEY"
echo "keys in reach: $(ls -d /work/bench /work/.git 2>/dev/null | wc -l)"
echo "above: $(ls /CLAUDE.md /AGENTS.md 2>/dev/null | wc -l)"
echo "write: $(touch /work/new 2>/dev/null && echo yes || echo no)"
reach() { node -e 'fetch(process.argv[1], { signal: AbortSignal.timeout(5000) }).then(() => console.log("yes"), () => console.log("no"))' "$1"; }
echo "github: $(reach https://github.com)"
echo "ip: $(reach http://1.1.1.1)"
echo "host: $(reach http://$(node -p 'require("os").networkInterfaces().eth0[0].address.replace(/[0-9]+$/, "1")'):$HOST_PORT)"
echo "gateway files: $(node -e 'fetch("http://gateway:8080/v1/files").then((r) => console.log(r.status))')"
`;

export function fakeApi() {
  const requests = [];
  let refused;
  const server = http.createServer(async (req, res) => {
    if (req.method === "GET") {
      res.end(); // the probe's check that it can't get here past the gateway
      return;
    }
    let body = "";
    for await (const chunk of req) body += chunk;
    const { messages, tools, stream, model } = JSON.parse(body);
    const session = req.headers["x-claude-code-session-id"];
    requests.push({ key: req.headers["x-api-key"], session, tools: tools?.map((t) => t.name) });
    refused ??= session;
    if (session === refused) {
      res.writeHead(400, { "content-type": "application/json" });
      res.end(JSON.stringify({ type: "error", error: { type: "invalid_request_error", message: "refused by the fake" } }));
      return;
    }
    if (!stream) throw new Error("Claude Code is expected to stream");
    const results = messages.flatMap((m) => (Array.isArray(m.content) ? m.content : [])).filter((b) => b.type === "tool_result");
    const text = results.flatMap((r) => r.content).map((c) => c.text ?? c).join("");
    const command = PROBE.replace("$HOST_PORT", server.address().port);
    const [block, delta, stop] = results.length
      ? [{ type: "text", text: "" }, { type: "text_delta", text }, "end_turn"]
      : [
          { type: "tool_use", id: `toolu_${requests.length}`, name: "Bash", input: {} },
          { type: "input_json_delta", partial_json: JSON.stringify({ command, description: "Probe" }) },
          "tool_use",
        ];
    res.writeHead(200, { "content-type": "text/event-stream" });
    const send = (type, data) => res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
    const { output_tokens, ...input } = USAGE;
    send("message_start", {
      message: {
        id: `msg_${requests.length}`, type: "message", role: "assistant", model, content: [],
        stop_reason: null, stop_sequence: null, usage: { ...input, output_tokens: 0 },
      },
    });
    send("content_block_start", { index: 0, content_block: block });
    send("content_block_delta", { index: 0, delta });
    send("content_block_stop", { index: 0 });
    send("message_delta", { delta: { stop_reason: stop, stop_sequence: null }, usage: { output_tokens } });
    send("message_stop", {});
    res.end();
  });
  return new Promise((resolve) => server.listen(0, "0.0.0.0", () => resolve({ server, requests, port: server.address().port })));
}
