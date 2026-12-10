use std::rc::Rc;

use crate::evaluator::environment::VariableBinding;
use crate::operator_subset;
use crate::token::Span;
use crate::token_type::TokenTypeSubset;
use crate::types::{Class, Value};

#[derive(Clone, Debug)]
pub enum Statement<'a> {
    Declaration {
        binding: VariableBinding<'a>,
        expression: Option<Expr<'a>>,
    },
    Function(FunctionDeclaration<'a>),
    Expression(Expr<'a>),
    Print(Expr<'a>),
    Group(Vec<Self>),
    If {
        condition: Expr<'a>,
        true_branch: Box<Self>,
        false_branch: Option<Box<Self>>,
    },
    While {
        condition: Expr<'a>,
        body: Box<Self>,
    },
    Return {
        span: Span,
        value: Option<Expr<'a>>,
    },
    Class(ClassDeclaration<'a>),
    Break(Span),
}

impl<'a> Statement<'a> {
    #[must_use]
    pub fn r#for(
        initialiser: Option<Self>,
        condition: Option<Expr<'a>>,
        increment: Option<Expr<'a>>,
        body: Box<Self>,
        span: Span,
    ) -> Self {
        let body = match increment {
            Some(inc) => {
                Box::new(Self::Group(vec![*body, Self::Expression(inc)]))
            }
            None => body,
        };
        let flattened_condition = condition
            .unwrap_or_else(|| Expr::literal(Value::Boolean(true), span));

        let while_loop = Self::While {
            condition: flattened_condition,
            body,
        };

        match initialiser {
            None => while_loop,
            Some(init) => Self::Group(vec![init, while_loop]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Expr<'a> {
    pub span: Span,
    pub kind: ExprKind<'a>,
}

#[derive(Clone, Debug)]
pub enum ExprKind<'a> {
    Literal(Value<'a>),
    Identifier(&'a str),
    Unary(Unary<'a>),
    Binary(Binary<'a>),
    Tenary(Tenary<'a>),
    Assignment(Assignment<'a>),
    Logical(Logical<'a>),
    Call(Call<'a>),
    Get(Get<'a>),
    Set(Set<'a>),
    Lambda(FunctionDeclaration<'a>),
    This(VariableBinding<'a>),
    Super {
        binding: VariableBinding<'a>,
        target: VariableBinding<'a>,
    },
    Grouping(Box<Expr<'a>>),
}

#[derive(Clone, Debug)]
pub struct Assignment<'a> {
    pub name: &'a str,
    pub expr: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Unary<'a> {
    pub operator: UnaryOperator,
    pub expr: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Binary<'a> {
    pub left: Box<Expr<'a>>,
    pub operator: BinaryOperator,
    pub right: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Tenary<'a> {
    pub condition: Box<Expr<'a>>,
    pub truthy_branch: Box<Expr<'a>>,
    pub falsy_branch: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Logical<'a> {
    pub left: Box<Expr<'a>>,
    pub operator: LogicalOperator,
    pub right: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Call<'a> {
    pub callee: Box<Expr<'a>>,
    pub arguments: Vec<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct Get<'a> {
    pub object: Box<Expr<'a>>,
    pub target: VariableBinding<'a>,
}

#[derive(Clone, Debug)]
pub struct Set<'a> {
    pub object: Box<Expr<'a>>,
    pub target: VariableBinding<'a>,
    pub value: Box<Expr<'a>>,
}

#[derive(Clone, Debug)]
pub struct FunctionDeclaration<'a> {
    pub binding: VariableBinding<'a>,
    pub body: FunctionKind<'a>,
    pub params: Vec<VariableBinding<'a>>,
}

impl<'a> FunctionDeclaration<'a> {
    pub const fn new(
        binding: VariableBinding<'a>,
        body: FunctionKind<'a>,
        params: Vec<VariableBinding<'a>>,
    ) -> Self {
        Self {
            binding,
            body,
            params,
        }
    }
}

// impl<'a> FunctionType<'a> {
//     pub fn bound(
//         &self,
//         instance: Rc<RefCell<Instance<'a>>>,
//     ) -> FunctionValue<'a> {
//         let closure = Frame::new();
//
//         closure.insert("this", Some(Value::Instance(instance)));
//         FunctionValue {
//             function: self.clone(),
//             closure,
//         }
//     }
// }

#[derive(Clone, Debug)]
pub enum FunctionKind<'a> {
    Lox(Rc<Statement<'a>>),
    Rust(fn(Vec<Value<'a>>) -> Value<'a>),
    Constructor(Class<'a>),
    CustomConstructor(Rc<Statement<'a>>),
}

impl<'a> FunctionKind<'a> {
    pub fn lox(function: Statement<'a>) -> Self {
        Self::Lox(Rc::new(function))
    }

    pub fn custom_constructor(constructor: Statement<'a>) -> Self {
        Self::CustomConstructor(Rc::new(constructor))
    }
}

#[derive(Clone, Debug)]
pub struct ClassDeclaration<'a> {
    pub name: VariableBinding<'a>,
    pub superclass: Option<VariableBinding<'a>>,
    pub methods: Vec<FunctionDeclaration<'a>>,
}

impl<'a> ClassDeclaration<'a> {
    #[must_use]
    pub const fn this_binding(&self) -> VariableBinding<'a> {
        VariableBinding {
            span: self.name.span,
            name: "this",
        }
    }
}

operator_subset!(UnaryOperator, {Minus, Bang});
operator_subset!(BinaryOperator, {
    Minus,
    Plus,
    Greater,
    GreaterEqual,
    BangEqual,
    EqualEqual,
    Slash,
    Star,
    Comma,
    Less,
    LessEqual,
});
operator_subset!(LogicalOperator, {Or, And});

impl<'a> Expr<'a> {
    #[must_use]
    pub const fn logical(
        left: Box<Self>,
        operator: LogicalOperator,
        right: Box<Self>,
        span: Span,
    ) -> Self {
        Expr {
            span,
            kind: ExprKind::Logical(Logical {
                left,
                operator,
                right,
            }),
        }
    }

    #[must_use]
    pub const fn unary(
        operator: UnaryOperator,
        expr: Box<Self>,
        span: Span,
    ) -> Self {
        Expr {
            span,
            kind: ExprKind::Unary(Unary { operator, expr }),
        }
    }

    #[must_use]
    pub const fn binary(
        left: Box<Self>,
        operator: BinaryOperator,
        right: Box<Self>,
        span: Span,
    ) -> Self {
        Expr {
            span,
            kind: ExprKind::Binary(Binary {
                left,
                operator,
                right,
            }),
        }
    }

    #[must_use]
    pub const fn tenary(
        condition: Box<Self>,
        truthy_branch: Box<Self>,
        falsy_branch: Box<Self>,
    ) -> Self {
        Expr {
            span: (condition.span.0, falsy_branch.span.1),
            kind: ExprKind::Tenary(Tenary {
                condition,
                truthy_branch,
                falsy_branch,
            }),
        }
    }

    #[must_use]
    pub const fn literal(value: Value<'a>, span: Span) -> Self {
        Expr {
            span,
            kind: ExprKind::Literal(value),
        }
    }

    #[must_use]
    pub const fn identifier(identifier: &'a str, span: Span) -> Self {
        Expr {
            span,
            kind: ExprKind::Identifier(identifier),
        }
    }

    #[must_use]
    pub const fn grouping(grouping: Box<Self>, span: Span) -> Self {
        Expr {
            span,
            kind: ExprKind::Grouping(grouping),
        }
    }

    #[must_use]
    pub const fn assignment(
        name: &'a str,
        expr: Box<Self>,
        span: Span,
    ) -> Self {
        Expr {
            span,
            kind: ExprKind::Assignment(Assignment { name, expr }),
        }
    }

    #[must_use]
    pub const fn call(callee: Box<Self>, arguments: Vec<Self>) -> Self {
        Expr {
            span: callee.span,
            kind: ExprKind::Call(Call { callee, arguments }),
        }
    }

    #[must_use]
    pub const fn lambda(function: FunctionDeclaration<'a>) -> Self {
        Expr {
            span: function.binding.span,
            kind: ExprKind::Lambda(function),
        }
    }

    #[must_use]
    pub const fn get(object: Box<Self>, binding: VariableBinding<'a>) -> Self {
        Expr {
            span: object.span,
            kind: ExprKind::Get(Get {
                object,
                target: binding,
            }),
        }
    }

    #[must_use]
    pub const fn set(
        object: Box<Self>,
        target: VariableBinding<'a>,
        value: Box<Self>,
        span: Span,
    ) -> Self {
        Expr {
            span,
            kind: ExprKind::Set(Set {
                object,
                target,
                value,
            }),
        }
    }

    #[must_use]
    pub const fn this(span: Span) -> Self {
        Expr {
            span,
            kind: ExprKind::This(VariableBinding { span, name: "this" }),
        }
    }

    #[must_use]
    pub const fn super_expr(span: Span, target: VariableBinding<'a>) -> Self {
        Expr {
            span,
            kind: ExprKind::Super {
                binding: VariableBinding {
                    span,
                    name: "super",
                },
                target,
            },
        }
    }
}
