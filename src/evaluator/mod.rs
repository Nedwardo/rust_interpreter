pub mod environment;
use log::trace;
use std::cell::RefCell;
use std::fmt::Debug;
pub mod evaluation_error;
mod globals;
use std::fmt::Write;
use std::rc::Rc;

use crate::error_utils::StageError;
use crate::evaluator::environment::{Environment, VariableBinding};
use crate::evaluator::evaluation_error::EvaluationError as Error;
use crate::evaluator::evaluation_error::EvaluationError::{
    IncorrectArgumentCount, NonFunctionCalled, NoninstancePropertyAccess,
    SuperClassMustBeClass, UndefinedClassProperty, UndefinedInstanceProperty,
    UndefinedVariable, UnsupportedBinaryOperand, UnsupportedUnaryOperand,
};
use crate::evaluator::evaluation_error::Interrupt;

use crate::evaluator::environment::LookupMap;
use crate::expressions::Tenary;
use crate::expressions::{
    Binary, BinaryOperator, Call, ClassDeclaration, Expr, ExprKind,
    FunctionDeclaration, FunctionKind, Get, Logical, LogicalOperator, Set,
    Statement, Unary, UnaryOperator,
};
use crate::token::Span;
use crate::types::{Class, FunctionValue, Instance, Value};

pub fn evaluate<'a, W: Write + Debug>(
    statements: &Vec<Statement<'a>>,
    locals: LookupMap<'a>,
    writer: &mut W,
) -> Result<Option<Value<'a>>, StageError> {
    trace!("Begining eval: {statements:?}\nlocals: {locals:?}");
    let mut eval = Evaluator::new(locals, writer);
    let result =
        eval.evaluate_statements(statements)
            .map_err(|err| match err {
                Interrupt::Error(e) => e,
                Interrupt::Break => {
                    unreachable!("parser rejects `break` outside a loop")
                }
                Interrupt::Return { .. } => {
                    unreachable!("resolver rejects `return` outside a function")
                }
            });
    result.map_err(Into::into)
}

struct Evaluator<'a, 'b, W: Write + Debug> {
    env: Environment<'a>,
    output: &'b mut W,
}
impl<'a, 'b, W: Write + Debug> Evaluator<'a, 'b, W> {
    fn new(locals: LookupMap<'a>, output: &'b mut W) -> Self {
        Self {
            env: Environment::new(locals),
            output,
        }
    }

    fn evaluate_statements(
        &mut self,
        statements: &Vec<Statement<'a>>,
    ) -> Result<Option<Value<'a>>, Interrupt<'a>> {
        let mut result: Option<Value<'a>> = None;
        for statement in statements {
            result = self.eval(statement)?;
        }
        Ok(result)
    }

    fn eval(
        &mut self,
        statement: &Statement<'a>,
    ) -> Result<Option<Value<'a>>, Interrupt<'a>> {
        trace!("Eval");
        match statement {
            Statement::Expression(expr) => {
                trace!("Expression");
                return self.visit(expr).map(Some).map_err(Interrupt::Error);
            }
            Statement::Print(expr) => {
                trace!("Print");
                let output = self.visit(expr)?;
                writeln!(self.output, "{output}")
                    .expect("Write to sink failed");
            }
            Statement::Declaration {
                binding,
                expression,
            } => {
                trace!("Declaration");
                if let Some(expr) = expression {
                    let value = Some(self.visit(expr)?);
                    self.env.insert(binding, value);
                } else {
                    self.env.insert(binding, None);
                }
            }
            Statement::Function(declaration) => {
                trace!("Function Declaration");
                self.env.insert(
                    &declaration.binding,
                    Some(self.define_function(declaration)),
                );
            }
            Statement::Group(s) => {
                trace!("Group");
                self.env.narrow();
                let result = self.evaluate_statements(s);
                self.env.pop();
                result?;
            }
            Statement::If {
                condition,
                true_branch,
                false_branch,
            } => {
                trace!("If");
                if as_bool(&self.visit(condition)?) {
                    trace!("If success");
                    self.eval(true_branch)?;
                } else if let Some(branch) = false_branch {
                    self.eval(branch)?;
                }
            }
            Statement::While { condition, body } => {
                trace!("While");
                while as_bool(&self.visit(condition)?) {
                    trace!("Looping!");
                    let result = self.eval(body);
                    match result {
                        Err(Interrupt::Break) => return Ok(None),
                        Err(e) => return Err(e),
                        _ => {}
                    }
                }
            }
            Statement::Break => {
                trace!("Break");
                return Err(Interrupt::Break);
            }
            Statement::Return {
                value: value_expr, ..
            } => {
                trace!("Return");
                let return_value = match value_expr {
                    Some(expr) => self.visit(expr)?,
                    None => Value::Nil,
                };

                return Err(Interrupt::Return {
                    value: return_value,
                });
            }
            Statement::Class(class_decl) => {
                trace!("Class Declaration - {:?}", class_decl.name);
                let class = self.define_class(class_decl)?;

                self.env.insert(
                    &class.binding.clone(),
                    Some(Value::Class(Rc::new(class))),
                );
            }
        }
        Ok(None)
    }

