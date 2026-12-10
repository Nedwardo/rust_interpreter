#[allow(
    clippy::indexing_slicing,
    clippy::min_ident_chars,
    clippy::unwrap_used,
    reason = "tests"
)]
#[allow(clippy::use_debug, reason = "tests")]
#[cfg(test)]
mod integration_tests {

    use interpreter::run;
    use interpreter::types::Value;

    #[test]
    fn call_lambda() {
        let lox_script = "print fun () { return 1; }();";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "1\n");
    }

    #[test]
    fn fibonacci() {
        let lox_script = "fun fib(n) { \
            if (n <= 1) return n; \
            return fib(n - 2) + fib(n - 1); \
        } \
        \
        for (var i = 0; i < 20; i = i + 1) { \
            print fib(i); \
        }";

        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(
            output,
            "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n55\n89\n144\n233\n377\n610\n987\n1597\n2584\n4181\n"
        );
    }

    #[test]
    fn closures() {
        let lox_script = "fun makeCounter() { \
                var i = 0; \
                fun count() { \
                    i = i + 1; \
                    print i; \
                } \
            \
            return count; \
        } \
        \
        var counter = makeCounter(); \
        counter(); \
        counter();";

        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "1\n2\n");
    }

    #[test]
    fn function_test() {
        let lox_script = "fun sayHi(first, last) { \
            print \"Hi, \" + first + \" \" + last + \"!\"; \
        } \
        \
        sayHi(\"Dear\", \"Reader\");";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "Hi, Dear Reader!\n");
    }

    #[test]
    fn lambda() {
        let lox_script = "fun thrice(fn) { \
            for (var i = 1; i <= 3; i = i + 1) { \
                fn(i); \
            } \
        } \
        \
        thrice(fun (a) { \
            print a; \
        });";

        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "1\n2\n3\n");
    }

    #[test]
    fn for_statment() {
        let lox_script = "var a = 0; \
        var temp; \
        \
        for (var b = 1; a < 20; b = temp + b) { \
            print a; \
            temp = a; \
            a = b; \
        }";

        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "0\n1\n1\n2\n3\n5\n8\n13\n");
    }

    #[test]
    fn unary_and_binary() {
        let lox_script = "print -1 + 3";

        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "2\n");
    }
    #[test]
    fn resolving_and_binding() {
        let lox_script = "var a = \"global\"; \
            { \
                fun showA() { \
                    print a; \
                } \
                \
                showA(); \
                var a = \"block\"; \
                showA(); \
            }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "global\nglobal\n");
    }

    #[test]
    fn class_method() {
        let lox_script = "class Bacon { \
            eat() { \
                print \"Crunch crunch crunch!\"; \
            } \
        } \
        \
        Bacon().eat();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "Crunch crunch crunch!\n");
    }

    #[test]
    fn instance_attribute_setting() {
        let lox_script = "class Cake { \
	    taste() { \
	        var adjective = \"delicious\"; \
	        print \"The \" + this.flavor + \" cake is \" + adjective + \"!\"; \
	    } \
	} \
	\
	var cake = Cake(); \
	cake.flavor = \"German chocolate\"; \
	cake.taste();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "The German chocolate cake is delicious!\n");
    }

    #[test]
    fn init_returns_self() {
        let lox_script = "class Foo { \
            init() { \
                print this; \
            } \
        } \
        \
        var foo = Foo(); \
        print foo.init();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(
            output,
            "Instance<of Foo>\nInstance<of Foo>\nInstance<of Foo>\n"
        );
    }

    #[test]
    fn test_inheritance() {
        let lox_script = "class Doughnut { \
            cook() { \
                print \"Fry until golden brown.\"; \
            } \
        } \
        \
        class BostonCream < Doughnut { \
            cook() { \
                super.cook(); \
                print \"Pipe full of custard and coat with chocolate.\"; \
            } \
        } \
        BostonCream().cook();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(
            output,
            "Fry until golden brown.\nPipe full of custard and coat with chocolate.\n"
        );
    }

    #[test]
    fn test_super_in_superclass() {
        let lox_script = "class A { \
            method() { \
                print \"A method\"; \
            } \
        } \
        \
        class B < A { \
            method() { \
                print \"B method\"; \
            } \
        \
            test() { \
                super.method(); \
            } \
        } \
        \
        class C < B {} \
        \
        C().test();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "A method\n");
    }

    #[test]
    fn init_with_arguments() {
        let lox_script = "class Point { \
            init(x, y) { \
                this.x = x; \
                this.y = y; \
            } \
        } \
        \
        var p = Point(1, 2); \
        print p.x; \
        print p.y;";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "1\n2\n");
    }

    #[test]
    fn inherited_init_with_arguments() {
        let lox_script = "class A { \
            init(x) { \
                this.x = x; \
            } \
        } \
        \
        class B < A {} \
        \
        print B(5).x;";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(result.unwrap().is_none());
        assert_eq!(output, "5\n");
    }

    #[test]
    fn init_wrong_argument_count_errors() {
        let lox_script = "class A { \
            init(x) { \
                this.x = x; \
            } \
        } \
        \
        A();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        result.unwrap_err();
    }

    #[test]
    fn test_closures_work_with_multiple_levels() {
        let lox_script = "fun outer() { \
        var a = \"outer\"; \
        { \
            fun inner() { print a; }  \
                return inner; \
            } \
        } \
        var f = outer(); \
        fun caller() { var a = \"caller\"; f(); } \
        caller();";

        let mut output = String::new();
        let result = run(lox_script, &mut output);

        assert!(matches!(result.unwrap().unwrap(), Value::Nil));
        assert_eq!(output, "outer\n");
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
    fn break_inside_for_loop() {
        let lox_script =
            "for (var i = 0; i < 10; i = i + 1) { print i; break; }";
        let mut output = String::new();

        let result = run(lox_script, &mut output);

        result.unwrap();
        assert_eq!(output, "0\n");
    }
}
