//! The example plugin end to end: pack and sign it, verify and install it,
//! serve its page, and run its WebAssembly logic.

#[path = "../examples/pack_plugin.rs"]
mod pack_plugin;

use std::cell::RefCell;
use std::path::Path;

use pai_adapters_plugins::{PluginFolder, WasmSandbox};
use pai_application::ports::{PluginHost, PluginPackages, PluginRuntime};
use pai_domain::plugin::{HostCall, HostCallError, HostReply, Permission};

struct NoHost(RefCell<u32>);
impl PluginHost for NoHost {
    fn call(&self, _: HostCall) -> Result<HostReply, HostCallError> {
        *self.0.borrow_mut() += 1;
        Ok(HostReply::Nothing)
    }
}

#[test]
fn hello_notes_packs_installs_and_counts_words() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/hello-notes");
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let archive = pack_plugin::pack_with(&folder, &kp.sk).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let plugins = PluginFolder::new(dir.path());
    let package = plugins.inspect(&archive).unwrap();
    assert_eq!(package.manifest.id, "dev.keeper.hello-notes");
    assert_eq!(package.manifest.key, kp.pk.to_base64());
    assert!(package.manifest.permissions.contains(&Permission::JournalWrite));
    plugins.unpack(&archive).unwrap();

    let page = plugins
        .read_file("dev.keeper.hello-notes", "ui/index.html")
        .unwrap();
    assert!(String::from_utf8(page).unwrap().contains("/__keeper.js"));
    assert!(
        plugins.read_file("dev.keeper.hello-notes", "logic.wat").is_err(),
        "only the compiled module ships"
    );

    let wasm = plugins.read_file("dev.keeper.hello-notes", "logic.wasm").unwrap();
    let host = NoHost(RefCell::new(0));
    let sandbox = WasmSandbox::default();
    for (text, words) in [
        ("", "0"),
        ("one", "1"),
        ("  two words \n", "2"),
        ("a b c d e f g h i j k l", "12"),
    ] {
        assert_eq!(
            sandbox.run(&wasm, "count_words", text, &host).unwrap(),
            words,
            "{text:?}"
        );
    }
    let long = "word ".repeat(100_000);
    assert_eq!(sandbox.run(&wasm, "count_words", &long, &host).unwrap(), "100000");
    assert_eq!(*host.0.borrow(), 0);
}
