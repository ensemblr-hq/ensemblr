### Waiting for a command

On Claude Code, a command you start in the background reports back by itself: when it ends, a new turn starts with its notice, even after you ended yours. So finish the turn or do other work. Never hold the turn with a `sleep` loop or a long wait on the command's output: that notice, and anything the user writes, reaches you only between tool calls.
