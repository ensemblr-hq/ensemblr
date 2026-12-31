//! A local executable speaking MSP for Session tests without an account.

use super::*;
use ensemblr_harness::Lines;
use std::process::Stdio;
use tokio::process::Command;

/// The fake protocol peer: echoes correlated params and plays complete turns.
const SCRIPT: &str = r#"
import json,sys,time

def emit(message):
    """Writes the supplied message as one JSON-RPC line; returns nothing."""
    print(json.dumps(dict(jsonrpc='2.0', **message)),flush=True)

pending=None
goal=None
compact_outcome='compacted'
child_pages=0
approval_mode="allowAll"
for line in sys.stdin:
    q=json.loads(line)
    assert q['jsonrpc']=='2.0'
    method=q.get('method')
    if not method: continue
    p=q.get('params',{})
    if method=='silent': continue
    if method=='die': sys.exit(0)
    result=p
    if method in ('session/start','session/resume','session/fork'):
        approval_mode=p.get('config',{}).get('fakeApprovalMode','allowAll')
    if method=='session/start': result={'session':{'sessionId':p.get('sessionId')}}
    if method=='session/setApprovalMode':
        result={'effectiveMode':{'mode':approval_mode}}
    if method=='compact-outcome': compact_outcome=p['outcome']
    if method=='session/compact':
        if compact_outcome=='refuse':
            emit({'id':q['id'],'error':{'code':-32030,'message':'compaction refused'}})
            continue
        if compact_outcome=='die': sys.exit(0)
        if compact_outcome=='hold':
            emit({'id':q['id'],'result':{'status':'accepted'}})
            continue
        if compact_outcome=='late': time.sleep(0.1)
        sid=p['sessionId']
        item={'itemId':'compact-'+str(q['id']), 'kind':'compaction', 'trigger':'manual', 'status':'completed', 'outcome':compact_outcome,'tokensAfter':31949}
        emit({'method':'item/completed','params':{'sessionId':sid,'item':item}})
        emit({'method':'item/completed','params':{'sessionId':sid,'item':item}})
    if method=='turn/start':
        sid=p['sessionId']; turn=p['commandId']
        if p['input'][0]['text']=='late': time.sleep(0.05)
        if p['input'][0]['text']=='refuse':
            time.sleep(0.05)
            emit({'id':q['id'],'error':{'code':-32030,'message':'No turn accepted','data':{'kind':'commandRejected'}}})
            continue
        if p['input'][0]['text'] in ('accepted-only','completed-before-reply'):
            actual='00000000-0000-7000-8000-000000000033'
            if p['input'][0]['text']=='completed-before-reply':
                emit({'method':'turn/completed','params':{'sessionId':sid,'turnId':actual,'terminal':'completed'}})
            emit({'id':q['id'],'result':{'commandId':turn,'status':'accepted','turnId':actual}})
            continue
        emit({'method':'turn/started','params':{'sessionId':sid,'turnId':turn,'commandId':turn}})
        emit({'id':q['id'],'result':{'commandId':turn,'status':'accepted','turnId':turn}})
        text=p['input'][0]['text']
        if text=='after':
            emit({'method':'item/completed','params':{'sessionId':sid,'item':{'itemId':turn+'-user','kind':'userMessage','commandId':turn}}})
        if text=='first':
            pending=(sid,turn,text)
            continue
        emit({'method':'item/completed','params':{'sessionId':sid,'turnId':turn,'item':{'itemId':turn+'-answer','kind':'agentMessage','status':'completed','text':text}}})
        emit({'method':'turn/completed','params':{'sessionId':sid,'turnId':turn,'terminal':'completed'}})
        continue
    if method=='finish':
        sid,turn,text=pending
        emit({'method':'turn/completed','params':{'sessionId':sid,'turnId':turn,'terminal':'completed'}})
    if method=='mcpServer/readInventory':
        result={'servers':[{'name':'notes','state':'connected','tools':['read']}]}
    if method=='goal/set': goal={'objective':p['objective'],'status':'active'}
    if method=='goal/pause': goal['status']='paused'
    if method=='goal/clear': goal=None
    if method=='child-start':
        sid=p['sessionId']
        emit({'method':'item/completed','params':{'sessionId':sid,'item':{'itemId':'spawn','kind':'toolCall','tool':'subagent_spawn','status':'completed','args':{},'visibleOutput':'{"subagent_id":"child"}'}}})
        emit({'method':'item/started','params':{'sessionId':sid,'item':{'itemId':'task-child','kind':'subagent','subagentId':'child','childSessionId':'child-session','status':'inProgress'}}})
    if method=='turn/interrupt':
        emit({'id':q['id'],'error':{'code':-32030,'message':'interrupt refused'}})
        continue
    if method=='turn/steer':
        sid,turn,text=pending
        emit({'method':'turn/completed','params':{'sessionId':sid,'turnId':turn,'terminal':'completed'}})
        emit({'id':q['id'],'error':{'code':-32030,'message':'already_terminal'}})
        continue
    if method=='child-done':
        emit({'method':'item/updated','params':{'sessionId':p['sessionId'],'item':{'itemId':'task-child','kind':'subagent','subagentId':'child','childSessionId':'child-session','status':'completed'}}})
        emit({'method':'item/completed','params':{'sessionId':p['sessionId'],'item':{'itemId':'child-result','kind':'subagentResult','subagentId':'child','resultStatus':'completed','text':'Done'}}})
    if method=='subagent/stop': assert p['subagentId']=='child'
    if method=='task/stop' and p['taskId']=='task-child': sys.exit(7)
    if method=='view/page':
        if p.get('direction')=='backward':
            result={'events':([] if goal is None else [{'method':'session/goalChanged','params':{'sessionId':p['sessionId'],'goal':goal}}]),'nextCursor':None}
        else:
            if child_pages: assert p.get('cursor')=='v18:child-session:10'
            child_pages+=1
            result={'events':([] if child_pages>1 else [{'method':'item/completed','params':{'viewCursor':'v18:child-session:10','item':{'itemId':'child-text','kind':'agentMessage','status':'completed','text':'Child finished'}}}]),'nextCursor':None}
    if method=='session/fork':
        result={'session':{'sessionId':'00000000-0000-7000-8000-000000000022'}}
    if method=='session/resume':
        emit({'method':'turn/started','params':{'sessionId':p['sessionId'],'turnId':'old','viewCursor':'v18:'+p['sessionId']+':9'}})
        emit({'method':'turn/started','params':{'sessionId':p['sessionId'],'turnId':'fresh','viewCursor':'v18:'+p['sessionId']+':11'}})
        result={'session':{'sessionId':p['sessionId']},'viewCursor':'v18:'+p['sessionId']+':10'}
    emit({'id':q['id'],'result':result})