    fn define_function(&self, function: &FunctionDeclaration<'a>) -> Value<'a> {
        Value::Function(Rc::new(FunctionValue {
            function: function.clone(),
            closure: self.env.stack(),
        }))
    }

    fn define_class(
        &self,
        class_decl: &ClassDeclaration<'a>,
    ) -> Result<Class<'a>, Error<'a>> {
        let superclass =
            if let Some(superclass_binding) = &class_decl.superclass {
                if let Value::Class(superclass) =
                    self.env.get(superclass_binding)?.clone()
                {
                    Some(superclass)
                } else {
                    return Err(SuperClassMustBeClass(superclass_binding.span));
                }
            } else {
                None
            };

        Ok(Class::new(
            class_decl.name.clone(),
            superclass,
            &class_decl.methods,
        ))
    }

    fn visit(&mut self, expr: &Expr<'a>) -> Result<Value<'a>, Error<'a>> {
        match &expr.kind {
            ExprKind::Literal(value) => Ok(value.clone()),
            ExprKind::Unary(unary) => self.visit_unary(unary, expr.span),
            ExprKind::Binary(binary) => self.visit_binary(binary, expr.span),
            ExprKind::Tenary(tenary) => self.visit_tenary(tenary),
            ExprKind::Grouping(expr) => self.visit(expr),
            ExprKind::Identifier(name) => {
                let binding = VariableBinding {
                    name,
                    span: expr.span,
                };

                self.env.get(&binding)
            }
            ExprKind::Assignment(assignment) => {
                trace!("Assignment");
                let binding = VariableBinding {
                    name: assignment.name,
                    span: assignment.expr.span,
                };
                let value = self.visit(&assignment.expr)?;

                self.env
                    .update(&binding, value.clone())
                    .map_err(|()| UndefinedVariable(binding))?;
                Ok(value)
            }
            ExprKind::Logical(logical) => self.visit_logical(logical),
            ExprKind::Call(call) => self.visit_call(call, expr.span),
            ExprKind::Lambda(function) => Ok(self.define_function(function)),
            ExprKind::Get(get) => self.visit_get(get),
            ExprKind::Set(set) => self.visit_set(set),
            ExprKind::This(binding) => self.env.get(binding),
            ExprKind::Super { binding, target } => {
                trace!("Eval'ing Super - {}.{}", binding.name, target.name);
                let Value::Class(superclass) = self.env.get(binding)? else {
                    return Err(SuperClassMustBeClass(binding.span));
                };
                let Value::Instance(instance) =
                    self.env.get(&VariableBinding {
                        name: "this",
                        span: binding.span,
                    })?
                else {
                    unreachable!("This to be bound by the resolver");
                };

                trace!("Found super class: {superclass:?}");

                let method = superclass.find_method(target.name);

                trace!("Running method {method:?}");

                method.map_or_else(
                    || {
                        Err(UndefinedClassProperty {
                            class_name: superclass.binding.name,
                            target: target.clone(),
                        })
                    },
                    |method| {
                        Ok(Value::Function(Rc::new(
                            method.bind(Rc::clone(&instance)),
                        )))
                    },
                )
            }
        }
    }

    fn visit_unary(
        &mut self,
        unary: &Unary<'a>,
        span: Span,
    ) -> Result<Value<'a>, Error<'a>> {
        let value = self.visit(&unary.expr)?;

        match unary.operator {
            UnaryOperator::Minus => match value {
                Value::Number(num) => Ok(Value::Number(-num)),
                _ => Err(UnsupportedUnaryOperand {
                    expr_type: value.type_name(),
                    operator: unary.operator,
                    span,
                }),
            },
            UnaryOperator::Bang => Ok(Value::Boolean(!as_bool(&value))),
        }
    }

    #[allow(
        clippy::string_add,
        reason = "Do not want to modify the original string inplace"
    )]
    fn visit_binary(
        &mut self,
        binary: &Binary<'a>,
        span: Span,
    ) -> Result<Value<'a>, Error<'a>> {
        trace!("Binary");
        let left_value = self.visit(&binary.left)?;
        let right_value = self.visit(&binary.right)?;

        match binary.operator {
            BinaryOperator::EqualEqual => {
                return Ok(Value::Boolean(is_equal(&left_value, &right_value)));
            }
            BinaryOperator::BangEqual => {
                return Ok(Value::Boolean(!is_equal(
                    &left_value,
                    &right_value,
                )));
            }
            BinaryOperator::Plus => {
                if let Value::String(lhs_string) = left_value {
                    return Ok(Value::String(
                        lhs_string + &right_value.to_string(),
                    ));
                } else if let Value::String(rhs_string) = right_value {
                    return Ok(Value::String(
                        left_value.to_string() + &rhs_string,
                    ));
                }
            }
            BinaryOperator::Comma => return Ok(right_value),
            _ => {}
        }

        let left_type = left_value.type_name();

        if let Value::Number(lhs) = left_value
            && let Value::Number(rhs) = right_value
            && let Some(value) =
                numeric_binary_operations(lhs, binary.operator, rhs)
        {
            return Ok(value);
        }
        Err(UnsupportedBinaryOperand {
            lhs_type: left_type,
            operator: binary.operator,
            rhs_type: right_value.type_name(),
            span,
        })
    }

    pub fn visit_tenary(
        &mut self,
        tenary: &Tenary<'a>,
    ) -> Result<Value<'a>, Error<'a>> {
        let truthy = as_bool(&self.visit(&tenary.condition)?);

        if truthy {
            self.visit(&tenary.truthy_branch)
        } else {
            self.visit(&tenary.falsy_branch)
        }
    }

    fn visit_logical(
        &mut self,
        logical: &Logical<'a>,
    ) -> Result<Value<'a>, Error<'a>> {
        let lhs_value = self.visit(&logical.left)?;
        let lhs_truthy = as_bool(&lhs_value);

        match logical.operator {
            LogicalOperator::Or if !lhs_truthy => self.visit(&logical.right),
            LogicalOperator::And if lhs_truthy => self.visit(&logical.right),
            _ => Ok(lhs_value),
        }
    }

    fn visit_call(
        &mut self,
        call: &Call<'a>,
        span: Span,
    ) -> Result<Value<'a>, Error<'a>> {
        trace!("Call");
        let callee = self.visit(&call.callee)?;

        let function_value = match &callee {
            Value::Function(func) => func,
            Value::Class(class) => &class.constructor(),
            _ => {
                return Err(NonFunctionCalled { span });
            }
        };

        let arguments: Vec<Value<'a>> = call
            .arguments
            .iter()
            .map(|arg| self.visit(arg))
            .collect::<Result<_, _>>()?;

        self.call_function(function_value, arguments, span)
    }

    fn call_function(
        &mut self,
        function_value: &FunctionValue<'a>,
        arguments: Vec<Value<'a>>,
        span: Span,
    ) -> Result<Value<'a>, Error<'a>> {
        let func = &function_value.function;
        let closure = function_value.closure.clone();

        if arguments.len() != func.params.len() {
            return Err(IncorrectArgumentCount {
                span,
                expected_arguments: func.params.len(),
                received_arguments_count: arguments.len(),
            });
        }

        match &func.body {
            FunctionKind::Rust(function) => Ok(function(arguments)),
            FunctionKind::Constructor(class) => {
                let instance =
                    Rc::new(RefCell::new(Instance::new(class.clone())));
                let Some(Value::Function(init)) = instance.borrow().get("init")
                else {
                    return Ok(Value::Instance(instance));
                };

                self.call_function(
                    &init.bind(Rc::clone(&instance)),
                    arguments,
                    span,
                )?;
                Ok(Value::Instance(instance))
            }
            FunctionKind::Lox(statement) => {
                let name = func.binding.name;
                trace!("Calling function - {name}");

                let closure_size = closure.len();
                self.env.push(closure);
                self.env.narrow();

                for (name, value) in func.params.iter().zip(arguments) {
                    self.env.insert(name, Some(value));
                }
                let result = self.eval(statement);

                self.env.pop_x(closure_size + 1);

                trace!("Finished calling {name}");

                match result {
                    Ok(_) => Ok(Value::Nil),
                    Err(Interrupt::Return { value, .. }) => Ok(value),
                    Err(Interrupt::Break) => {
                        unreachable!("parser rejects `break` outside a loop")
                    }
                    Err(Interrupt::Error(e)) => Err(e),
                }
            }
            FunctionKind::CustomConstructor(statement) => {
                let closure_size = closure.len();
                self.env.push(closure.clone());
                self.env.narrow();

                for (name, value) in func.params.iter().zip(arguments) {
                    self.env.insert(name, Some(value));
                }
                let eval_result = self.eval(statement);

                self.env.pop();
                let instance = self.env.get_local("this");
                self.env.pop_x(closure_size);

                match eval_result {
                    Ok(_) | Err(Interrupt::Return { .. }) => Ok(instance
                        .expect("Constructor guarantees instance")
                        .clone()),

                    Err(Interrupt::Break) => {
                        unreachable!("parser rejects `break` outside a loop")
                    }
                    Err(Interrupt::Error(e)) => Err(e),
                }
            }
        }
    }

    fn visit_get(&mut self, get: &Get<'a>) -> Result<Value<'a>, Error<'a>> {
        trace!("Get");
        let target = get.target.clone();

        let Value::Instance(instance) = self.visit(&get.object)? else {
            return Err(NoninstancePropertyAccess {
                object: get.object.span,
                attribute: get.target.span,
            });
        };

        trace!(
            "Accessing {}.{}",
            instance.borrow().class.binding.name,
            target.name
        );

        let attribute = instance.borrow().get(target.name).clone();

        match attribute {
            Some(Value::Function(method)) => {
                Ok(Value::Function(Rc::new(method.bind(instance))))
            }
            Some(val) => Ok(val.clone()),
            None => Err(UndefinedInstanceProperty {
                instance_class_name: instance.borrow().class.binding.name,
                target,
            }),
        }
    }

    fn visit_set(&mut self, set: &Set<'a>) -> Result<Value<'a>, Error<'a>> {
        trace!("Set");
        let target = set.target.clone();

        let Value::Instance(instance) = self.visit(&set.object)? else {
            return Err(NoninstancePropertyAccess {
                object: set.object.span,
                attribute: set.target.span,
            });
        };

        let value = self.visit(&set.value)?;

        instance.borrow_mut().set(target.name, value.clone());

        Ok(value)
    }
}

