//! Android's native library (`scripts/build-android.sh`): one JNI call for Mossgrid's app module
//! (`expo.modules.gameengine.GameEngineNative.call`), the same JSON call as everywhere. A panic comes
//! back as an `{"error": …}`, never a crash.

use jni::JNIEnv;
use jni::objects::{JObject, JString};
use jni::sys::jstring;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// One call: a JSON request in, a JSON answer out.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_gameengine_GameEngineNative_call<'a>(
    mut env: JNIEnv<'a>,
    _this: JObject<'a>,
    request: JString<'a>,
) -> jstring {
    let request: String = env.get_string(&request).map(Into::into).unwrap_or_default();
    let answer = catch_unwind(AssertUnwindSafe(|| crate::call(&request)))
        .unwrap_or_else(|_| r#"{"error":"the engine failed on this request"}"#.to_string());
    env.new_string(answer)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
