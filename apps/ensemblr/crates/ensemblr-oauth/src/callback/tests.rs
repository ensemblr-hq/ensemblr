//! The callback's five A07 cases, its timeout and its ports.

use std::time::Duration;

use super::{CONNECTED_PAGE, Callback, CallbackError};

const STATE: &str = "the-state-0123456789";

fn bind(timeout: Duration) -> Callback {
    Callback::bind(&[0], STATE.to_owned(), timeout).unwrap()
}

/// `method` on `path` at `port`, with `Sec-Fetch-Mode: mode` if one: the
/// status and the page.
async fn hit(
    port: u16,
    method: &'static str,
    path: &str,
    mode: Option<&'static str>,
) -> (u16, String) {
    let url = format!("http://127.0.0.1:{port}{path}");
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let answer = if method == "GET" {
            let mut request = agent.get(&url);
            if let Some(mode) = mode {
                request = request.header("Sec-Fetch-Mode", mode);
            }
            request.call()
        } else {
            agent.post(&url).send("")
        };
        let mut answer = answer.unwrap();
        let status = answer.status().as_u16();
        (status, answer.body_mut().read_to_string().unwrap())
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn it_listens_on_loopback_and_a_good_callback_gives_the_code() {
    let callback = bind(Duration::from_secs(30));
    let port = callback.port();
    assert_eq!(
        callback.redirect_uri(),
        format!("http://127.0.0.1:{port}/callback")
    );
    let (status, page) = hit(
        port,
        "GET",
        &format!("/callback?code=the-code&state={STATE}"),
        Some("navigate"),
    )
    .await;
    assert_eq!((status, page.as_str()), (200, CONNECTED_PAGE));
    assert_eq!(callback.code().await, Ok("the-code".to_owned()));
}

#[tokio::test]
async fn only_a_get_with_the_right_state_from_a_navigation_settles_it() {
    let callback = bind(Duration::from_secs(30));
    let port = callback.port();
    let good = format!("/callback?code=c1&state={STATE}");
    assert_eq!(hit(port, "POST", &good, None).await.0, 405);
    assert_eq!(hit(port, "GET", &good, Some("cors")).await.0, 403);
    assert_eq!(hit(port, "GET", "/callback?code=c1", None).await.0, 400);
    assert_eq!(
        hit(
            port,
            "GET",
            "/callback?code=c1&state=another-state-01234",
            None
        )
        .await
        .0,
        400
    );
    assert_eq!(hit(port, "GET", "/elsewhere", None).await.0, 404);
    // None of those settled it: the first good one does.
    assert_eq!(hit(port, "GET", &good, None).await.0, 200);
    assert_eq!(callback.code().await, Ok("c1".to_owned()));
}

#[tokio::test]
async fn a_second_callback_settles_nothing_again() {
    let callback = bind(Duration::from_secs(30));
    let port = callback.port();
    let first = format!("/callback?code=first&state={STATE}");
    let second = format!("/callback?code=second&state={STATE}");
    let (one, two) = tokio::join!(hit(port, "GET", &first, None), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        // Either refused as finished or the server has already gone.
        let url = format!("http://127.0.0.1:{port}{second}");
        tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into();
            agent
                .get(&url)
                .call()
                .map(|answer| answer.status().as_u16())
        })
        .await
        .unwrap()
    });
    assert_eq!(one.0, 200);
    assert!(!matches!(two, Ok(200)), "{two:?}");
    assert_eq!(callback.code().await, Ok("first".to_owned()));
}

#[tokio::test]
async fn a_refusal_settles_it_denied_and_no_page_echoes_the_request() {
    let callback = bind(Duration::from_secs(30));
    let port = callback.port();
    let (_, page) = hit(
        port,
        "GET",
        "/callback?code=x&state=%3Cscript%3Eecho-me%3C%2Fscript%3E",
        None,
    )
    .await;
    assert!(
        !page.contains("echo-me") && !page.contains("script>"),
        "{page}"
    );
    let (status, page) = hit(
        port,
        "GET",
        &format!("/callback?error=access_denied&error_description=echo-me&state={STATE}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(!page.contains("echo-me"));
    assert_eq!(callback.code().await, Err(CallbackError::Denied));
}

#[tokio::test]
async fn it_times_out_and_a_taken_port_is_busy() {
    let callback = bind(Duration::from_millis(50));
    let port = callback.port();
    assert_eq!(
        Callback::bind(&[port], STATE.to_owned(), Duration::from_secs(1)).unwrap_err(),
        CallbackError::PortsBusy
    );
    assert_eq!(callback.code().await, Err(CallbackError::TimedOut));
}

/// Checks that port zero allocates a usable loopback listener without a registered port.
#[tokio::test]
async fn any_loopback_port_can_receive_a_callback() {
    let callback = Callback::bind(&[0], STATE.to_owned(), Duration::from_secs(30)).unwrap();
    assert_ne!(callback.port(), 0);
    let path = format!("/callback?code=ephemeral&state={STATE}");
    assert_eq!(hit(callback.port(), "GET", &path, None).await.0, 200);
    assert_eq!(callback.code().await, Ok("ephemeral".to_owned()));
}