#[allow(clippy::float_cmp, reason = "User is trying to float cmp")]
fn numeric_binary_operations<'a>(
    lhs: f64,
    operator: BinaryOperator,
    rhs: f64,
) -> Option<Value<'a>> {
    let result = match operator {
        BinaryOperator::Minus => Value::Number(lhs - rhs),
        BinaryOperator::Slash => Value::Number(lhs / rhs),
        BinaryOperator::Star => Value::Number(lhs * rhs),
        BinaryOperator::Plus => {
            trace!("Summation of {lhs} and {rhs}");
            Value::Number(lhs + rhs)
        }
        BinaryOperator::Greater => Value::Boolean(lhs > rhs),
        BinaryOperator::GreaterEqual => Value::Boolean(lhs >= rhs),
        BinaryOperator::Less => Value::Boolean(lhs < rhs),
        BinaryOperator::LessEqual => Value::Boolean(lhs <= rhs),
        _ => {
            return None;
        }
    };
    Some(result)
}

pub const fn as_bool(value: &Value) -> bool {
    match *value {
        Value::Nil => false,
        Value::Boolean(bool_value) => bool_value,
        _ => true,
    }
}

#[allow(clippy::float_cmp, reason = "User is trying to float cmp")]
fn is_equal<'a>(left_value: &Value<'a>, right_value: &Value<'a>) -> bool {
    match left_value {
        Value::String(lhs) => {
            if let Value::String(rhs) = right_value {
                return lhs == rhs;
            }
        }
        Value::Number(lhs) => {
            if let Value::Number(rhs) = *right_value {
                return *lhs == rhs;
            }
        }
        Value::Boolean(lhs) => {
            if let Value::Boolean(rhs) = *right_value {
                return *lhs == rhs;
            }
        }
        Value::Nil => {
            return matches!(*right_value, Value::Nil);
        }
        Value::Function(lhs) => {
            if let Value::Function(rhs) = right_value {
                return Rc::ptr_eq(lhs, rhs);
            }
        }
        Value::Class(lhs) => {
            if let Value::Class(rhs) = right_value {
                return Rc::ptr_eq(lhs, rhs);
            }
        }
        Value::Instance(lhs) => {
            if let Value::Instance(rhs) = right_value {
                return Rc::ptr_eq(lhs, rhs);
            }
        }
    }
    false
}
