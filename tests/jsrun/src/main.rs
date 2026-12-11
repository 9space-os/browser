// SPDX-License-Identifier: MIT
//! jsrun: SpiderMonkey alone, without Servo: runs each JavaScript file named in
//! the arguments in one global with `print(s)` and `console.log(s)` (a line on
//! standard output).  The exit status is "" if every file ran without an
//! uncaught exception, else the files that threw.  For the browser's tests of
//! the JIT and WebAssembly on machines without Servo (arm64, riscv64): `jsrun
//! tests/pages/wasm.js`.

use std::ffi::CStr;
use std::ptr;
use std::ptr::NonNull;

use mozjs::context::{JSContext, RawJSContext};
use mozjs::jsapi::{CallArgs, OnNewGlobalHookOption, Value};
use mozjs::jsval::UndefinedValue;
use mozjs::realm::AutoRealm;
use mozjs::rooted;
use mozjs::rust::wrappers2::{EncodeStringToUTF8, JS_DefineFunction, JS_NewGlobalObject};
use mozjs::rust::{
    evaluate_script, CompileOptionsWrapper, JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS,
};

/// print(s): s as a string and a newline on standard output
unsafe extern "C" fn print(context: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut context = JSContext::from_ptr(NonNull::new(context).unwrap());
    let args = CallArgs::from_vp(vp, argc);
    let arg = mozjs::rust::Handle::from_raw(args.get(0));
    let js = mozjs::rust::ToString(&mut context, arg);
    if js.is_null() {
        return false;
    }
    rooted!(&in(context) let s = js);
    unsafe extern "C" fn out(message: *const core::ffi::c_char) {
        println!("{}", CStr::from_ptr(message).to_string_lossy());
    }
    EncodeStringToUTF8(&mut context, s.handle().into(), out);
    args.rval().set(UndefinedValue());
    true
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: jsrun file.js...");
        std::process::exit(2);
    }
    let engine = JSEngine::init().expect("jsrun: the JS engine did not start");
    let mut runtime = Runtime::new(engine.handle());
    let context = runtime.cx();
    let options = RealmOptions::default();
    let mut failed = Vec::new();
    unsafe {
        rooted!(&in(context) let global = JS_NewGlobalObject(
            context,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        ));
        let mut realm = AutoRealm::new_from_handle(context, global.handle());
        let (global, context) = realm.global_and_reborrow();
        assert!(!JS_DefineFunction(context, global, c"print".as_ptr(), Some(print), 1, 0).is_null());
        let prelude = "var console = { log: print };";
        rooted!(&in(context) let mut rval = UndefinedValue());
        let opts = CompileOptionsWrapper::new(&context, c"prelude".to_owned(), 1);
        assert!(evaluate_script(context, global, prelude, rval.handle_mut(), opts).is_ok());
        for f in &files {
            let src = match std::fs::read_to_string(f) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("jsrun: {}: {}", f, e);
                    failed.push(f.clone());
                    continue;
                }
            };
            let name = std::ffi::CString::new(f.as_str()).unwrap();
            let opts = CompileOptionsWrapper::new(&context, name, 1);
            if evaluate_script(context, global, &src, rval.handle_mut(), opts).is_err() {
                eprintln!("jsrun: {}: an uncaught exception", f);
                failed.push(f.clone());
            }
        }
    }
    if !failed.is_empty() {
        eprintln!("jsrun: failed: {}", failed.join(" "));
        std::process::exit(1);
    }
}
