//! The committed `.ensemblr-factory/dispatch.sh` and the settings that declare
//! it: what a repository ships to have the daemon run it unattended (ADR 0250).
//! The script reads the run's control URL and token from its environment,
//! calls the five ops the `automation` Origin may call plus one it may not
//! (ADR 0251), and writes each answer to its own file under `out`.

use std::path::Path;

/// The automation's name, as the settings declare it.
pub(crate) const NAME: &str = "factory-dispatch";

/// The settings block that declares [`NAME`].
pub(crate) const SETTINGS: &str = "[automations.factory-dispatch]\nevery = \"1m\"\ncommand = \"bash .ensemblr-factory/dispatch.sh\"\ntimeout = \"60s\"\n";

/// Where the script is committed, relative to the repository.
pub(crate) const PATH: &str = ".ensemblr-factory/dispatch.sh";

/// The answer files the script writes, in the order it makes the calls.
pub(crate) const ANSWERS: [&str; 12] = [
    "01-list-models",
    "02-list-workspaces",
    "03-create-base",
    "04-create-branch",
    "05-create-pull-request",
    "06-create-linear-issue",
    "07-create-forge-issue",
    "08-create-other-project",
    "09-list-tabs-before",
    "10-start-conversation",
    "11-list-tabs-after",
    "12-set-workspace-status",
];

/// The characters before the run's token in the prompt `startConversation`
/// gets, so the token crosses the 500-character cut `listTabs` makes.
pub(crate) const PROMPT_PADDING: usize = 480;

/// The script, writing answers under `out`, naming `other_project` as the
/// Project a run may not reach.
///
/// # Arguments
///
/// * `out` - the folder the answers and the run's token are written to.
/// * `other_project` - the id of a Project other than the run's own.
pub(crate) fn dispatch(out: &Path, other_project: &str) -> String {
    format!(
        r#"#!/usr/bin/env bash
set -u
OUT='{out}'
mkdir -p "$OUT"
printf %s "$ENSEMBLR_CONTROL_TOKEN" > "$OUT/token"
printf %s "$ENSEMBLR_CONTROL_URL" > "$OUT/url"

post() {{
  if command -v curl >/dev/null 2>&1; then
    curl -sS --max-time 30 -X POST "$ENSEMBLR_CONTROL_URL/invoke" \
      -H "Authorization: Bearer $ENSEMBLR_CONTROL_TOKEN" \
      -H 'Content-Type: application/json' --data "$1"
  else
    python3 -c 'import os, sys, urllib.request as u
request = u.Request(os.environ["ENSEMBLR_CONTROL_URL"] + "/invoke", data=sys.argv[1].encode(), headers={{"Authorization": "Bearer " + os.environ["ENSEMBLR_CONTROL_TOKEN"], "Content-Type": "application/json"}})
try:
    print(u.urlopen(request, timeout=30).read().decode())
except u.HTTPError as error:
    print(error.read().decode())' "$1"
  fi
}}

call() {{
  post "{{\"op\":\"$2\",\"args\":$3}}" > "$OUT/$1.tmp" && mv "$OUT/$1.tmp" "$OUT/$1.json"
}}

field() {{
  grep -o "\"$2\":\"[^\"]*\"" "$OUT/$1.json" | head -1 | cut -d'"' -f4
}}

call 01-list-models listModels '{{}}'
call 02-list-workspaces listWorkspaces '{{}}'
call 03-create-base createWorkspace '{{"name":"e2e-base","source":{{"kind":"base"}}}}'
call 04-create-branch createWorkspace '{{"name":"e2e-branch","source":{{"kind":"branch","branch":"feature"}}}}'
call 05-create-pull-request createWorkspace '{{"name":"e2e-pr","source":{{"kind":"pullRequest","number":7}}}}'
call 06-create-linear-issue createWorkspace '{{"name":"e2e-linear","source":{{"kind":"linearIssue","identifier":"ENG-1"}}}}'
call 07-create-forge-issue createWorkspace '{{"name":"e2e-forge","source":{{"kind":"forgeIssue","number":11}}}}'
call 08-create-other-project createWorkspace '{{"projectId":"{other_project}","name":"e2e-other","source":{{"kind":"base"}}}}'

WORKSPACE=$(field 03-create-base workspaceId)
call 09-list-tabs-before listTabs "{{\"workspaceId\":\"$WORKSPACE\"}}"
PADDING=$(printf 'x%.0s' $(seq 1 {padding}))
call 10-start-conversation startConversation "{{\"workspaceId\":\"$WORKSPACE\",\"prompt\":\"$PADDING $ENSEMBLR_CONTROL_TOKEN tail\",\"title\":\"Dispatch\",\"model\":\"fake/control-env\",\"thinkingLevel\":\"medium\",\"afkMode\":true}}"
call 11-list-tabs-after listTabs "{{\"workspaceId\":\"$WORKSPACE\"}}"
call 12-set-workspace-status setWorkspaceStatus "{{\"workspaceId\":\"$WORKSPACE\",\"status\":\"done\"}}"

echo "dispatch finished with token $ENSEMBLR_CONTROL_TOKEN"
"#,
        out = out.display(),
        padding = PROMPT_PADDING,
    )
}
