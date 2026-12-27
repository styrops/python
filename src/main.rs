//! Python in a cell: RustPython with its standard library, and the module
//! `cellsh` for what a cell can do besides files.

use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use rustpython::{InterpreterBuilder, InterpreterBuilderExt, RunMode, parse_opts};
use rustpython_vm::{py_freeze, pymodule};

fn main() -> ExitCode {
    let builder = InterpreterBuilder::new().init_stdlib();
    let native = native::module_def(&builder.ctx);
    let builder = builder
        .add_native_module(native)
        .add_frozen_modules(py_freeze!(file = "cellsh.py", module_name = "cellsh"))
        .add_frozen_modules(py_freeze!(file = "sitecustomize.py", module_name = "sitecustomize"));
    match parse_opts() {
        Ok((mut settings, RunMode::Repl)) if !settings.inspect && !std::io::stdin().is_terminal() => {
            if settings.argv.is_empty() {
                settings.argv.push(String::new());
            }
            run_input(builder.settings(settings))
        }
        // This also tells what was wrong with the options.
        _ => rustpython::run(builder),
    }
}

/// Runs what comes from a pipe as one script. RustPython would show a prompt
/// for each line.
fn run_input(builder: InterpreterBuilder) -> ExitCode {
    if let Ok(folder) = std::env::var("PWD") {
        // A folder that was removed is no reason not to run.
        let _ = std::env::set_current_dir(folder);
    }
    let mut source = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut source) {
        eprintln!("python: {error}");
        return ExitCode::FAILURE;
    }
    let code = builder.interpreter().run(|vm| {
        let scope = vm.new_scope_with_main()?;
        vm.import("site", 0)?;
        vm.insert_sys_path(vm.new_pyobj(""))?;
        vm.run_string(scope, &source, "<stdin>").map(drop)
    });
    ExitCode::from(code as u8)
}

/// The thin part. What people use is in `cellsh.py`.
#[pymodule(name = "_cellsh")]
mod native {
    use std::io::Read;

    use cellsh_cell::http::{self, Failure};
    use cellsh_cell::{command, mailbox};
    use rustpython_vm::builtins::{PyBaseExceptionRef, PyBytesRef, PyStrRef};
    use rustpython_vm::common::lock::PyMutex;
    use rustpython_vm::convert::ToPyObject;
    use rustpython_vm::{Py, PyObjectRef, PyPayload, PyResult, VirtualMachine, pyclass};

    fn raise(failure: Failure, vm: &VirtualMachine) -> PyBaseExceptionRef {
        let kind = match failure {
            Failure::Stopped => vm.ctx.exceptions.permission_error,
            Failure::Silent => vm.ctx.exceptions.connection_error,
            Failure::Unclear => vm.ctx.exceptions.value_error,
            Failure::Broken => vm.ctx.exceptions.os_error,
        };
        vm.new_exception_msg(kind.to_owned(), failure.to_string().into())
    }

    /// The headers are names and values in turn. Gives the status, the headers
    /// and the content of the answer.
    #[pyfunction]
    fn send(
        method: PyStrRef,
        url: PyStrRef,
        headers: Vec<String>,
        body: PyBytesRef,
        vm: &VirtualMachine,
    ) -> PyResult<(u16, Vec<PyObjectRef>, Vec<u8>)> {
        let headers: Vec<(String, String)> =
            headers.as_chunks().0.iter().map(|[name, text]| (name.clone(), text.clone())).collect();
        let sent = http::send(&method.to_string(), &url.to_string(), &headers, body.as_bytes());
        let mut answer = sent.and_then(http::Sent::answer).map_err(|failure| raise(failure, vm))?;
        let mut content = Vec::new();
        answer.body.read_to_end(&mut content).map_err(|_| raise(Failure::Silent, vm))?;
        let headers = answer.headers.into_iter().map(|header| header.to_pyobject(vm)).collect();
        Ok((answer.status, headers, content))
    }

    #[pyfunction]
    fn set(place: PyStrRef, json: PyStrRef, vm: &VirtualMachine) -> PyResult<()> {
        mailbox::set(&place.to_string(), &json.to_string()).map_err(|failure| raise(failure, vm))
    }

    /// Gives the exit code and what the command wrote.
    #[pyfunction]
    fn run(line: PyStrRef, vm: &VirtualMachine) -> PyResult<(i32, Vec<u8>)> {
        let broken = |reason: String| vm.new_os_error(reason);
        let mut command = command::run(&line.to_string()).map_err(|error| broken(error.to_string()))?;
        let mut output = Vec::new();
        command.read_to_end(&mut output).map_err(|error| broken(error.to_string()))?;
        Ok((command.status(), output))
    }

    #[pyfunction]
    fn take(place: PyStrRef, vm: &VirtualMachine) -> PyResult<(String, String, bool, Taken)> {
        let request = mailbox::take(&place.to_string()).map_err(|failure| raise(failure, vm))?;
        let (from, body, again) = (request.from.clone(), request.body.clone(), request.again);
        Ok((from, body, again, Taken(PyMutex::new(Some(request)))))
    }

    /// Something that another cell waits for an answer to.
    #[pyattr]
    #[pyclass(name = "Taken")]
    #[derive(PyPayload)]
    struct Taken(PyMutex<Option<mailbox::Request>>);

    impl std::fmt::Debug for Taken {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Taken")
        }
    }

    #[pyclass]
    impl Taken {
        #[pymethod]
        fn answer(zelf: &Py<Self>, status: u16, json: PyStrRef, vm: &VirtualMachine) -> PyResult<()> {
            let request = zelf.0.lock().take();
            let request = request.ok_or_else(|| vm.new_value_error("it was answered already"))?;
            request.answer(status, &json.to_string()).map_err(|failure| raise(failure, vm))
        }
    }
}