"#;

/// Spawns the fake executable and returns its attached process and unread stdout.
pub(crate) async fn process() -> (HarnessProcess, Lines<tokio::process::ChildStdout>) {
    let child = Command::new("python3")
        .args(["-u", "-c", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .expect("spawn fake Muse");
    let (process, stdout, _) = HarnessProcess::attach(child, "fake Muse", None)
        .await
        .expect("attach fake pipes");
    (process, Lines::new(stdout))
}

/// Attaches a fake executable using F's launch result, bypassing only D2's refusing stub.
async fn fake() -> MuseSession {
    let (process, stdout) = process().await;
    let launched = launch::Launched {
        stdin: process.line_sender().unwrap(),
        process,
        stdout,
        gate: Gate::default(),
        next_id: 1,
        unread: Vec::new(),
        user_data_home: None,
    };
    let mut session =
        MuseSession::launched(launched, &SpawnSettings::new("/work/notes"), fresh_id());
    session.gate.set_session_id(&session.id.to_string());
    session
}

#[tokio::test]
async fn detached_replies_correlate_without_polling_the_session() {
    let mut session = fake().await;
    let first = session
        .request("first", json!({"value":1}), REQUEST_TIMEOUT)
        .unwrap();
    let second = session
        .request("second", json!({"value":2}), REQUEST_TIMEOUT)
        .unwrap();
    let (second, first) = tokio::join!(second, first);
    assert_eq!(first.unwrap()["value"], 1);
    assert_eq!(second.unwrap()["value"], 2);
    let inventory = session.request_mcp_status().unwrap().await.unwrap();
    assert_eq!(inventory[0].name, "notes");
    assert_eq!(inventory[0].tools[0].name, "read");
    session.stop().await.unwrap();
}

#[tokio::test]
async fn queued_messages_form_one_following_turn_with_one_result_each() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session.send_user_message("second").await.unwrap();
    session.send_user_message("third").await.unwrap();
    session
        .call("finish", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    let mut results = 0;
    while results < 2 {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert!(session.queued.is_empty());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn resume_suppresses_pre_cursor_frames_even_when_they_precede_the_reply() {
    let mut session = fake().await;
    session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/resume",
            json!({"sessionId":session.id.to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(session.turn.as_deref(), Some("fresh"));
    assert_eq!(session.translator.turn_id(), Some("fresh"));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn timeouts_forget_requests_and_process_death_wakes_detached_waiters() {
    let mut session = fake().await;
    assert!(matches!(
        session
            .call("silent", json!({}), Duration::from_millis(20))
            .await,
        Err(SessionError::Timeout(_))
    ));
    assert!(
        ensemblr_harness::lock(&session.waiting)
            .as_ref()
            .unwrap()
            .is_empty()
    );
    let pending = session
        .request("silent", json!({}), REQUEST_TIMEOUT)
        .unwrap();
    assert!(matches!(
        session.call("die", json!({}), REQUEST_TIMEOUT).await,
        Err(SessionError::Exited)
    ));
    assert!(matches!(pending.await, Err(SessionError::Exited)));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn goals_reject_budgets_before_writing_and_steer_refuses_an_ended_turn() {
    let mut session = fake().await;
    assert!(matches!(
        session
            .change_goal(ensemblr_harness::GoalChange::Set {
                objective: "Tidy notes".into(),
                token_budget: Some(100)
            })
            .await,
        Err(SessionError::Refused(_))
    ));
    assert!(matches!(
        session.steer("blue").await,
        Err(SessionError::Refused(_))
    ));
    assert_eq!(session.next_id, 1);
    session.stop().await.unwrap();
}
#[tokio::test]
async fn v4_start_ids_are_replaced_and_forks_keep_the_server_id() {
    let mut session = fake().await;
    let id = new_id(SessionStart::new_session().session_id());
    assert_eq!(id.uuid().get_version_num(), 7);
    session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/start",
            json!({"sessionId":id.to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(session.session_id(), id);
    session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/fork",
            json!({"sessionId":id.to_string(),"cutPoint":{"lastTurnId":"turn"}}),
        )
        .await
        .unwrap();
    assert_eq!(
        session.session_id().to_string(),
        "00000000-0000-7000-8000-000000000022"
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn death_mid_turn_emits_exactly_one_result() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    assert!(
        session
            .call("die", json!({}), REQUEST_TIMEOUT)
            .await
            .is_err()
    );
    let mut results = 0;
    while let Some(event) = session.next_event().await {
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert_eq!(results, 1);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn resumed_paused_goal_is_recovered_without_history_replay_and_set_replaces_it() {
    let mut session = fake().await;
    session
        .change_goal(ensemblr_harness::GoalChange::Set {
            objective: "First goal".into(),
            token_budget: None,
        })
        .await
        .unwrap();
    session
        .change_goal(ensemblr_harness::GoalChange::Pause)
        .await
        .unwrap();
    session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/resume",
            json!({"sessionId":session.id.to_string()}),
        )
        .await
        .unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if let Event::Goal(goal) = event {
            assert_eq!(goal.unwrap().status, ensemblr_harness::GoalStatus::Paused);
            break;
        }
        assert!(!matches!(event, Event::User(_)));
    }
    session
        .change_goal(ensemblr_harness::GoalChange::Set {
            objective: "Replacement".into(),
            token_budget: None,
        })
        .await
        .unwrap();
    let page = session
        .call(
            "view/page",
            json!({"sessionId":session.id.to_string(),"direction":"backward","limit":1000}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    assert_eq!(page["events"][0]["params"]["goal"]["status"], "active");
    session.stop().await.unwrap();
}

#[tokio::test]
async fn child_pages_keep_the_head_cursor_stop_by_task_id_and_end_once() {
    let mut session = fake().await;
    session
        .call(
            "child-start",
            json!({"sessionId":session.id.to_string()}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(
            event,
            Event::Background(ensemblr_harness::Background::Started(_))
        ) {
            break;
        }
    }
    session.stop_background("task-child").await.unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Assistant(_)) {
            break;
        }
    }
    session
        .call(
            "child-done",
            json!({"sessionId":session.id.to_string()}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(
            event,
            Event::Background(ensemblr_harness::Background::Ended(_))
        ) {
            break;
        }
    }
    assert_eq!(session.children.deadline(), None);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn cancelling_a_queued_turn_poll_keeps_its_refusal_and_allows_the_next_turn() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session.send_user_message("refuse").await.unwrap();
    session
        .call("finish", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    loop {
        if matches!(session.next_event().await, Some(Event::Result(_))) {
            break;
        }
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(10), session.next_event())
            .await
            .is_err()
    );
    assert!(session.turn_reply.is_some());
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Result(_)) {
            break;
        }
    }
    session.send_user_message("next").await.unwrap();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Result(_)) {
            break;
        }
    }
    session.stop().await.unwrap();
}

#[tokio::test]
async fn resumed_session_without_a_historical_goal_emits_no_goal() {
    let mut session = fake().await;
    session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/resume",
            json!({"sessionId":session.id.to_string()}),
        )
        .await
        .unwrap();
    loop {
        match tokio::time::timeout(Duration::from_millis(100), session.next_event()).await {
            Err(_) => break,
            Ok(event) => assert!(!matches!(event, Some(Event::Goal(_)))),
        }
    }
    assert!(!session.goal_scanning);
    assert!(session.goal_reply.is_none());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_turn_accepted_after_timeout_still_has_exactly_one_result() {
    let mut session = fake().await;
    tokio::time::pause();
    let mut sending = Box::pin(session.send_user_message("late"));
    tokio::select! { biased; result = &mut sending => panic!("unexpected early result: {result:?}"), () = tokio::task::yield_now() => {} }
    tokio::time::advance(Duration::from_secs(31)).await;
    assert!(matches!(sending.await, Err(SessionError::Timeout(_))));
    tokio::time::resume();
    let mut results = 0;
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Result(_)) {
            results += 1;
            break;
        }
    }
    session.stop().await.unwrap();
    while let Some(event) = session.next_event().await {
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert_eq!(results, 1);
}

#[test]
fn structured_missing_session_is_recognised() {
    let error = StartError::Handshake(SessionError::Refused(
        json!({"message":"session example was not found","data":{"kind":"sessionNotFound"}})
            .to_string(),
    ));
    assert!(session_not_found(&error));
    assert!(!session_not_found(&StartError::NotLoggedIn));
}

#[tokio::test]
async fn rejected_steer_after_completion_does_not_make_a_second_result() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    assert!(matches!(
        session.steer("too late").await,
        Err(SessionError::Refused(_))
    ));
    session.stop().await.unwrap();
    let mut results = 0;
    while let Some(event) = session.next_event().await {
        assert!(!matches!(event, Event::Failure(_)));
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert_eq!(results, 1);
}

#[tokio::test]
async fn accepted_start_ids_register_without_notifications_but_late_replies_do_not_reopen() {
    let mut session = fake().await;
    session.send_user_message("accepted-only").await.unwrap();
    assert_eq!(
        session.turn.as_deref(),
        Some("00000000-0000-7000-8000-000000000033")
    );
    session.turn = None;
    session
        .send_user_message("completed-before-reply")
        .await
        .unwrap();
    assert!(session.turn.is_none());
    session.begin_queued_turn("accepted-only");
    let _ = tokio::time::timeout(Duration::from_millis(100), session.next_event()).await;
    assert_eq!(
        session.turn.as_deref(),
        Some("00000000-0000-7000-8000-000000000033")
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_terminal_child_identity_cannot_be_revived_by_late_running_updates() {
    let mut session = fake().await;
    let child = "00000000-0000-7000-8000-000000000044";
    let frame = |control: &str| {
        json!({"method":"item/updated", "params":{
        "item":{"kind":"subagent", "subagentId":"worker", "status":"inProgress",
            "controlStatus":control, "childSessionId":child}}})
    };
    session.receive(frame("running")).unwrap();
    assert!(!session.closed_children.contains(child));
    session.receive(frame("resultReady")).unwrap();
    assert!(session.closed_children.contains(child));
    session.receive(frame("running")).unwrap();
    assert!(session.closed_children.contains(child));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn resumed_sessions_refuse_an_unapplied_approval_mode() {
    let mut session = fake().await;
    let id = fresh_id();
    let error = session
        .open_session(
            &SpawnSettings::new("/work/notes"),
            "session/resume",
            json!({"sessionId":id.to_string(), "config":{"fakeApprovalMode":"default"}}),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, StartError::Handshake(SessionError::Refused(message)) if message.contains("approval mode"))
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn manual_compaction_settles_once_and_preserves_the_next_branch_point() {
    let mut session = fake().await;
    session.translator.set_previous_turn(Some("previous".into()));
    session.send_user_message("/compact\n<daemon>context</daemon>").await.unwrap();
    session.stop().await.unwrap();
    let mut results = 0;
    let mut kept = 0;
    while let Some(event) = session.next_event().await {
        if matches!(event, Event::Result(_)) { results += 1; }
        if let Event::User(ref user) = event {
            if user.is_replay() && user.was_kept() {
                assert_eq!(user.branch_point(), Some("previous"));
                kept += 1;
            }
        }
    }
    assert_eq!(results, 1);
    assert_eq!(kept, 1);
    assert!(session.turn.is_none());
}

#[tokio::test]
async fn compact_outcomes_and_refusals_do_not_leave_pending_work() {
    for outcome in ["compacted", "failed", "cancelled", "noop", "refuse", "die"] {
        let mut session = fake().await;
        session.call("compact-outcome", json!({"outcome":outcome}), REQUEST_TIMEOUT).await.unwrap();
        let sent = session.send_user_message("/compact").await;
        if matches!(outcome, "refuse" | "die") { assert!(sent.is_err()); }
        else { assert!(sent.is_ok()); }
        session.stop().await.unwrap();
        let mut results = 0;
        while let Some(event) = session.next_event().await {
            if matches!(event, Event::Result(_)) { results += 1; }
        }
        assert_eq!(results, u32::from(!matches!(outcome, "refuse" | "die")), "{outcome}");
        assert!(session.compact.is_none());
    }
}

#[tokio::test]
async fn compact_is_refused_as_steer_and_stays_separate_in_the_busy_queue() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    assert!(matches!(session.steer("/compact\ncontext").await, Err(SessionError::Refused(_))));
    session.send_user_message("/compact\ncontext").await.unwrap();
    session.send_user_message("after").await.unwrap();
    session.call("finish", json!({}), REQUEST_TIMEOUT).await.unwrap();
    let mut results = 0;
    while results < 3 {
        let event = tokio::time::timeout(Duration::from_secs(5),session.next_event()).await.unwrap().unwrap();
        if matches!(event, Event::Result(_)) { results += 1; }
    }
    assert!(session.compact.is_none());
    assert!(session.queued.is_empty());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn accepted_compaction_settles_on_process_death_once() {
    let mut session = fake().await;
    session.call("compact-outcome", json!({"outcome":"hold"}), REQUEST_TIMEOUT).await.unwrap();
    session.send_user_message("/compact").await.unwrap();
    session.send_user_message("after").await.unwrap();
    session.stop().await.unwrap();
    let mut results = 0;
    while let Some(event) = session.next_event().await { if matches!(event, Event::Result(_)) { results += 1; } }
    assert_eq!(results,1);
    assert!(session.compact.is_none());
}


#[tokio::test]
async fn queued_compact_acceptance_survives_cancelled_event_polls() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session.call("compact-outcome",json!({"outcome":"late"}),REQUEST_TIMEOUT).await.unwrap();
    session.send_user_message("/compact").await.unwrap();
    session.call("finish",json!({}),REQUEST_TIMEOUT).await.unwrap();
    while !matches!(session.next_event().await, Some(Event::Result(_))) {}
    assert!(tokio::time::timeout(Duration::from_millis(10),session.next_event()).await.is_err());
    let mut results = 0;
    while results < 1 { if matches!(tokio::time::timeout(Duration::from_secs(5),session.next_event()).await.unwrap(),Some(Event::Result(_))) { results += 1; } }
    assert!(session.compact.is_none());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn automatic_compaction_does_not_settle_the_model_turn() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    let turn = session.turn.clone();
    session.receive(json!({"method":"item/completed","params":{"item":{"itemId":"auto","kind":"compaction","trigger":"automatic","outcome":"compacted"}}})).unwrap();
    assert_eq!(session.turn, turn);
    assert!(!session.ready.iter().any(|event| matches!(event, Event::Result(_))));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn the_prompt_after_manual_compaction_keeps_the_previous_model_branch_point() {
    let mut session = fake().await;
    session.translator.set_previous_turn(Some("previous".into()));
    session.send_user_message("/compact").await.unwrap();
    while !matches!(session.next_event().await, Some(Event::Result(_))) {}
    session.send_user_message("after").await.unwrap();
    let mut kept = false;
    loop {
        let event = session.next_event().await.unwrap();
        if let Event::User(user) = &event { if user.is_replay() { assert_eq!(user.branch_point(),Some("previous")); assert!(user.was_kept()); kept = true; } }
        if matches!(event,Event::Result(_)) { break; }
    }
    assert!(kept);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_refused_queued_compact_replays_as_untaken() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session.call("compact-outcome",json!({"outcome":"refuse"}),REQUEST_TIMEOUT).await.unwrap();
    session.send_user_message("/compact").await.unwrap();
    session.call("finish",json!({}),REQUEST_TIMEOUT).await.unwrap();
    let mut results = 0;
    let mut untaken = false;
    while results < 2 {
        match session.next_event().await.unwrap() {
            Event::User(user) if user.is_replay() && user.message.content.iter().any(|block| matches!(block, ensemblr_harness::ContentBlock::Text{text,..} if text=="/compact")) => { assert!(!user.was_kept()); untaken = true; }
            Event::Result(_) => results += 1,
            _ => {}
        }
    }
    assert!(untaken);
    session.stop().await.unwrap();
}
