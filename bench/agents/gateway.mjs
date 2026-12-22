// The only host an agent container can reach. Forwards Messages API calls to
// the model API and adds the key on the way, so the agent never holds it.
import http from "node:http";
import https from "node:https";

const upstream = new URL(process.env.UPSTREAM || "https://api.anthropic.com");
const { request } = upstream.protocol === "https:" ? https : http;
const allowed = new Set(["/v1/messages", "/v1/messages/count_tokens"]);

http
  .createServer((req, res) => {
    const url = new URL(req.url, "http://gateway");
    if (req.method !== "POST" || !allowed.has(url.pathname)) {
      res.writeHead(404).end();
      return;
    }
    const headers = { ...req.headers, host: upstream.host, "x-api-key": process.env.ANTHROPIC_API_KEY };
    delete headers.authorization;
    const out = request(
      { hostname: upstream.hostname, port: upstream.port, path: url.pathname + url.search, method: "POST", headers },
      (answer) => {
        res.writeHead(answer.statusCode, answer.headers);
        answer.pipe(res);
        answer.on("error", () => res.destroy());
      },
    );
    out.on("error", (e) => {
      console.error(e.message);
      if (res.headersSent) res.destroy();
      else res.writeHead(502).end();
    });
    res.on("close", () => out.destroy());
    req.pipe(out);
  })
  .listen(8080, () => console.log("ready"));
