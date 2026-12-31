//! The hosts each harness, each level and Browser control reach below Full
//! access (ADR 0017, ADR 0087, ADR 0089).

use ensemblr_base::{AccessLevel, Harness};

use crate::config::Config;
use crate::network::{HostPattern, NetworkPolicy};

/// Hosts Claude Code itself needs at every level: the API, sign-in, and
/// the connectors claude.ai provides.
pub const CLAUDE_HOSTS: [&str; 6] = [
    "anthropic.com",
    "*.anthropic.com",
    "claude.ai",
    "*.claude.ai",
    "claude.com",
    "*.claude.com",
];

/// Hosts Codex itself needs at every level: the API, its backend and the
/// sign-in that refreshes its login (`api.openai.com`, `chatgpt.com` and
/// `auth.openai.com`). Its own analytics go to `chatgpt.com` too, which it
/// can't do without, so unlike [`CLAUDE_TELEMETRY_HOSTS`] there is
/// no list of hosts to refuse quietly.
pub(crate) const CODEX_HOSTS: [&str; 4] =
    ["openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"];

/// Hosts Muse itself needs at every level: the model API, and where its
/// sign-in is refreshed (`auth.meta.com`).
pub(crate) const MUSE_HOSTS: [&str; 2] = ["api.meta.ai", "auth.meta.com"];

/// Hosts Pi itself needs at every level: the API hosts of the providers
/// Pi 1.3.0 has built in (the `baseUrl`s of its model catalog), and where
/// its signed-in providers refresh their tokens (`auth.openai.com`,
/// `auth.x.ai`, and `api.github.com` for Copilot's). Anthropic's are left
/// out (ADR 0001), and
/// so are the general cloud APIs some providers use, which would open far
/// more than a model: Amazon Bedrock's, Google Vertex AI's, Azure's and
/// Cloudflare's own API. A provider elsewhere, such as a local model or an
/// endpoint in Pi's `models.json`, needs Home access, or its host under
/// Settings → Network at Folder access (ADR 0089).
pub(crate) const PI_HOSTS: [&str; 38] = [
    "openrouter.ai",
    "ai-gateway.vercel.sh",
    "opencode.ai",
    "router.huggingface.co",
    "gateway.ai.cloudflare.com",
    "api.openai.com",
    "auth.openai.com",
    "chatgpt.com",
    "api.mistral.ai",
    "api.individual.githubcopilot.com",
    "api.github.com",
    "token-plan.ap-southeast-1.maas.aliyuncs.com",
    "token-plan.cn-beijing.maas.aliyuncs.com",
    "radius.pi.dev",
    "generativelanguage.googleapis.com",
    "inference.baseten.co",
    "api.fireworks.ai",
    "integrate.api.nvidia.com",
    "api.together.ai",
    "api.z.ai",
    "api.groq.com",
    "api.xiaomimimo.com",
    "token-plan-sgp.xiaomimimo.com",
    "token-plan-cn.xiaomimimo.com",
    "token-plan-ams.xiaomimimo.com",
    "open.bigmodel.cn",
    "api.x.ai",
    "auth.x.ai",
    "api.moonshot.cn",
    "api.moonshot.ai",
    "api.kimi.com",
    "api.minimaxi.com",
    "api.minimax.io",
    "api.ant-ling.com",
    "api.deepseek.com",
    "api.cerebras.ai",
    "api.typesafe.ai",
    "api.meta.ai",
];

/// Hosts Claude Code sends its own telemetry to. Every level below Home
/// access refuses them and Claude Code carries on without (ADR 0017), so a
/// Task isn't told about them as hosts its sandbox refused.
pub(crate) const CLAUDE_TELEMETRY_HOSTS: [&str; 1] = ["*.datadoghq.com"];

/// What Browser control reaches on top of the level's own hosts: the bridge
/// Claude in Chrome talks to (ADR 0022).
pub(crate) const BROWSER_CONTROL_HOSTS: [&str; 1] = ["bridge.claudeusercontent.com"];

/// What Folder access may reach on top of the harness's hosts
/// ([`CLAUDE_HOSTS`], [`CODEX_HOSTS`] or [`PI_HOSTS`]): package
/// registries and GitHub, so a contained shell can install packages and
/// fetch code.
pub const FOLDER_ACCESS_HOSTS: [&str; 14] = [
    "github.com",
    "*.github.com",
    "*.githubusercontent.com",
    "registry.npmjs.org",
    "registry.yarnpkg.com",
    "pypi.org",
    "files.pythonhosted.org",
    "crates.io",
    "*.crates.io",
    "proxy.golang.org",
    "sum.golang.org",
    "rubygems.org",
    "repo.maven.apache.org",
    "jsr.io",
];

/// The hosts `level` may connect to for a Task on `harness`.
pub(super) fn network(level: AccessLevel, harness: Harness, config: &Config) -> NetworkPolicy {
    let exceptions = config
        .servers
        .iter()
        .flat_map(|server| server.hosts.iter().cloned());
    let own: &[&str] = match harness {
        Harness::ClaudeCode => &CLAUDE_HOSTS,
        Harness::Codex => &CODEX_HOSTS,
        Harness::Pi => &PI_HOSTS,
        Harness::Muse => &MUSE_HOSTS,
    };
    let hosts = |extra: &[&str]| -> Vec<HostPattern> {
        own.iter()
            .chain(extra)
            .filter_map(|host| host.parse().ok())
            .collect()
    };
    match level {
        AccessLevel::Sandboxed => {
            NetworkPolicy::Allowlist(hosts(&[]).into_iter().chain(exceptions).collect())
        }
        AccessLevel::FolderAccess => NetworkPolicy::Allowlist(
            hosts(&FOLDER_ACCESS_HOSTS)
                .into_iter()
                .chain(config.allow.iter().cloned())
                .chain(exceptions)
                .collect(),
        ),
        AccessLevel::HomeAccess | AccessLevel::FullAccess => NetworkPolicy::Open,
    }
}
