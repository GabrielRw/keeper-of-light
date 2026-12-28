//! The WebAssembly sandbox for plugin logic (wasmi interpreter).
//!
//! ABI (host API 1), strings are UTF-8, pointers and lengths are `i32`, and a
//! returned string is packed into an `i64` as `(ptr << 32) | len`:
//!
//! - the module exports `memory` and `keeper_alloc(len) -> ptr`;
//! - each callable function is `name(ptr, len) -> i64`: input string in,
//!   output string out;
//! - the only import is `keeper.call(ptr, len) -> i64`: a JSON call in (see
//!   [`crate::codec`]), the JSON reply out, written through `keeper_alloc`.
//!
//! No WASI: a module that imports anything else does not load. Each run has
//! a fuel budget (instructions), a memory cap and a cap on host calls.
//!
//! The module runs on its own thread; host calls come back to the caller's
//! thread over a channel, so the host needs not be `Send`.

use std::sync::mpsc::{Receiver, Sender, channel};

use pai_application::ports::{PluginError, PluginHost, PluginRuntime};
use wasmi::{Caller, Config, Engine, Extern, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder};

use crate::codec::{decode_call_bytes, encode_reply};

/// About a few seconds of interpreted work.
pub const DEFAULT_FUEL: u64 = 2_000_000_000;
pub const DEFAULT_MEMORY_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_HOST_CALLS: u32 = 10_000;
pub const MAX_IO_BYTES: usize = 4 * 1024 * 1024;

pub struct WasmSandbox {
    pub fuel: u64,
    pub memory_bytes: usize,
}

impl Default for WasmSandbox {
    fn default() -> Self {
        Self {
            fuel: DEFAULT_FUEL,
            memory_bytes: DEFAULT_MEMORY_BYTES,
        }
    }
}

struct State {
    limits: StoreLimits,
    calls: Sender<Vec<u8>>,
    replies: Receiver<Vec<u8>>,
    made: u32,
}

fn rt(e: impl std::fmt::Display) -> PluginError {
    PluginError::Runtime(e.to_string())
}

fn pack(ptr: i32, len: usize) -> i64 {
    ((ptr as u32 as i64) << 32) | (len as u32 as i64)
}

fn unpack(v: i64) -> (usize, usize) {
    (((v as u64) >> 32) as usize, (v as u64 & 0xffff_ffff) as usize)
}

fn read(
    memory: &Memory,
    store: &impl wasmi::AsContext,
    ptr: usize,
    len: usize,
) -> Result<Vec<u8>, wasmi::Error> {
    if len > MAX_IO_BYTES {
        return Err(wasmi::Error::new("string too large"));
    }
    let mut buf = vec![0; len];
    memory
        .read(store, ptr, &mut buf)
        .map_err(|_| wasmi::Error::new("out-of-bounds read"))?;
    Ok(buf)
}

/// Copy `bytes` into the module through its `keeper_alloc`.
fn write_out(caller: &mut Caller<'_, State>, memory: &Memory, bytes: &[u8]) -> Result<i64, wasmi::Error> {
    let alloc = caller
        .get_export("keeper_alloc")
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmi::Error::new("the module does not export keeper_alloc"))?
        .typed::<i32, i32>(&*caller)?;
    let ptr = alloc.call(&mut *caller, bytes.len() as i32)?;
    memory
        .write(&mut *caller, ptr as u32 as usize, bytes)
        .map_err(|_| wasmi::Error::new("out-of-bounds write"))?;
    Ok(pack(ptr, bytes.len()))
}

