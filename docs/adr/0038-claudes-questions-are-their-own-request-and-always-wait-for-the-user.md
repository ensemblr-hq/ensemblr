# Claude's Questions are their own request and always wait for the user

Claude Code asks the user clarifying questions with its `AskUserQuestion` tool: one to four Questions, each with a short header, two to four options and a flag for picking more than one. The call reaches the daemon as an ordinary `can_use_tool` permission request. The daemon filed it as an outbound action, so in Auto it allowed the call as it stood, and in Ask it showed a permission prompt whose Allow did the same. Either way Claude Code got no answers and told Claude "The user did not answer the questions." Nobody ever saw the questions.

## Decision

**A Question is its own request.** `concierge-claude` reads an `AskUserQuestion` call whose input it understands as `Event::Question`, not as a permission request. A call it can't read still reaches the user as a permission prompt, so nothing is answered blind. The protocol has `QuestionPrompt` for live state, `Update::QuestionAsked` and `Update::QuestionResolved` to push it, `Request::AnswerQuestion` to answer it and `TaskStatus::AwaitingAnswer` while it waits, next to the permission prompt's own types. Withdrawals share the permission request's id space, because Claude Code withdraws both the same way.

**Questions wait whatever the Approval mode.** The Approval mode decides whether the user approves Claude's actions. A Question is not an action, and only the user can answer it, so Auto asks too. A Run from an Automation waits like any Task. While nobody is subscribed to the Task, the daemon raises a desktop notification that says Claude has a question and quotes the first one, as it already does for a permission request.

**The daemon answers in Claude Code's format.** It allows the call with `updatedInput` set to the original input plus `answers`, an object keyed by question text, and `annotations`, keyed the same way. This is the format the TypeScript Agent SDK documents. An answer is the labels picked, then the text the user wrote under "Other", joined with ", ". An annotation carries the user's note, and the preview of the option picked when exactly one option was picked and nothing was written. Clients send `QuestionReply { picked, other, notes }` for each Question and never build that JSON. The daemon refuses a label Claude didn't offer, more than one answer to a single-choice Question and a reply count that doesn't match. A reply with nothing in it leaves its Question unanswered, which Claude Code allows.

**Declining is a refusal with a clear message.** `QuestionAnswer::Declined` denies the call without interrupting the turn. Claude reads that the user declined to answer and should carry on without the answers or ask in plain words.

**Options come with Markdown previews.** Every `claude` starts with `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT=markdown`. That variable is how the Agent SDK passes `toolConfig.askUserQuestion.previewFormat`, and with it Claude adds a `preview` to options where a mockup or snippet helps. The protocol marks the option whose label ends in "(Recommended)" and keeps the label as Claude wrote it, because the answer has to repeat it exactly.

**The Linux UI asks with one card, keyboard first.** The same card sits above the composer in the Main window and inside the Quick panel. The number keys pick an option or toggle it, the arrow keys move, Space toggles, Enter goes on to the next Question, and Esc declines. With more than one Question, the headers become tabs and a review comes before the answers are sent. "Other" is a text field after Claude's options, any answer can take a note, the recommended option carries a tag in place of its "(Recommended)" suffix, and the highlighted option's preview shows beside the list. While any Task waits for an approval or an answer, the tray icon asks for attention.

**The CLI asks in the terminal.** `concierge attach` prints each Question with numbered options and "Other", reads a number, numbers or text, offers a note and a review, and treats `decline` as declining. Without a terminal it prints the Questions and leaves them waiting, as it does with a permission prompt.

**History keeps the answers.** Once Claude has the answer, the daemon records `TaskActivity::QuestionsAnswered`: each Question's header, text, answer and note, whether the user declined, and the tool call it belongs to. Clients get it as `EntryKind::Questions`. Search indexes the questions, answers and notes. The raw `AskUserQuestion` tool call and its result stay in history as well, and a client can fold them into the Questions entry by the call id. Questions withdrawn before anyone answered leave no Questions entry.

## Considered options

- **An answer field on the permission prompt.** It would reuse the prompt's plumbing, but a Question would then follow the Approval mode and show as a tool to approve, which is the bug.
- **Clients reading the `AskUserQuestion` tool call from history.** Only `concierge-claude` parses Claude Code's formats (ADR 0001), and the UIs present what the daemon tells them (ADR 0003). The tool's result text is Claude Code's own wording and could change in any release.
- **A free-form reply in place of answers.** Claude Code supports a `response` that replaces the answers. "Other" and the per-Question note already cover what the user wants to say, and declining covers not wanting to answer.

## Consequences

- `PROTOCOL_VERSION` is 11.
- The prompt every `claude` gets (ADR 0036) no longer tells Claude to ask in plain text because Concierge doesn't show AskUserQuestion.
- `TaskStatus::is_busy` treats `AwaitingAnswer` like `Working` and `AwaitingApproval`, so a restart that waits and a Trigger that skips a busy Automation both count a Task with a waiting Question as busy. `RunState::AwaitingAnswer` reads "Awaiting answer".
- The `Notifier` trait's method is `user_needed`, and a `Notice` says whether the Task needs an approval or an answer.
- While Computer use runs for another Task, Questions can't be answered from the app, just like permission prompts (ADR 0022).
- The macOS app gets the same prompt in ConciergeKit with the macOS UI phase.

Update (ADR 0063): The macOS app gets this prompt from the same GPUI code, not from ConciergeKit.
