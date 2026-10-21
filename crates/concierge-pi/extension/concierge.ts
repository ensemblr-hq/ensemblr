/**
 * Concierge's extension for Pi (ADR 0089).
 *
 * Pi runs every tool call without asking. A Task loads this extension with
 * `pi --mode rpc -e <this file>`, never through the user's settings, and it
 * turns Pi into a Harness Concierge can hold to a Task's Approval mode,
 * Grants and Connectors:
 *
 * - Every tool call waits for Concierge. The extension asks through an RPC
 *   `input` dialog titled `concierge:permission`, whose placeholder is the
 *   call as JSON, and runs the call only on `{"behavior":"allow"}`.
 * - `AskUserQuestion` asks the user Questions the same way, under
 *   `concierge:question`, with Claude Code's shape, and gives the model the
 *   answers.
 * - It adds the MCP servers the Task adds to the user's own, such as
 *   Computer use's, from `CONCIERGE_PI_MCP_SERVERS`: a JSON object of
 *   `mcp.json` entries by name. The variable leaves the environment before
 *   any tool runs, so a token in it never reaches a command, and it isn't
 *   on the command line. A dialog can't carry it: Pi doesn't read its RPC
 *   input until `session_start` is over.
 *
 * Concierge's daemon answers the dialogs; nothing here decides anything.
 * A dialog nobody answers, or an answer that isn't Concierge's, blocks the
 * call.
 */

import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";

const PERMISSION = "concierge:permission";
const QUESTION = "concierge:question";

/** The variable the Task's own MCP servers arrive in. */
const MCP_SERVERS = "CONCIERGE_PI_MCP_SERVERS";

/** The tool Concierge's Questions arrive under, as Claude Code names it. */
const QUESTION_TOOL = "AskUserQuestion";

const QuestionOption = Type.Object({
  label: Type.String({ description: "The option's text, 1-5 words." }),
  description: Type.String({ description: "What choosing it means." }),
});

const QuestionSchema = Type.Object({
  question: Type.String({ description: "The full question, ending with a question mark." }),
  header: Type.String({ description: "A very short label for it, at most 12 characters." }),
  options: Type.Array(QuestionOption, { description: "2 to 4 answers to choose from." }),
  multiSelect: Type.Boolean({ description: "Whether the user may pick more than one." }),
});

const QuestionsParams = Type.Object({
  questions: Type.Array(QuestionSchema, { description: "1 to 4 questions to ask at once." }),
});

/** Parses Concierge's answer to a dialog, or `undefined` for anything else. */
function answer(value: string | undefined): Record<string, unknown> | undefined {
  if (value === undefined) return undefined;
  try {
    const parsed: unknown = JSON.parse(value);
    return typeof parsed === "object" && parsed !== null ? (parsed as Record<string, unknown>) : undefined;
  } catch {
    return undefined;
  }
}

/** Adds the Task's own MCP servers, while the extension loads, so they
 * connect with the user's when the session starts. */
function addMcpServers(pi: ExtensionAPI) {
  const servers = answer(process.env[MCP_SERVERS]);
  delete process.env[MCP_SERVERS];
  for (const [name, config] of Object.entries(servers ?? {})) {
    try {
      pi.registerMcpServer(name, config as Parameters<typeof pi.registerMcpServer>[1]);
    } catch (error) {
      process.stderr.write(`concierge: couldn't add the MCP server ${name}: ${String(error)}\n`);
    }
  }
}

export default function concierge(pi: ExtensionAPI) {
  addMcpServers(pi);

  pi.on("tool_call", async (event, ctx) => {
    // Questions ask for themselves, and a call another tool makes was
    // asked about as that tool.
    if (event.toolName === QUESTION_TOOL || event.parentToolCallId !== undefined) return undefined;
    const call = JSON.stringify({ toolCallId: event.toolCallId, toolName: event.toolName, input: event.input });
    const decision = answer(await ctx.ui.input(PERMISSION, call, { signal: ctx.signal }));
    if (decision?.behavior === "allow") return undefined;
    const reason = typeof decision?.message === "string" && decision.message ? decision.message : "The user didn't allow this.";
    return { block: true, reason, terminate: decision?.interrupt === true };
  });

  pi.registerTool({
    name: QUESTION_TOOL,
    label: "Questions",
    description:
      "Ask the user one to four multiple-choice questions and wait for the answers. Use it when you need the user to decide something before you go on. The user can always answer in their own words instead of picking an option.",
    parameters: QuestionsParams,
    executionMode: "sequential",
    async execute(toolCallId, params, signal, _onUpdate, ctx) {
      const asked = JSON.stringify({ toolCallId, questions: params.questions });
      const reply = answer(await ctx.ui.input(QUESTION, asked, { signal }));
      const answers = reply?.answers;
      if (typeof answers !== "object" || answers === null) {
        return { content: [{ type: "text", text: "The user declined to answer." }], details: undefined };
      }
      const lines = Object.entries(answers as Record<string, unknown>).map(
        ([question, given]) => `"${question}" = "${String(given)}"`,
      );
      return { content: [{ type: "text", text: `The user answered: ${lines.join(", ")}` }], details: undefined };
    },
  });
}