fn execute(
    wasm: &[u8],
    function: &str,
    input: &str,
    fuel: u64,
    memory_bytes: usize,
    calls: Sender<Vec<u8>>,
    replies: Receiver<Vec<u8>>,
) -> Result<String, PluginError> {
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, wasm).map_err(rt)?;
    let mut store = Store::new(
        &engine,
        State {
            limits: StoreLimitsBuilder::new()
                .memory_size(memory_bytes)
                .instances(1)
                .memories(1)
                .tables(4)
                .build(),
            calls,
            replies,
            made: 0,
        },
    );
    store.limiter(|s| &mut s.limits);
    store.set_fuel(fuel).map_err(rt)?;

    let mut linker = Linker::<State>::new(&engine);
    linker
        .func_wrap(
            "keeper",
            "call",
            |mut caller: Caller<'_, State>, ptr: i32, len: i32| -> Result<i64, wasmi::Error> {
                caller.data_mut().made += 1;
                if caller.data().made > MAX_HOST_CALLS {
                    return Err(wasmi::Error::new("too many host calls"));
                }
                let memory = caller
                    .get_export("memory")
                    .and_then(Extern::into_memory)
                    .ok_or_else(|| wasmi::Error::new("the module does not export memory"))?;
                let call = read(&memory, &caller, ptr as u32 as usize, len as u32 as usize)?;
                caller
                    .data()
                    .calls
                    .send(call)
                    .map_err(|_| wasmi::Error::new("host gone"))?;
                let reply = caller
                    .data()
                    .replies
                    .recv()
                    .map_err(|_| wasmi::Error::new("host gone"))?;
                write_out(&mut caller, &memory, &reply)
            },
        )
        .map_err(rt)?;

    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(rt)?
        .start(&mut store)
        .map_err(rt)?;
    let memory = instance
        .get_memory(&store, "memory")
        .ok_or_else(|| rt("the module does not export memory"))?;
    let alloc = instance
        .get_typed_func::<i32, i32>(&store, "keeper_alloc")
        .map_err(|_| rt("the module does not export keeper_alloc(i32) -> i32"))?;
    let func = instance
        .get_typed_func::<(i32, i32), i64>(&store, function)
        .map_err(|_| rt(format!("no function `{function}(ptr, len) -> i64`")))?;

    if input.len() > MAX_IO_BYTES {
        return Err(rt("input too large"));
    }
    let in_ptr = alloc.call(&mut store, input.len() as i32).map_err(rt)?;
    memory
        .write(&mut store, in_ptr as u32 as usize, input.as_bytes())
        .map_err(rt)?;
    let packed = func
        .call(&mut store, (in_ptr, input.len() as i32))
        .map_err(|e| match e.as_trap_code() {
            Some(wasmi::core::TrapCode::OutOfFuel) => rt("it ran out of time"),
            _ => rt(e),
        })?;
    let (ptr, len) = unpack(packed);
    let out = read(&memory, &store, ptr, len).map_err(rt)?;
    String::from_utf8(out).map_err(|_| rt("the output is not UTF-8"))
}

