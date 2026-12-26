/**
 * Ensemblr's control extension for Pi (phase 12 §5, ADR 0111, ADR 0122).
 *
 * The daemon starts a Session's `pi` with `-e <this file>` beside its own
 * permission extension, and with three variables:
 *
 * - `ENSEMBLR_CONTROL_URL`: the daemon's loopback control server. The
 *   extension refuses to load unless its host is `127.0.0.1`.
 * - `ENSEMBLR_CONTROL_TOKEN`: this process's token. Both leave
 *   `process.env` as the extension loads, so no command Pi runs inherits
 *   them; the extension keeps them in this closure.
 * - `ENSEMBLR_CONTROL_TOOLS_FILE`: a JSON array of `{name, description,
 *   inputSchema}`, the tools the daemon lists for this Session, written
 *   0600 from the same decision as `tools/list`.
 *
 * Each tool's call goes to `POST /invoke` as `{op, args}` over `node:http`
 * with no timeout (never `fetch`, whose header timeout ends a long wait),
 * and Pi's abort signal ends the request, which withdraws what the call
 * held. The tool inventory is reported when the session starts and when
 * the list changes. Nothing here decides anything: the daemon gates every
 * call, Pi's included, through the shared permission dialog (ADR 0121).
 */

import { readFileSync } from "node:fs";
import { request } from "node:http";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";

/** The most of an answer the extension reads. */
const MAX_ANSWER = 2 * 1024 * 1024;

type Tool = { name: string; description: string; inputSchema: unknown };
type Refused = { ok: false; code: string; error: string; refusal?: unknown };
type Answer = { ok: true; result: unknown } | Refused;

/**
 * What Pi records of a refused call: the code and the reason, or the whole
 * envelope, as MCP answers it, when it carries the refusal the app's card reads.
 *
 * @param answer - The refusal, as the server sent it.
 * @returns The text of the tool's error.
 */
function refusedText(answer: Refused): string {
  return answer.refusal === undefined ? `${answer.code}: ${answer.error}` : JSON.stringify(answer);
}

/** `ensemblr_get_workspace_status` → `getWorkspaceStatus`. */
function opOf(tool: string): string {
  return tool.replace(/^ensemblr_/, "").replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());
}

/** Posts `{op, args}` to the server, holding the answer as long as it takes. */
function invoke(url: URL, token: string, op: string, args: unknown, signal?: AbortSignal): Promise<Answer> {
  const body = JSON.stringify({ op, args: args ?? {} });
  return new Promise((resolve, reject) => {
    const sent = request(
      {
        host: "127.0.0.1",
        port: url.port,
        path: "/invoke",
        method: "POST",
        agent: false,
        signal,
        headers: {
          authorization: `Bearer ${token}`,
          "content-type": "application/json",
          "content-length": Buffer.byteLength(body),
        },
      },
      (response) => {
        const chunks: Buffer[] = [];
        let size = 0;
        response.on("data", (chunk: Buffer) => {
          size += chunk.length;
          if (size > MAX_ANSWER) {
            response.destroy(new Error("Ensemblr's answer was too large."));
            return;
          }
          chunks.push(chunk);
        });
        response.on("error", reject);
        response.on("end", () => {
          try {
            resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")) as Answer);
          } catch {
            reject(new Error(`Ensemblr answered HTTP ${response.statusCode ?? "?"}.`));
          }
        });
      },
    );
    sent.on("error", reject);
    sent.end(body);
  });
}

/** The tools the daemon wrote for this Session; none when it wrote none. */
function toolsFile(path: string | undefined): Tool[] {
  if (!path) return [];
  try {
    const parsed: unknown = JSON.parse(readFileSync(path, "utf8"));
    return Array.isArray(parsed) ? (parsed as Tool[]) : [];
  } catch (error) {
    process.stderr.write(`ensemblr: couldn't read the control tools: ${String(error)}\n`);
    return [];
  }
}

/**
 * Registers the Session's Ensemblr tools with Pi and reports its tool
 * inventory. Takes the control variables out of the environment, and adds
 * nothing when they name no server on 127.0.0.1.
 *
 * @param pi - The API Pi hands the extension as it loads it.
 */
export default function ensemblrControl(pi: ExtensionAPI) {
  const address = process.env.ENSEMBLR_CONTROL_URL;
  const token = process.env.ENSEMBLR_CONTROL_TOKEN;
  const tools = toolsFile(process.env.ENSEMBLR_CONTROL_TOOLS_FILE);
  delete process.env.ENSEMBLR_CONTROL_URL;
  delete process.env.ENSEMBLR_CONTROL_TOKEN;
  delete process.env.ENSEMBLR_CONTROL_TOOLS_FILE;
  let url: URL;
  try {
    url = new URL(address ?? "");
  } catch {
    return;
  }
  if (url.protocol !== "http:" || url.hostname !== "127.0.0.1" || !token) {
    process.stderr.write("ensemblr: the control server isn't on 127.0.0.1; its tools stay off\n");
    return;
  }

  for (const tool of tools) {
    pi.registerTool({
      name: tool.name,
      label: tool.name.replace(/^ensemblr_/, "").replaceAll("_", " "),
      description: tool.description,
      parameters: Type.Unsafe(tool.inputSchema as object),
      /**
       * Runs the tool through Ensemblr's control server.
       *
       * @param _toolCallId - Pi's id of the call, which the server doesn't need.
       * @param params - The call's arguments, sent as they are.
       * @param signal - Pi's abort signal, which ends the request.
       * @returns The server's result as JSON text.
       * @throws Error when the server can't be reached or refuses the call.
       */
      async execute(_toolCallId, params, signal) {
        let answer: Answer;
        try {
          answer = await invoke(url, token, opOf(tool.name), params, signal);
        } catch (error) {
          throw new Error(`internal: Ensemblr couldn't be reached (${String(error)}).`);
        }
        if (!answer.ok) throw new Error(refusedText(answer));
        return { content: [{ type: "text", text: JSON.stringify(answer.result) }], details: undefined };
      },
    });
  }

  let reported = "";
  /** Tells Ensemblr the Session's tools, again until one report is accepted. */
  const report = async () => {
    const names = pi.getAllTools().map((known: { name: string } | string) =>
      typeof known === "string" ? known : known.name,
    );
    const key = names.join("\n");
    if (key === reported) return;
    try {
      const answer = await invoke(url, token, "reportToolInventory", { tools: names });
      if (answer.ok) reported = key;
    } catch (error) {
      process.stderr.write(`ensemblr: couldn't report the tools: ${String(error)}\n`);
    }
  };
  pi.on("session_start", report);
  pi.on("turn_start", report);
}
