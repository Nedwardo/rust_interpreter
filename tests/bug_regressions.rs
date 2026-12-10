#[allow(
    clippy::indexing_slicing,
    clippy::min_ident_chars,
    clippy::unwrap_used,
    reason = "tests"
)]
#[allow(clippy::use_debug, reason = "tests")]
#[cfg(test)]
mod bug_regressions {

    use interpreter::run;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn run_with_timeout(lox_script: &'static str) -> Result<String, String> {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut output = String::new();
            let result = run(lox_script, &mut output)
                .map(|_| output)
                .map_err(|e| e.to_string());
            sender.send(result).unwrap();
        });
        receiver.recv_timeout(TIMEOUT).expect("Interpreter hung")
    }

    #[test]
    fn break_inside_while_loop() {
        let lox_script = "var i = 0; \
        while (i < 10) { \
            i = i + 1; \
            break; \
        } \
        print i;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "1\n");
    }

    #[test]
    fn break_inside_nested_while_only_exits_inner_loop() {
        let lox_script = "var i = 0; \
        while (i < 2) { \
            i = i + 1; \
            while (true) { break; } \
            print i; \
        }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "1\n2\n");
    }

    #[test]
    fn break_inside_for_loop() {
        let lox_script =
            "for (var i = 0; i < 10; i = i + 1) { print i; break; }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "0\n");
    }

    #[test]
    fn break_outside_loop_errors() {
        let lox_script = "break;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap_err();
    }

    #[test]
    fn break_inside_function_inside_loop_errors() {
        let lox_script = "while (true) { fun f() { break; } f(); }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap_err();
    }

    #[test]
    fn stray_closing_paren_errors() {
        let lox_script = ")";

        let result = run_with_timeout(lox_script);

        result.unwrap_err();
    }

    #[test]
    fn stray_closing_paren_before_statement_errors() {
        let lox_script = ") print 1;";

        let result = run_with_timeout(lox_script);

        result.unwrap_err();
    }

    #[test]
    fn and_binds_tighter_than_or() {
        let lox_script = "print true or false and false;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "true\n");
    }

    #[test]
    fn and_binds_tighter_than_or_reversed() {
        let lox_script = "print false and false or true;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "true\n");
    }

    #[test]
    fn ternary_operator() {
        let lox_script = "print true ? 1 : 2; print false ? 1 : 2;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "1\n2\n");
    }

    #[test]
    fn instance_equals_itself() {
        let lox_script = "class A {} \
        var a = A(); \
        var b = A(); \
        print a == a; \
        print a == b;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "true\nfalse\n");
    }

    #[test]
    fn function_and_class_equal_themselves() {
        let lox_script = "fun f() {} \
        class A {} \
        print f == f; \
        print A == A;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "true\ntrue\n");
    }

    #[test]
    fn printing_and_concatenating_agree() {
        let lox_script = "fun f() {} \
        class A {} \
        var a = A(); \
        print f; print \"\" + f; \
        print A; print \"\" + A; \
        print a; print \"\" + a;";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        let lines: Vec<&str> = output.lines().collect();
        assert_eq!(lines[0], lines[1]);
        assert_eq!(lines[2], lines[3]);
        assert_eq!(lines[4], lines[5]);
    }

    #[test]
    fn runtime_error_stops_execution() {
        let lox_script = "print undefined_var; print \"after\";";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap_err();
        assert_eq!(output, "");
    }

    #[test]
    fn runtime_error_in_block_stops_execution() {
        let lox_script = "{ print undefined_var; print \"after\"; }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap_err();
        assert_eq!(output, "");
    }

    #[test]
    fn return_after_runtime_error_stops_execution() {
        let lox_script = "fun g() { \
            print undefined_var; \
            return 1; \
            print \"after\"; \
        } \
        g();";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap_err();
        assert_eq!(output, "");
    }

    #[test]
    fn repl_exits_cleanly_on_eof() {
        let mut repl = Command::new(env!("CARGO_BIN_EXE_interpreter"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();

        let start = Instant::now();
        let status = loop {
            if let Some(status) = repl.try_wait().unwrap() {
                break status;
            }
            if start.elapsed() > TIMEOUT {
                repl.kill().unwrap();
                panic!("REPL did not exit on EOF");
            }
            thread::sleep(Duration::from_millis(20));
        };

        assert!(status.success());
    }
}
