//! The GraphQL documents the daemon sends, each a named operation, which
//! the fake server dispatches on by name (so a test can't drift from the
//! client). Written against Linear's public API.

/// An issue's fields as a row lists it.
macro_rules! issue_fields {
    () => {
        "id identifier title priority url branchName updatedAt \
         state { id name type } team { id key } assignee { id name } project { name }"
    };
}

/// An issue's fields as its detail shows it.
macro_rules! detail_fields {
    () => {
        concat!(
            issue_fields!(),
            " description cycle { name number } \
             comments(first: 50) { nodes { id body createdAt user { name } } }"
        )
    };
}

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
/// shortcut: past 100 teams or 30 states a team, the rest are missing from
/// the editor's pickers; fetch the open issue's team states on their own if
/// an organization outgrows that.
pub const METADATA: Operation = Operation {
    name: "Metadata",
    document: "query Metadata { viewer { id name } \
               teams(first: 100) { nodes { id key name states(first: 30) { nodes { id name type position } } } } \
               users(first: 250) { nodes { id name } } \
               projects(first: 250) { nodes { id name } } \
               issueLabels(first: 250) { nodes { id name } } }",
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
        " } }"
    ),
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

/// Every operation, for the fake's dispatch.
pub const ALL: [Operation; 8] = [
    VIEWER,
    METADATA,
    ISSUES_PAGE,
    SEARCH_ISSUES,
    ISSUE_DETAIL,
    ISSUE_UPDATE,
    COMMENT_CREATE,
    ISSUE_CREATE,
];

#[cfg(test)]
mod tests {
    use super::ALL;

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
