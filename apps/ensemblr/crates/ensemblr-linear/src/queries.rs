//! The GraphQL documents the daemon sends, each a named operation, which
//! the fake server dispatches on by name (so a test can't drift from the
//! client). Written against Linear's public API.

/// An issue's fields as a row lists it.
macro_rules! issue_fields {
    () => {
        "id identifier title priority url branchName updatedAt \
         state { id name type } team { id key } assignee { id name } project { id name }"
    };
}

/// An issue's fields as its detail shows it.
macro_rules! detail_fields {
    () => {
        concat!(
            issue_fields!(),
            " description cycle { name number } parent { id identifier } \
             comments(first: 50) { nodes { id body createdAt user { name } } \
             pageInfo { hasNextPage endCursor } }"
        )
    };
}

/// How many comments the issue's detail carries; [`ISSUE_COMMENTS`] reads
/// the rest.
pub const DETAIL_COMMENTS: usize = 50;

/// How many comments a page of [`ISSUE_COMMENTS`] carries.
pub const COMMENTS_PAGE: usize = 100;

/// How many states a team brings in [`METADATA`].
pub const STATES_PER_TEAM: usize = 30;

/// One operation: its name and its document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    /// `operationName`.
    pub name: &'static str,
    /// The document.
    pub document: &'static str,
}

/// Who signed in, and where.
pub const VIEWER: Operation = Operation {
    name: "Viewer",
    document: "query Viewer { viewer { id name } organization { id name urlKey } }",
};

/// The tables an editor needs: teams with their states, users, projects,
/// labels. Linear refuses a query over 10,000 points whole, and teams
/// times their states dominate: 250 teams of 50 states scored 18,980.
/// shortcut: past 100 teams, 30 states a team, or 250 users, projects or
/// labels, the rest are missing from the editor's pickers and from
/// `linear_get_metadata`, which then says `truncated`
/// ([`crate::model::Metadata::truncated`]); page each list with `after`
/// as `IssuesPage` does, and fetch the open issue's team states on their
/// own, if an organization outgrows that.
pub const METADATA: Operation = Operation {
    name: "Metadata",
    document: "query Metadata { viewer { id name } \
               teams(first: 100) { nodes { id key name states(first: 30) { nodes { id name type position } } } \
               pageInfo { hasNextPage } } \
               users(first: 250) { nodes { id name } pageInfo { hasNextPage } } \
               projects(first: 250) { nodes { id name } pageInfo { hasNextPage } } \
               issueLabels(first: 250) { nodes { id name } pageInfo { hasNextPage } } }",
};

/// A page of issues, most recently updated first:
/// `$filter: IssueFilter, $after: String, $first: Int!`.
pub const ISSUES_PAGE: Operation = Operation {
    name: "IssuesPage",
    document: concat!(
        "query IssuesPage($filter: IssueFilter, $after: String, $first: Int!) { \
         issues(filter: $filter, after: $after, first: $first, orderBy: updatedAt) { nodes { ",
        issue_fields!(),
        " } pageInfo { hasNextPage endCursor } } }"
    ),
};

/// Changed issues, including archived and trashed rows, oldest first.
pub const ISSUES_DELTA: Operation = Operation {
    name: "IssuesDelta",
    document: concat!(
        "query IssuesDelta($since: DateTimeOrDuration!, $after: String) { \
         issues(filter: {updatedAt: {gte: $since}}, includeArchived: true, \
         after: $after, first: 50, sort: [{updatedAt: {order: Ascending}}]) { nodes { ",
        issue_fields!(),
        " archivedAt trashed } pageInfo { hasNextPage endCursor } } }"
    ),
};

/// The row of one issue by id or identifier, without its description or comments.
pub const ISSUE_LOOKUP: Operation = Operation {
    name: "IssueLookup",
    document: concat!(
        "query IssueLookup($id: String!) { issue(id: $id) { ",
        issue_fields!(),
        " parent { id identifier } archivedAt trashed } }"
    ),
};

/// Linear's search: `$term: String!, $first: Int!`.
pub const SEARCH_ISSUES: Operation = Operation {
    name: "SearchIssues",
    document: concat!(
        "query SearchIssues($term: String!, $first: Int!) { \
         searchIssues(term: $term, first: $first) { nodes { ",
        issue_fields!(),
        " } } }"
    ),
};

