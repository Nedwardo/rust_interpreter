use crate::error_utils::StageError;
use crate::evaluator::environment::VariableBinding;
use crate::expressions::{BinaryOperator, UnaryOperator};
use crate::token::Span;
use crate::types::Value;

const STAGE: &str = "Evaluation";

pub enum Interrupt<'a> {
    Error(EvaluationError<'a>),
    Return { span: Span, value: Value<'a> },
    Break(Span),
}

impl<'a> From<EvaluationError<'a>> for Interrupt<'a> {
    fn from(value: EvaluationError<'a>) -> Self {
        Self::Error(value)
    }
}

#[must_use]
#[derive(Debug, Clone)]
pub enum EvaluationError<'a> {
    UnsupportedBinaryOperand {
        lhs_type: &'static str,
        operator: BinaryOperator,
        rhs_type: &'static str,
        span: Span,
    },
    UnsupportedUnaryOperand {
        operator: UnaryOperator,
        expr_type: &'static str,
        span: Span,
    },
    UndefinedVariable(VariableBinding<'a>),
    UninitialisedVariable(VariableBinding<'a>),
    NonFunctionCalled {
        span: Span,
    },
    IncorrectArgumentCount {
        span: Span,
        expected_arguments: usize,
        received_arguments_count: usize,
    },
    NoninstancePropertyAccess {
        object: Span,
        attribute: Span,
    },
    UndefinedInstanceProperty {
        instance_class_name: &'a str,
        target: VariableBinding<'a>,
    },
    UndefinedClassProperty {
        class_name: &'a str,
        target: VariableBinding<'a>,
    },
    SuperClassMustBeClass(Span),
    ReturnUsedOutsideOfFunction(Span),
    BreakUsedOutsideOfLoop(Span),
    GroupErrors(Vec<Self>),
}

impl EvaluationError<'_> {
    const fn span(&self) -> Option<Span> {
        match self {
            Self::UnsupportedBinaryOperand { span, .. }
            | Self::UnsupportedUnaryOperand { span, .. }
            | Self::UndefinedVariable(VariableBinding { span, .. })
            | Self::UninitialisedVariable(VariableBinding { span, .. })
            | Self::NonFunctionCalled { span }
            | Self::IncorrectArgumentCount { span, .. }
            | Self::SuperClassMustBeClass(span)
            | Self::ReturnUsedOutsideOfFunction(span)
            | Self::BreakUsedOutsideOfLoop(span) => Some(*span),
            Self::NoninstancePropertyAccess { object, attribute } => {
                Some((object.0, attribute.1))
            }
            Self::UndefinedInstanceProperty { target, .. }
            | Self::UndefinedClassProperty { target, .. } => {
                // Include the '.'
                Some((target.span.0 - 1, target.span.1))
            }
            Self::GroupErrors(..) => None,
        }
    }

    fn message(&self) -> String {
        match self {
            Self::UnsupportedBinaryOperand {
                operator,
                lhs_type,
                rhs_type,
                ..
            } => format!(
                "Unsupported operand type for {operator}: '{lhs_type}' and '{rhs_type}'"
            ),
            Self::UnsupportedUnaryOperand {
                operator,
                expr_type,
                ..
            } => {
                format!("Bad operand type for unary {operator}: '{expr_type}'")
            }
            Self::UndefinedVariable(VariableBinding { name, .. }) => {
                format!("Variable '{name}' is not defined")
            }
            Self::UninitialisedVariable(VariableBinding { name, .. }) => {
                format!("Variable '{name}' is not initialised")
            }
            Self::NonFunctionCalled { .. } => {
                "Can only call functions and classes".to_owned()
            }
            Self::IncorrectArgumentCount {
                expected_arguments,
                received_arguments_count,
                ..
            } => format!(
                "Expected {expected_arguments} arguments, but got {received_arguments_count}."
            ),
            Self::NoninstancePropertyAccess { .. } => {
                "Only instances have properties".to_owned()
            }
            Self::UndefinedInstanceProperty {
                instance_class_name,
                target,
            } => {
                format!(
                    "{instance_class_name} object has no attribute {}",
                    target.name
                )
            }
            Self::UndefinedClassProperty { class_name, target } => {
                format!("{class_name} class has no attribute {}", target.name)
            }
            Self::SuperClassMustBeClass(..) => {
                "Superclass must be a class".to_owned()
            }
            Self::ReturnUsedOutsideOfFunction(..) => {
                "Return must be used inside of function".to_owned()
            }
            Self::BreakUsedOutsideOfLoop(..) => {
                "Break must be used inside a loop".to_owned()
            }
            Self::GroupErrors(..) => String::new(),
        }
    }

    fn children(&self) -> Vec<Self> {
        if let Self::GroupErrors(errors) = self {
            errors.clone()
        } else {
            Vec::new()
        }
    }
}

impl<'a> From<EvaluationError<'a>> for StageError {
    fn from(val: EvaluationError<'a>) -> Self {
        Self {
            span: val.span(),
            message: val.message(),
            stage: STAGE,
            children: val.children().into_iter().map(Into::into).collect(),
        }
    }
}
