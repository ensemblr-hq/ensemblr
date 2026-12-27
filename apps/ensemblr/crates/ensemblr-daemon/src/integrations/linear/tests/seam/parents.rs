//! The parent rules of both trackers' control tools, on their fakes.
use super::*;

/// One signed-in organization holding `ENG-1`, `ENG-2` and `ENG-3`.
struct World {
    case: Case,
    fake: Fake,
    fixture: Fixture,
    origin: Origin,
}

impl World {
    /// Signs `case`'s fake in and puts its implementation behind both ports.
    async fn start(case: Case) -> Self {
        let (fake, fixture) = case.world().await;
        fake.unpaced();
        let mut first = issue("a-1", "ENG-1", "team-a", "unstarted", 1);
        first.project = Some(("project-1".to_owned(), "Platform".to_owned()));
        fake.seed(org(
            "org-a",
            "Acme",
            "team-a",
            vec![
                first,
                issue("a-2", "ENG-2", "team-a", "unstarted", 2),
                issue("a-3", "ENG-3", "team-a", "unstarted", 3),
            ],
        ));
        let shared = &fixture.shared;
        case.sign_in(shared, &fake, "org-a").await;
        let workspace = &shared.control.policy.workspace;
        workspace.linear.connect(case.implementation());
        workspace.kaneo.connect(case.implementation());
        let origin = fixture.root(SessionModes::OFF);
        Self {
            case,
            fake,
            fixture,
            origin,
        }
    }

    /// Runs `op`, spelled for Linear, with `arguments` and returns the reply.
    async fn run(&self, op: Op, mut arguments: Value) -> Value {
        let op = match (self.case, op) {
            (Case::Kaneo, Op::LinearGetIssue) => Op::KaneoGetIssue,
            (Case::Kaneo, Op::LinearUpdateIssue) => Op::KaneoUpdateIssue,
            _ => op,
        };
        if matches!(self.case, Case::Kaneo) {
            arguments["organization"] = json!("org-a");
        }
        run(&self.fixture.shared, &self.origin, op, arguments).await
    }

    /// Updates `issue`'s parent to `parent`, returning the reply.
    async fn parent(&self, issue: &str, parent: &str) -> Value {
        self.run(
            Op::LinearUpdateIssue,
            json!({"issueId": issue, "parentId": parent}),
        )
        .await
    }

    /// Returns what `get_issue` answers for `issue`.
    async fn read(&self, issue: &str) -> Value {
        let reply = self
            .run(Op::LinearGetIssue, json!({"issueId": issue}))
            .await;
        assert_eq!(reply["status"], "ok", "{reply}");
        reply["issue"].clone()
    }
}

/// A parent is set once, read back, left alone when named again, refused when
/// another or the issue itself is named, and detached by an empty id.
#[tokio::test(flavor = "multi_thread")]
async fn an_issues_parent_is_set_read_kept_and_detached() {
    for case in implementations() {
        let world = World::start(case).await;
        assert_eq!(world.read("ENG-2").await["parent"], Value::Null);

        let writes = world.fake.writes();
        let detached = world.parent("ENG-2", "").await;
        assert_eq!(detached["status"], "ok", "{detached}");
        assert_eq!(world.fake.writes(), writes, "nothing to detach");

        let itself = world.parent("ENG-2", "a-2").await;
        assert_eq!(itself["status"], "refused", "{itself}");
        assert!(itself["message"].as_str().unwrap().contains("ENG-2"));
        let unknown = world.parent("ENG-2", "ENG-99").await;
        assert_eq!(unknown["status"], "not-found", "{unknown}");
        assert_eq!(world.fake.writes(), writes);

        let set = world.parent("ENG-2", "ENG-1").await;
        assert_eq!(set["status"], "ok", "{set}");
        assert_eq!(
            world.read("ENG-2").await["parent"],
            json!({"id": "a-1", "identifier": "ENG-1"})
        );
        assert_eq!(world.read("ENG-1").await["parent"], Value::Null);

        let writes = world.fake.writes();
        let again = world.parent("ENG-2", "a-1").await;
        assert_eq!(again["status"], "ok", "{again}");
        let other = world
            .run(
                Op::LinearUpdateIssue,
                json!({"issueId": "ENG-2", "parentId": "ENG-3", "title": "Unwritten"}),
            )
            .await;
        assert_eq!(other["status"], "refused", "{other}");
        assert!(other["message"].as_str().unwrap().contains("ENG-1"));
        assert_eq!(world.fake.writes(), writes);

        let detached = world.parent("ENG-2", "").await;
        assert_eq!(detached["status"], "ok", "{detached}");
        assert_eq!(world.read("ENG-2").await["parent"], Value::Null);
    }
}

/// When the tracker refuses the parent after the other fields were written,
/// the answer says which part was applied.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_parent_says_the_other_changes_were_applied() {
    for case in implementations() {
        let world = World::start(case).await;
        assert_eq!(world.parent("ENG-2", "ENG-1").await["status"], "ok");

        let reply = world
            .run(
                Op::LinearUpdateIssue,
                json!({"issueId": "ENG-1", "parentId": "ENG-2", "title": "Renamed"}),
            )
            .await;

        assert_eq!(reply["status"], "failed", "{reply}");
        let message = reply["message"].as_str().unwrap();
        assert!(message.contains("other changes were applied"), "{message}");
        let read = world.read("ENG-1").await;
        assert_eq!(read["title"], "Renamed");
        assert_eq!(read["parent"], Value::Null);

        let alone = world.parent("ENG-1", "ENG-2").await;
        assert_eq!(alone["status"], "failed", "{alone}");
        assert!(!alone["message"].as_str().unwrap().contains("applied:"));
    }
}

/// `get_issue` of Linear names the issue's project, or null; Kaneo's `teamId`
/// is its project, so its answer has no such field.
#[tokio::test(flavor = "multi_thread")]
async fn a_linear_issue_read_names_its_project() {
    let linear = World::start(Case::Linear).await;
    assert_eq!(
        linear.read("ENG-1").await["project"],
        json!({"id": "project-1", "name": "Platform"})
    );
    assert_eq!(linear.read("ENG-2").await["project"], Value::Null);
    assert!(
        linear
            .read("ENG-2")
            .await
            .as_object()
            .unwrap()
            .contains_key("project")
    );
    let kaneo = World::start(Case::Kaneo).await;
    assert!(
        !kaneo
            .read("ENG-1")
            .await
            .as_object()
            .unwrap()
            .contains_key("project")
    );
}
