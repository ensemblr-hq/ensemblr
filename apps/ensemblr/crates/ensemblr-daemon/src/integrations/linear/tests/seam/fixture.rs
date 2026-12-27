//! Tracker-specific mechanics for the unchanged account contract assertions.
use super::*;
use ensemblr_kaneo::fake::FakeKaneo;

/// The two implementations exercised by every common account contract.
#[derive(Clone, Copy)]
pub(super) enum Case {
    Linear,
    Kaneo,
}
/// A pair of independently addressable organizations and their REST or GraphQL fixture.
pub(super) enum Fake {
    Linear(FakeLinear),
    Kaneo(Box<(FakeKaneo, FakeKaneo)>),
}
/// A normalized operation record used by the shared contract.
pub(super) struct Recorded {
    pub(super) operation: Option<String>,
}
impl Case {
    /// Returns this case's frozen account implementation.
    pub(super) fn implementation(self) -> Arc<dyn TrackerAccounts> {
        match self {
            Self::Linear => Arc::new(crate::integrations::linear::Implementation),
            Self::Kaneo => Arc::new(crate::integrations::kaneo::Implementation),
        }
    }
    /// Starts this case's two organizations and daemon fixture.
    pub(super) async fn world(self) -> (Fake, Fixture) {
        match self {
            Self::Linear => {
                let (fake, fixture) = world().await;
                (Fake::Linear(fake), fixture)
            }
            Self::Kaneo => {
                let a = FakeKaneo::start().await.unwrap();
                let b = FakeKaneo::start().await.unwrap();
                seed(
                    &a,
                    org(
                        "org-a",
                        "Acme",
                        "team-a",
                        vec![
                            issue("a-1", "ENG-1", "team-a", "unstarted", 1),
                            issue("a-2", "ENG-2", "team-a", "backlog", 2),
                        ],
                    ),
                );
                seed(
                    &b,
                    org(
                        "org-b",
                        "Bolt",
                        "team-b",
                        vec![issue("b-1", "ENG-1", "team-b", "unstarted", 3)],
                    ),
                );
                (
                    Fake::Kaneo(Box::new((a, b))),
                    Fixture::with_config(|_| {}).await,
                )
            }
        }
    }
    /// Connects `organization` on `fake` through `shared`, returning its neutral account.
    pub(super) async fn sign_in(
        self,
        shared: &Arc<Shared>,
        fake: &Fake,
        organization: &str,
    ) -> TrackerAccountRef {
        match fake {
            Fake::Linear(fake) => sign_in(shared, fake, organization).await.into(),
            Fake::Kaneo(pair) => {
                let fake = if organization == "org-a" {
                    &pair.0
                } else {
                    &pair.1
                };
                let response = crate::integrations::handle(
                    shared,
                    R::KaneoConnect {
                        address: fake.endpoints.web.clone(),
                        api_address: None,
                        key: ensemblr_protocol::SecretValue::new("fixture-value".into()),
                        kind: ensemblr_protocol::KaneoCredentialKind::ApiKey,
                        expires_at: None,
                    },
                )
                .await
                .unwrap();
                let Response::Integrations(IntegrationsResponse::KaneoSignedIn { account }) =
                    response
                else {
                    panic!("no account");
                };
                self.implementation()
                    .refresh(shared, IssueScope::Unstarted, true)
                    .await;
                account.id.into()
            }
        }
    }
    /// Builds the linked issue for the first organization.
    pub(super) fn linked(self) -> LinkedIssue {
        match self {
            Self::Linear => linked("org-a", "a-1", "ENG-1", "team-a"),
            Self::Kaneo => LinkedIssue {
                url: "https://example.test/ENG-1".into(),
                tracker: Tracker::Kaneo(Box::new(ensemblr_core::integrations::KaneoIssueRef {
                    organization: ensemblr_core::integrations::KaneoOrganizationId::new("org-a"),
                    issue: ensemblr_core::integrations::KaneoIssueId::new("a-1"),
                    key: "ENG-1".into(),
                    project: ensemblr_core::integrations::KaneoProjectId::new("team-a"),
                })),
            },
        }
    }
    /// Returns this case's missing-account Setup warning.
    pub(super) fn missing(self) -> ensemblr_core::setup::CheckProblem {
        match self {
            Self::Linear => ensemblr_core::setup::CheckProblem::LinearNotConnected,
            Self::Kaneo => ensemblr_core::setup::CheckProblem::KaneoNotConnected,
        }
    }
    /// Checks the expected typed ambiguity refusal for `result`.
    pub(super) fn ambiguous(
        self,
        result: &Result<crate::integrations::tracker::IssueDetail, Failure>,
    ) -> bool {
        match self {
            Self::Linear => matches!(
                result,
                Err(Failure::Integrations(
                    IntegrationsFailure::LinearAmbiguousAccount { .. }
                ))
            ),
            Self::Kaneo => {
                matches!(result,Err(Failure::InvalidRequest {field}) if field=="account")
            }
        }
    }
    /// Identifies this case's narrowed-account subscription notice.
    pub(super) fn narrowed(self, notice: &IntegrationsNotice) -> bool {
        match self {
            Self::Linear => matches!(notice, IntegrationsNotice::LinearNarrowed { .. }),
            Self::Kaneo => matches!(notice, IntegrationsNotice::KaneoNarrowed { .. }),
        }
    }
    /// Returns the expected freshness source for `account`.
    pub(super) fn source(self, account: TrackerAccountRef) -> TrackerSource {
        match (self, account) {
            (Self::Linear, TrackerAccountRef::Linear(account)) => TrackerSource::Linear { account },
            (Self::Kaneo, TrackerAccountRef::Kaneo(account)) => TrackerSource::Kaneo { account },
            _ => panic!("fixture account has another tracker"),
        }
    }
    /// Sets the last full scope age for `account` in `shared`.
    pub(super) async fn age(self, shared: &Shared, account: TrackerAccountRef, age: Duration) {
        match (self, account) {
            (Self::Linear, TrackerAccountRef::Linear(account)) => {
                set_scope_age(shared, account, age);
            }
            (Self::Kaneo, TrackerAccountRef::Kaneo(account)) => {
                crate::integrations::kaneo::sync::set_age(shared, account, age).await;
            }
            _ => panic!("fixture account has another tracker"),
        }
    }
}
impl Fake {
    /// Replaces the first organization's fixture data with `organization`.
    pub(super) fn seed(&self, organization: Organization) {
        match self {
            Self::Linear(fake) => fake.seed(organization),
            Self::Kaneo(pair) => seed(&pair.0, organization),
        }
    }
    /// Makes `organization` unreachable with the shared contract's `failure`.
    pub(super) fn fail(&self, organization: &str, failure: FakeFailure) {
        match self {
            Self::Linear(fake) => fake.fail(organization, failure),
            Self::Kaneo(pair) => {
                let fake = if organization == "org-a" {
                    &pair.0
                } else {
                    &pair.1
                };
                fake.fail(ensemblr_kaneo::fake::Failure::Unreachable);
            }
        }
    }
    /// Returns the normalized recorded operations from this fixture.
    pub(super) fn requests(&self) -> Vec<Recorded> {
        match self {
            Self::Linear(fake) => fake
                .requests()
                .into_iter()
                .map(|r| Recorded {
                    operation: r.operation,
                })
                .collect(),
            Self::Kaneo(pair) => pair
                .0
                .requests()
                .into_iter()
                .chain(pair.1.requests())
                .map(|r| Recorded {
                    operation: Some(
                        if r == "GET /openapi" {
                            "IssuesPage"
                        } else if r.starts_with("PATCH /task/") {
                            "IssueUpdate"
                        } else if r.starts_with("POST /task/") {
                            "IssueCreate"
                        } else {
                            "Other"
                        }
                        .into(),
                    ),
                })
                .collect(),
        }
    }
    /// Raises the first organization's call budget past what a test spends.
    pub(super) fn unpaced(&self) {
        if let Self::Kaneo(pair) = self {
            pair.0.rate_limit(10_000);
        }
    }
    /// Lists the requests the first Kaneo instance was asked for.
    pub(super) fn kaneo_requests(&self) -> Vec<String> {
        match self {
            Self::Linear(_) => Vec::new(),
            Self::Kaneo(pair) => pair.0.requests(),
        }
    }
    /// Counts the relation reads the first Kaneo organization was asked for.
    pub(super) fn relation_reads(&self) -> usize {
        match self {
            Self::Linear(_) => 0,
            Self::Kaneo(pair) => pair
                .0
                .requests()
                .iter()
                .filter(|r| r.starts_with("GET /task-relation/"))
                .count(),
        }
    }
    /// Takes the relation read away from the first Kaneo instance.
    pub(super) fn drop_relations(&self) {
        if let Self::Kaneo(pair) = self {
            pair.0.drop_operation("GET", "/task-relation/{taskId}");
        }
    }
    /// Counts the writes the first organization was asked for that change an
    /// issue or its relations.
    pub(super) fn writes(&self) -> usize {
        match self {
            Self::Linear(fake) => fake
                .requests()
                .iter()
                .filter(|r| r.operation.as_deref() == Some("IssueUpdate"))
                .count(),
            Self::Kaneo(pair) => pair
                .0
                .requests()
                .iter()
                .filter(|r| {
                    r.starts_with("PATCH ")
                        || r.starts_with("POST /task-relation")
                        || r.starts_with("DELETE /task-relation")
                })
                .count(),
        }
    }
    /// Adds `count` comments to `id`, ending with that count's decimal spelling.
    pub(super) fn comment_on(&self, id: &str, count: usize) {
        match self {
            Self::Linear(fake) => fake.comment_on(id, count),
            Self::Kaneo(pair) => {
                for n in 1..=count {
                    pair.0.comment_on(id,json!({"id":n.to_string(),"taskId":id,"userId":"user","content":n.to_string(),"createdAt":"x","updatedAt":"x","user":{"name":"User","image":null}}));
                }
            }
        }
    }
    /// Returns this fixture's neutral workflow type for `id`.
    pub(super) fn state_of(&self, id: &str) -> Option<String> {
        match self {
            Self::Linear(fake) => fake.state_of(id),
            Self::Kaneo(pair) => pair.0.column_of(id).map(|s| {
                match s.as_str() {
                    "planned" => "backlog",
                    "to-do" => "unstarted",
                    "in-review" => "started",
                    other => other,
                }
                .to_owned()
            }),
        }
    }
    /// Adds more labels than the metadata response cap for `organization`.
    pub(super) fn more_labels(&self, organization: &str) {
        match self {Self::Linear(fake)=>fake.more_labels(organization),Self::Kaneo(pair)=>pair.0.set(&format!("/label/workspace/{organization}"),json!((0..251).map(|i|json!({"id":i.to_string(),"name":"Label","color":"red","createdAt":"x","updatedAt":"x"})).collect::<Vec<_>>()))}
    }
}
/// Seeds Kaneo `fake` with the same organization, workflow ids and issue identities as the Linear fixture.
fn seed(fake: &FakeKaneo, organization: Organization) {
    let org_id = &organization.id;
    fake.sign_in_to(
        json!({"id":"user","name":"User","email":"user@example.test","managedProfileFields":[]}),
    );
    fake.seed(ensemblr_kaneo::model::Organization {
        id: org_id.clone(),
        name: organization.name,
        slug: org_id.clone(),
        logo: None,
        description: None,
        created_at: "x".into(),
        role: None,
    });
    let team = &organization.teams[0];
    fake.set("/project",json!([{"id":team.id,"workspaceId":org_id,"slug":team.key,"name":team.name,"createdAt":"x","position":0,"lastTaskNumber":2}]));
    fake.set(&format!("/column/{}",team.id),json!([("backlog","planned",false),("todo","to-do",false),("in-review","in-review",false),("done","done",true),("canceled","archived",false)].into_iter().enumerate().map(|(i,(suffix,slug,final_column))|json!({"id":format!("{}-{suffix}",team.id),"projectId":team.id,"name":suffix,"slug":slug,"position":i,"isFinal":final_column,"createdAt":"x","updatedAt":"x"})).collect::<Vec<_>>()));
    for issue in organization.issues {
        let status = match issue.state_type.as_str() {
            "unstarted" => "to-do",
            "backlog" => "planned",
            "completed" => "done",
            "canceled" => "archived",
            _ => "in-review",
        };
        fake.set(&format!("/task/{}",issue.id),json!({"id":issue.id,"ticketId":issue.identifier,"workspaceSlug":org_id,"projectId":team.id,"number":issue.identifier.rsplit('-').next().unwrap().parse::<u64>().unwrap(),"title":issue.title,"status":status,"priority":"high","createdAt":"x"}));
    }
}
