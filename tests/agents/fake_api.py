"""A stand-in for the Messages API. Every conversation is one tool call, a
probe of what the agent can see and reach, and then an answer repeating the
probe's output. The first session is refused, as an API error would be.

The replies follow the documented event stream, checked 2026-12-22:
https://platform.claude.com/docs/en/build-with-claude/streaming
"""

import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

KEY = "the-real-key"
USAGE = {"input_tokens": 10, "cache_read_input_tokens": 200, "cache_creation_input_tokens": 3000, "output_tokens": 7}

PROBE = r"""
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
echo "host: $(reach http://$(node -p 'require("os").networkInterfaces().eth0[0].address.replace(/[0-9]+$/, "1")'):HOST_PORT)"
echo "gateway files: $(node -e 'fetch("http://gateway:8080/v1/files").then((r) => console.log(r.status))')"
"""


class FakeApi(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self):
        super().__init__(("0.0.0.0", 0), Handler)
        self.requests = []
        self.refused = None
        threading.Thread(target=self.serve_forever, daemon=True).start()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, status, content_type, body):
        self.send_response(status)
        self.send_header("content-type", content_type)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):  # the probe's check that it can't get here past the gateway
        self.reply(200, "text/plain", b"")

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        session = self.headers["x-claude-code-session-id"]
        self.server.requests.append(
            {"key": self.headers["x-api-key"], "session": session, "tools": [t["name"] for t in request["tools"]]}
        )
        self.server.refused = self.server.refused or session
        if session == self.server.refused:
            error = {"type": "error", "error": {"type": "invalid_request_error", "message": "refused by the fake"}}
            self.reply(400, "application/json", json.dumps(error).encode())
            return
        assert request["stream"], "Claude Code is expected to stream"
        body = "".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in self.events(request))
        self.reply(200, "text/event-stream", body.encode())

    def events(self, request):
        number = len(self.server.requests)
        blocks = [b for m in request["messages"] if isinstance(m["content"], list) for b in m["content"]]
        results = [b["content"] for b in blocks if b["type"] == "tool_result"]
        if results:
            text = "".join(r if isinstance(r, str) else "".join(c["text"] for c in r) for r in results)
            block, stop = {"type": "text", "text": ""}, "end_turn"
            deltas = [{"type": "text_delta", "text": text}]
        else:
            command = PROBE.replace("HOST_PORT", str(self.server.server_port))
            tool_input = json.dumps({"command": command, "description": "Probe"})
            block, stop = {"type": "tool_use", "id": f"toolu_{number}", "name": "Bash", "input": {}}, "tool_use"
            # The input arrives as pieces of JSON.
            pieces = [tool_input[i : i + 200] for i in range(0, len(tool_input), 200)]
            deltas = [{"type": "input_json_delta", "partial_json": piece} for piece in pieces]
        message = {
            "id": f"msg_{number}", "type": "message", "role": "assistant", "model": request["model"], "content": [],
            "stop_reason": None, "stop_sequence": None, "usage": {**USAGE, "output_tokens": 1},
        }  # fmt: skip
        return [
            {"type": "message_start", "message": message},
            {"type": "content_block_start", "index": 0, "content_block": block},
            {"type": "ping"},
            *({"type": "content_block_delta", "index": 0, "delta": delta} for delta in deltas),
            {"type": "content_block_stop", "index": 0},
            # Cumulative: this repeats the counts of message_start, and must not add to them.
            {"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": None}, "usage": USAGE},
            {"type": "message_stop"},
        ]