/// One issue by id or identifier (`ENG-1`), with its description and
/// comments: `$id: String!`.
pub const ISSUE_DETAIL: Operation = Operation {
    name: "IssueDetail",
    document: concat!(
        "query IssueDetail($id: String!) { issue(id: $id) { ",
        detail_fields!(),
        " archivedAt trashed } }"
    ),
};

/// An issue's comments after `$after`, oldest first:
/// `$id: String!, $after: String`.
pub const ISSUE_COMMENTS: Operation = Operation {
    name: "IssueComments",
    document: "query IssueComments($id: String!, $after: String) { issue(id: $id) { \
               comments(first: 100, after: $after) { nodes { id body createdAt user { name } } \
               pageInfo { hasNextPage endCursor } } } }",
};

/// Changes an issue: `$id: String!, $input: IssueUpdateInput!`.
pub const ISSUE_UPDATE: Operation = Operation {
    name: "IssueUpdate",
    document: concat!(
        "mutation IssueUpdate($id: String!, $input: IssueUpdateInput!) { \
         issueUpdate(id: $id, input: $input) { success issue { ",
        detail_fields!(),
        " } } }"
    ),
};

/// Pages outgoing issue relations for `$id` after `$after`.
pub const ISSUE_DUPLICATE_RELATIONS: Operation = Operation {
    name: "IssueDuplicateRelations",
    document: "query IssueDuplicateRelations($id: String!, $after: String) { issue(id: $id) { relations(first: 100, after: $after) { nodes { type relatedIssue { id } } pageInfo { hasNextPage endCursor } } } }",
};

/// Links a duplicate to its original using `$input: IssueRelationCreateInput!`.
pub const ISSUE_RELATION_CREATE: Operation = Operation {
    name: "IssueRelationCreate",
    document: "mutation IssueRelationCreate($input: IssueRelationCreateInput!) { issueRelationCreate(input: $input) { success } }",
};

/// Comments on an issue: `$input: CommentCreateInput!`.
pub const COMMENT_CREATE: Operation = Operation {
    name: "CommentCreate",
    document: "mutation CommentCreate($input: CommentCreateInput!) { \
               commentCreate(input: $input) { success comment { id } } }",
};

/// Files an issue: `$input: IssueCreateInput!`.
pub const ISSUE_CREATE: Operation = Operation {
    name: "IssueCreate",
    document: concat!(
        "mutation IssueCreate($input: IssueCreateInput!) { \
         issueCreate(input: $input) { success issue { ",
        issue_fields!(),
        " } } }"
    ),
};

/// The teams an issue pickup's claims may name:
/// `$filter: TeamFilter, $after: String`.
pub const READY_TEAMS: Operation = Operation {
    name: "ReadyTeams",
    document: "query ReadyTeams($filter: TeamFilter, $after: String) { \
               teams(filter: $filter, after: $after, first: 50) { nodes { id key } \
               pageInfo { hasNextPage endCursor } } }",
};

/// The Linear projects an issue pickup's claims may name:
/// `$filter: ProjectFilter, $after: String`.
pub const READY_PROJECTS: Operation = Operation {
    name: "ReadyProjects",
    document: "query ReadyProjects($filter: ProjectFilter, $after: String) { \
               projects(filter: $filter, after: $after, first: 50) { \
               nodes { id name teams(first: 50) { nodes { id } } } \
               pageInfo { hasNextPage endCursor } } }",
};

/// One status the filter keeps, which tells whether a ready marker is one:
/// `$filter: WorkflowStateFilter`.
pub const READY_STATES: Operation = Operation {
    name: "ReadyStates",
    document: "query ReadyStates($filter: WorkflowStateFilter) { \
               workflowStates(filter: $filter, first: 1) { nodes { id } } }",
};

/// The open issues issue pickup starts, oldest update first:
/// `$filter: IssueFilter, $after: String`.
pub const READY_ISSUES: Operation = Operation {
    name: "ReadyIssues",
    document: concat!(
        "query ReadyIssues($filter: IssueFilter, $after: String) { \
         issues(filter: $filter, after: $after, first: 100, \
         sort: [{updatedAt: {order: Ascending}}]) { nodes { ",
        issue_fields!(),
        " } pageInfo { hasNextPage endCursor } } }"
    ),
};

