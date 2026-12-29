//! macOS system notifications through `UNUserNotificationCenter`. The
//! center belongs to this channel's app bundle. It uses macOS's default
//! notification sound only when the user's notification preference asks.
//! Its delegate multiplexes Ensemblr responses with gpui-component's
//! existing response handler, and adds sound to foreground presentation
//! only when the notification's content asks for it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::oneshot;

use super::{Notice, Opens, opens_from_tag, opens_tag, private_text};
use crate::app::window::APP_ID;
use crate::runtime::Io;

/// Tags for lifecycle notifications, which open nothing, need only be unique
/// for this process.
static NEXT_NOTICE: AtomicU64 = AtomicU64::new(1);

/// Plain notification data before it crosses into `UserNotifications`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prepared {
    tag: String,
    title: String,
    body: String,
    sound: bool,
}

impl Prepared {
    fn of(notice: &Notice, sound: bool) -> Self {
        let tag = notice.opens.map_or_else(
            || {
                format!(
                    "ensemblr-notice-{}",
                    NEXT_NOTICE.fetch_add(1, Ordering::Relaxed)
                )
            },
            opens_tag,
        );
        let (title, body) = private_text(notice);
        Self {
            tag,
            title: title.to_owned(),
            body: body.to_owned(),
            sound,
        }
    }
}

/// The native notifier. Outside the channel's real app bundle it remains
/// inert, because `UserNotifications` aborts a process with no bundle proxy.
pub(in crate::app) struct Notifier {
    center: Option<Retained<UNUserNotificationCenter>>,
    /// `UNUserNotificationCenter.delegate` is weak.
    _delegate: Option<Retained<ResponseDelegate>>,
}

impl Notifier {
    /// Starts the notifier. `Some` clicks open the exact Workspace and
    /// Session; `None` clicks reopen the Main window.
    pub(in crate::app) fn start(
        _io: &Io,
        _cx: &mut gpui::App,
    ) -> (Self, UnboundedReceiver<Option<Opens>>) {
        let (clicks, clicked) = mpsc::unbounded_channel();
        let center = ensemblr_desktop::login::main_app::from_bundle(APP_ID)
            .then(UNUserNotificationCenter::currentNotificationCenter);
        let delegate = center.as_ref().map(|center| {
            request_authorization(center);
            let delegate = ResponseDelegate::new(center.delegate(), clicks);
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            delegate
        });
        (
            Self {
                center,
                _delegate: delegate,
            },
            clicked,
        )
    }

    /// Raises `notice`; the future is ready once `UserNotifications` accepts
    /// or refuses its request.
    pub(in crate::app) fn post(&self, notice: Notice) -> impl Future<Output = ()> + use<> {
        self.post_with(notice, false)
    }

    /// Raises `notice`, with macOS's default notification sound when asked.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the cfg-selected macOS and Linux notifiers share one call site"
    )]
    pub(in crate::app) fn post_with(
        &self,
        notice: Notice,
        sound: bool,
    ) -> impl Future<Output = ()> + use<> {
        let prepared = Prepared::of(&notice, sound);
        let (accepted, waited) = oneshot::channel();
        if let Some(center) = self.center.as_ref() {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&prepared.title));
            content.setBody(&NSString::from_str(&prepared.body));
            let sound = prepared.sound.then(UNNotificationSound::defaultSound);
            content.setSound(sound.as_deref());
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &NSString::from_str(&prepared.tag),
                &content,
                None,
            );
            let accepted = Arc::new(Mutex::new(Some(accepted)));
            let completion = RcBlock::new(move |error: *mut NSError| {
                if let Some(error) = error_description(error) {
                    tracing::warn!(%error, "couldn't raise a notification");
                }
                if let Ok(mut accepted) = accepted.lock()
                    && let Some(accepted) = accepted.take()
                {
                    let _waited = accepted.send(());
                }
            });
            center.addNotificationRequest_withCompletionHandler(&request, Some(&completion));
        } else {
            let _unused = accepted.send(());
        }
        async move {
            let _gone = waited.await;
        }
    }
}

