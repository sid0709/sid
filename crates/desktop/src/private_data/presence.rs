//! Touch ID, or the Mac password, before a saved card is filled. The card's details are read
//! only after this passes. Other platforms have no prompt here yet, so the fill goes ahead.

/// Asks for Touch ID or the Mac password.
#[cfg(target_os = "macos")]
pub(crate) async fn confirm_card_use() -> Result<(), String> {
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
    const CANCELLED: &str = "Card autofill was cancelled.";

    let (sender, receiver) = oneshot::channel::<Result<(), String>>();
    // SAFETY: LocalAuthentication is called on the main thread, where the window is. The reply
    // block is copied to the heap and keeps the context alive until the system answers.
    unsafe {
        let context = StrongPtr::new(msg_send![class!(LAContext), new]);
        let mut error: id = nil;
        let usable: BOOL = msg_send![*context, canEvaluatePolicy: DEVICE_OWNER_AUTHENTICATION error: &mut error];
        if usable != YES {
            return Err(
                "Touch ID or a Mac password is needed to fill a saved card, and this Mac has neither set up."
                    .into(),
            );
        }
        let reason: id = msg_send![
            NSString::alloc(nil).init_str("Fill a saved card in Sid."),
            autorelease
        ];
        let sender = Mutex::new(Some(sender));
        let keep_alive = context.clone();
        let reply = ConcreteBlock::new(move |success: BOOL, _error: id| {
            let _keep_alive = &keep_alive;
            let result = if success == YES {
                Ok(())
            } else {
                Err(CANCELLED.to_owned())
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
    receiver
        .await
        .unwrap_or_else(|_| Err(CANCELLED.to_owned()))
}

/// No biometric prompt on this platform yet.
#[cfg(not(target_os = "macos"))]
pub(crate) async fn confirm_card_use() -> Result<(), String> {
    Ok(())
}
