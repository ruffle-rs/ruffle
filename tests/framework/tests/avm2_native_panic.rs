use ruffle_core::context::UpdateContext;
use ruffle_core::external::{ExternalInterfaceProvider, Value};
use ruffle_test_framework::environment::{CompileMode, Environment};
use ruffle_test_framework::options::TestOptions;
use ruffle_test_framework::runner::TestStatus;
use ruffle_test_framework::test::Test;
use ruffle_test_framework::vfs::{PhysicalFS, VfsPath};

/// An environment without a renderer.
struct TestEnvironment;

impl Environment for TestEnvironment {
    // As on CI, so that the committed SWF has to match its source.
    fn compile_mode(&self) -> CompileMode {
        CompileMode::CompileAndVerify
    }
}

struct PanickingExternalInterface;

impl ExternalInterfaceProvider for PanickingExternalInterface {
    fn call_method(&self, _context: &mut UpdateContext<'_>, _name: &str, _args: &[Value]) -> Value {
        panic!("ExternalInterface.call");
    }

    fn on_callback_available(&self, _name: &str) {}

    fn get_id(&self) -> Option<String> {
        None
    }
}

/// `known_failure.panic` has to work for a panic in an AVM2 native method.
/// The runner catches that panic, but dropping the player then runs a garbage
/// collection, which asserts that the AVM2 stack is empty.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn avm2_native_panic() {
    let test_dir = VfsPath::new(PhysicalFS::new("tests/avm2_native_panic/"));
    let test_toml = test_dir.join("test.toml").unwrap();
    let options = TestOptions::read_with_subtests(&test_toml)
        .unwrap()
        .remove(0);
    let test = Test::from_options(options, test_dir, "avm2_native_panic".to_string()).unwrap();
    let mut runner = test.create_test_runner(&TestEnvironment).unwrap();

    runner
        .player()
        .lock()
        .unwrap()
        .set_external_interface_provider(Some(Box::new(PanickingExternalInterface)));

    // Only finishes if the panic has the message from `known_failure.panic`.
    while runner.tick().unwrap() != TestStatus::Finished {}

    drop(runner);
}