/// Keeps gpui-component's delegate in the response chain while adding the
/// app's own opaque tags and requested foreground sound.
struct ResponseDelegateIvars {
    previous: Option<Retained<ProtocolObject<dyn UNUserNotificationCenterDelegate>>>,
    clicks: UnboundedSender<Option<Opens>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and
    // `ResponseDelegate` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[ivars = ResponseDelegateIvars]
    struct ResponseDelegate;

    unsafe impl NSObjectProtocol for ResponseDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for ResponseDelegate {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive_notification_response(
            &self,
            center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion_handler: &block2::DynBlock<dyn Fn()>,
        ) {
            let tag = response.notification().request().identifier().to_string();
            let ours = opens_from_tag(&tag)
                .map(Some)
                .or_else(|| tag.starts_with("ensemblr-notice-").then_some(None));
            if let Some(opens) = ours {
                let _received = self.ivars().clicks.send(opens);
                completion_handler.call(());
            } else if let Some(previous) = self.ivars().previous.as_ref() {
                previous
                    .userNotificationCenter_didReceiveNotificationResponse_withCompletionHandler(
                        center,
                        response,
                        completion_handler,
                    );
            } else {
                completion_handler.call(());
            }
        }

        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present_notification(
            &self,
            _center: &UNUserNotificationCenter,
            notification: &UNNotification,
            completion_handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let sound = notification.request().content().sound().is_some();
            completion_handler.call((presentation_options(sound),));
        }
    }
);

impl ResponseDelegate {
    #[expect(
        unsafe_code,
        reason = "NSObject's designated initializer is an Objective-C message"
    )]
    fn new(
        previous: Option<Retained<ProtocolObject<dyn UNUserNotificationCenterDelegate>>>,
        clicks: UnboundedSender<Option<Opens>>,
    ) -> Retained<Self> {
        let this = Self::alloc().set_ivars(ResponseDelegateIvars { previous, clicks });
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

fn presentation_options(sound: bool) -> UNNotificationPresentationOptions {
    let visible =
        UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List;
    if sound {
        visible | UNNotificationPresentationOptions::Sound
    } else {
        visible
    }
}

fn request_authorization(center: &UNUserNotificationCenter) {
    let completion = RcBlock::new(|granted: Bool, error: *mut NSError| {
        if let Some(error) = error_description(error) {
            tracing::warn!(%error, "notification permission couldn't be requested");
        } else if !granted.as_bool() {
            tracing::info!("system notifications aren't allowed");
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &completion,
    );
}

/// A callback's borrowed `NSError`, copied into plain text while it is alive.
#[expect(
    unsafe_code,
    reason = "UserNotifications passes a nullable NSError valid for the callback"
)]
fn error_description(error: *mut NSError) -> Option<String> {
    // SAFETY: UserNotifications owns a non-null error for the duration of
    // the callback; the description is copied before the callback returns.
    unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::{SessionId, WorkspaceId};

    use objc2_user_notifications::UNNotificationPresentationOptions;

    use super::{Prepared, presentation_options};
    use crate::app::notify::{Notice, Opens};
    use crate::strings::tray::APP_NAME;

    #[test]
    fn a_native_notification_is_private_and_keeps_the_sound_choice() {
        let prepared = Prepared::of(
            &Notice {
                summary: "private task name".to_owned(),
                body: "private repository name".to_owned(),
                opens: Some(Opens::Workspace {
                    workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
                    session: Some(SessionId::from_uuid(uuid::Uuid::from_u128(2))),
                }),
            },
            true,
        );

        assert_eq!(prepared.title, APP_NAME);
        assert_eq!(prepared.body, "An agent has an update.");
        assert!(prepared.sound);
        assert!(!prepared.tag.contains("private"));
        assert!(presentation_options(true).contains(UNNotificationPresentationOptions::Sound));
        assert!(!presentation_options(false).contains(UNNotificationPresentationOptions::Sound));
    }
}
