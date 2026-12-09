use crate::evaluator::environment::VariableBinding;
use crate::types::{FunctionValue, Value};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::evaluator::environment::Environment;
use crate::expressions::{FunctionDeclaration, FunctionKind};

pub fn define_globals(environment: &Environment<'_>) {
    environment.add_global(
        "clock",
        Value::Function(Rc::new(FunctionValue::new(FunctionDeclaration {
            body: FunctionKind::Rust(clock),
            params: Vec::new(),
            binding: VariableBinding {
                name: "clock",
                span: (0, 0),
            },
        }))),
    );
}

#[allow(clippy::cast_precision_loss, clippy::unnecessary_wraps)]
fn clock(_: Vec<Value>) -> Value {
    let unix_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Time should go forwards");
    let milliseconds = (unix_time.as_secs() * 1000) as f64
        + f64::from(unix_time.subsec_millis());
    Value::Number(milliseconds)
}