/// Every operation, for the fake's dispatch.
pub const ALL: [Operation; 17] = [
    VIEWER,
    METADATA,
    ISSUES_PAGE,
    ISSUES_DELTA,
    ISSUE_LOOKUP,
    SEARCH_ISSUES,
    ISSUE_DETAIL,
    ISSUE_COMMENTS,
    ISSUE_UPDATE,
    ISSUE_RELATION_CREATE,
    ISSUE_DUPLICATE_RELATIONS,
    COMMENT_CREATE,
    ISSUE_CREATE,
    READY_TEAMS,
    READY_PROJECTS,
    READY_STATES,
    READY_ISSUES,
];

#[cfg(test)]
mod tests {
    use super::{
        ALL, COMMENTS_PAGE, DETAIL_COMMENTS, ISSUE_COMMENTS, ISSUE_DETAIL, METADATA,
        STATES_PER_TEAM,
    };

    #[test]
    fn the_page_sizes_the_code_reads_are_the_ones_the_documents_ask() {
        let first = |size: usize| format!("(first: {size}");
        assert!(
            METADATA
                .document
                .contains(&format!("states{}", first(STATES_PER_TEAM)))
        );
        assert!(
            ISSUE_DETAIL
                .document
                .contains(&format!("comments{}", first(DETAIL_COMMENTS)))
        );
        assert!(
            ISSUE_COMMENTS
                .document
                .contains(&format!("comments{}", first(COMMENTS_PAGE)))
        );
    }

    #[test]
    fn every_capped_metadata_list_asks_whether_it_goes_on() {
        for list in ["teams", "users", "projects", "issueLabels"] {
            let (_, rest) = METADATA.document.split_once(&format!("{list}(")).unwrap();
            let (_, after) = rest.split_once('{').unwrap();
            // Up to the list's own closing brace, past any nested one.
            let mut depth = 1;
            let body: String = after
                .chars()
                .take_while(|c| {
                    depth += match c {
                        '{' => 1,
                        '}' => -1,
                        _ => 0,
                    };
                    depth > 0
                })
                .collect();
            assert!(
                body.ends_with("pageInfo { hasNextPage } "),
                "{list} doesn't ask pageInfo: {body}"
            );
        }
    }

    #[test]
    fn each_document_names_its_operation_and_its_braces_balance() {
        for operation in ALL {
            let head = operation.document.split(['(', '{']).next().unwrap();
            assert!(head.trim().ends_with(operation.name), "{}", operation.name);
            let opened = operation.document.matches('{').count();
            assert_eq!(
                opened,
                operation.document.matches('}').count(),
                "{}",
                operation.name
            );
        }
    }

    /// Linear refuses a whole query over this many points
    /// (<https://linear.app/developers/rate-limiting>).
    const MOST_COMPLEX: f64 = 10_000.;

    /// A page size given as a variable counts as Linear's largest page.
    const LARGEST_PAGE: f64 = 250.;

    /// `tokens` from just inside a `{` to its `}`, scored as Linear does:
    /// 0.1 a property, 1 an object, a connection's children times its
    /// `first`. Counts `nodes` as an object too, so it errs high.
    fn score(tokens: &[&str], at: &mut usize) -> f64 {
        let mut total = 0.;
        while tokens[*at] != "}" {
            *at += 1;
            let mut first = 1.;
            if tokens[*at] == "(" {
                while tokens[*at] != ")" {
                    if tokens[*at] == "first" {
                        first = tokens[*at + 2].parse().unwrap_or(LARGEST_PAGE);
                    }
                    *at += 1;
                }
                *at += 1;
            }
            if tokens[*at] == "{" {
                *at += 1;
                total += 1. + first * score(tokens, at);
                *at += 1;
            } else {
                total += 0.1;
            }
        }
        total
    }

    fn complexity(document: &str) -> f64 {
        let spaced = ["{", "}", "(", ")", ":"]
            .iter()
            .fold(document.to_owned(), |text, mark| {
                text.replace(mark, &format!(" {mark} "))
            });
        let tokens: Vec<&str> = spaced.split_whitespace().collect();
        let mut at = tokens.iter().position(|token| *token == "{").unwrap() + 1;
        score(&tokens, &mut at)
    }

    #[test]
    fn each_document_stays_under_linears_complexity_limit() {
        for operation in ALL {
            let points = complexity(operation.document);
            assert!(
                points <= MOST_COMPLEX,
                "{} scores {points}, over Linear's {MOST_COMPLEX}",
                operation.name
            );
        }
    }
}
