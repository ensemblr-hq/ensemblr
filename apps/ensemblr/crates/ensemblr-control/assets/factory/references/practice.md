# How the work is done

Every job that writes, checks or reviews follows this. Where the user has a skill for one of these, use it; nothing here needs one.

- **Smallest change** that fully meets the criteria. Reuse what the code has. Add no option, abstraction or dependency nobody asked for. Fix a bug at its cause, for every caller.
- **Logic:** write the failing test first, see it fail, then make it pass.
- **Unclear bug:** reproduce it, narrow it to a cause you can show, then fix that cause.
- **Unsure about an API:** read the framework's current documentation, or the pinned crate's source and its docs folder, before you use it.
- **UI:** follow the source's design. Without one: one type scale, one spacing scale, tokens for colour, every state designed.
- **Prose:** short, plain sentences. No sales language, no filler. `AGENTS.md` holds only what an agent can't read from the code, each fact once.
- **Review:** report what is wrong, unsafe, untested where it is risky, or not needed. On auth, sessions, permissions, payments and input handling, check who can reach it, what is validated and what leaks.
- **Screenshots:** use the browser tool you have (`agent-browser`, a Playwright tool, the project's own Playwright). With none, the visual verdict is `unverified`, named, and the pull request stays a draft.
