//! Touch ID, or the Mac password, through LocalAuthentication.

use std::sync::Mutex;

use block::ConcreteBlock;
use cocoa::{
    base::{BOOL, YES, id, nil},
    foundation::NSString,
};
use futures::channel::oneshot;
use objc::{class, msg_send, rc::StrongPtr, sel, sel_impl};

/// LAPolicyDeviceOwnerAuthentication: Touch ID, or the Mac password when Touch ID is absent.
const DEVICE_OWNER_AUTHENTICATION: i64 = 2;
pub(super) async fn confirm_card_use() -> Result<(), String> {
    confirm(
        "Fill a saved card in Sid.",
        "Touch ID or a Mac password is needed to fill a saved card, and this Mac has neither set up.",
        "Card autofill was cancelled.",
    )
    .await
}

pub(super) async fn confirm_password_access(reason: &str) -> Result<(), String> {
    confirm(
        reason,
        "Touch ID or a Mac password is needed to see saved passwords, and this Mac has neither set up.",
        "Cancelled: saved passwords stay hidden.",
    )
    .await
}

pub(super) async fn confirm_unlock() -> Result<(), String> {
    confirm(
        "unlock a private window",
        "Touch ID or a Mac password is needed to unlock a private window, and this Mac has neither set up.",
        "The private window stays locked.",
    )
    .await
}

pub(super) async fn confirm_device_approval() -> Result<(), String> {
    confirm(
        "let a new device into your Sid account",
        "Touch ID or a Mac password is needed to let a new device into your Sid account, and this Mac has neither set up.",
        "The new device was not let in.",
    )
    .await
}

pub(super) async fn confirm_account_deletion() -> Result<(), String> {
    confirm(
        "delete your Sid account",
        "Touch ID or a Mac password is needed to delete your Sid account, and this Mac has neither set up.",
        "The account was not deleted.",
    )
    .await
}

/// Asks for Touch ID or the Mac password, giving `reason`.
async fn confirm(reason: &str, unusable: &str, cancelled: &'static str) -> Result<(), String> {
    let (sender, receiver) = oneshot::channel::<Result<(), String>>();
    // SAFETY: LocalAuthentication is called on the main thread, where the window is. The reply
    // block is copied to the heap and keeps the context alive until the system answers.
    unsafe {
        let context = StrongPtr::new(msg_send![class!(LAContext), new]);
        let mut error: id = nil;
        let usable: BOOL =
            msg_send![*context, canEvaluatePolicy: DEVICE_OWNER_AUTHENTICATION error: &mut error];
        if usable != YES {
            return Err(unusable.into());
        }
        let reason: id = msg_send![NSString::alloc(nil).init_str(reason), autorelease];
        let sender = Mutex::new(Some(sender));
        let keep_alive = context.clone();
        let reply = ConcreteBlock::new(move |success: BOOL, _error: id| {
            let _keep_alive = &keep_alive;
            let result = if success == YES {
                Ok(())
            } else {
                Err(cancelled.to_owned())
            };
            if let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) {
                let _ = sender.send(result);
            }
        })
        .copy();
        let _: () = msg_send![
            *context,
            evaluatePolicy: DEVICE_OWNER_AUTHENTICATION
            localizedReason: reason
            reply: &*reply
        ];
    }
    receiver.await.unwrap_or_else(|_| Err(cancelled.to_owned()))
}