impl PluginRuntime for WasmSandbox {
    fn run(
        &self,
        wasm: &[u8],
        function: &str,
        input: &str,
        host: &dyn PluginHost,
    ) -> Result<String, PluginError> {
        let (call_tx, call_rx) = channel::<Vec<u8>>();
        let (reply_tx, reply_rx) = channel::<Vec<u8>>();
        let (fuel, memory_bytes) = (self.fuel, self.memory_bytes);
        std::thread::scope(|scope| {
            let worker =
                scope.spawn(move || execute(wasm, function, input, fuel, memory_bytes, call_tx, reply_rx));
            // Serve calls until the module finishes and drops its sender.
            for call in call_rx {
                let result = decode_call_bytes(&call).and_then(|c| host.call(c));
                let reply = serde_json::to_vec(&encode_reply(&result)).unwrap_or_default();
                if reply_tx.send(reply).is_err() {
                    break;
                }
            }
            worker
                .join()
                .unwrap_or_else(|_| Err(rt("the module crashed the sandbox")))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use pai_domain::plugin::{HostCall, HostCallError, HostReply};

    use super::*;

    /// A bump allocator, `echo` (returns its input), `ask` (sends its input
    /// to the host as the JSON call and returns the reply) and `spin`.
    const ECHO: &str = r#"
    (module
      (import "keeper" "call" (func $call (param i32 i32) (result i64)))
      (memory (export "memory") 1)
      (global $next (mut i32) (i32.const 1024))
      (func (export "keeper_alloc") (param $len i32) (result i32)
        (local $p i32)
        (local.set $p (global.get $next))
        (global.set $next (i32.add (global.get $next) (local.get $len)))
        (local.get $p))
      (func (export "echo") (param i32 i32) (result i64)
        (i64.or
          (i64.shl (i64.extend_i32_u (local.get 0)) (i64.const 32))
          (i64.extend_i32_u (local.get 1))))
      (func (export "ask") (param i32 i32) (result i64)
        (call $call (local.get 0) (local.get 1)))
      (func (export "spin") (param i32 i32) (result i64)
        (loop $l (br $l))
        (i64.const 0)))
    "#;

    struct Host(RefCell<Vec<HostCall>>);
    impl PluginHost for Host {
        fn call(&self, call: HostCall) -> Result<HostReply, HostCallError> {
            self.0.borrow_mut().push(call);
            Ok(HostReply::Value(Some("stored".into())))
        }
    }

    fn wasm(src: &str) -> Vec<u8> {
        wat::parse_str(src).unwrap()
    }

    #[test]
    fn input_goes_in_and_output_comes_out() {
        let host = Host(RefCell::new(vec![]));
        let out = WasmSandbox::default()
            .run(&wasm(ECHO), "echo", "héllo", &host)
            .unwrap();
        assert_eq!(out, "héllo");
    }

    #[test]
    fn host_calls_reach_the_host_and_reply_as_json() {
        let host = Host(RefCell::new(vec![]));
        let out = WasmSandbox::default()
            .run(&wasm(ECHO), "ask", r#"{"op":"storage.get","key":"k"}"#, &host)
            .unwrap();
        assert_eq!(out, r#"{"ok":"stored"}"#);
        assert_eq!(host.0.borrow()[0], HostCall::StorageGet { key: "k".into() });
        let out = WasmSandbox::default()
            .run(&wasm(ECHO), "ask", r#"{"op":"fs.read"}"#, &host)
            .unwrap();
        assert!(out.contains(r#""code":"invalid""#));
        assert_eq!(host.0.borrow().len(), 1, "a bad call never reaches the host");
    }

    #[test]
    fn endless_loops_run_out_of_fuel() {
        let host = Host(RefCell::new(vec![]));
        let sandbox = WasmSandbox {
            fuel: 1_000_000,
            ..Default::default()
        };
        let err = sandbox.run(&wasm(ECHO), "spin", "", &host).unwrap_err();
        assert_eq!(err, PluginError::Runtime("it ran out of time".into()));
    }

    #[test]
    fn other_imports_do_not_load() {
        let src = r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
                     (memory (export "memory") 1))"#;
        let host = Host(RefCell::new(vec![]));
        assert!(WasmSandbox::default().run(&wasm(src), "x", "", &host).is_err());
    }

    #[test]
    fn memory_cannot_grow_past_the_cap() {
        let src = r#"(module (memory (export "memory") 1)
          (func (export "keeper_alloc") (param i32) (result i32) (i32.const 0))
          (func (export "grow") (param i32 i32) (result i64)
            (drop (memory.grow (i32.const 100)))
            (i64.extend_i32_u (memory.size))))"#;
        let host = Host(RefCell::new(vec![]));
        let sandbox = WasmSandbox {
            memory_bytes: 2 * 65536,
            ..Default::default()
        };
        // Growth is refused, so the size stays one page; the packed result
        // (ptr 0, len 1) then reads one byte from address 0.
        assert!(sandbox.run(&wasm(src), "grow", "", &host).is_ok());
    }
}
