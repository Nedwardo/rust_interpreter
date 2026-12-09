use crate::expressions::{FunctionDeclaration, FunctionKind};

use crate::evaluator::environment::{Stack, VariableBinding};
use crate::token_type::KeywordToken as KT;
use crate::token_type::LiteralToken as LT;
use crate::token_type::TokenType as TT;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fmt::{Display, Formatter};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Value<'a> {
    Function(Rc<FunctionValue<'a>>),
    Class(Rc<Class<'a>>),
    Instance(Rc<RefCell<Instance<'a>>>),
    String(String),
    Number(f64),
    Boolean(bool),
    Nil,
}

#[derive(Clone)]
pub struct FunctionValue<'a> {
    pub function: FunctionDeclaration<'a>,
    pub closure: Stack<'a>,
}

impl<'a> FunctionValue<'a> {
    #[must_use]
    pub fn new(function: FunctionDeclaration<'a>) -> Self {
        Self {
            function,
            closure: Stack::new(),
        }
    }

    #[must_use]
    pub fn bind(&self, instance: Rc<RefCell<Instance<'a>>>) -> Self {
        let mut closure = self.closure.clone();
        closure.narrow();
        closure.insert("this", Some(Value::Instance(instance)));
        Self {
            function: self.function.clone(),
            closure,
        }
    }
}

impl fmt::Debug for FunctionValue<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FunctionValue")
            .field("function", &self.function)
            .field("closure", &"{closure}")
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct Class<'a> {
    pub binding: VariableBinding<'a>,
    pub superclass: Option<Rc<Self>>,
    methods: HashMap<&'a str, Rc<FunctionValue<'a>>>,
}

impl<'a> Class<'a> {
    #[must_use]
    pub fn new(
        binding: VariableBinding<'a>,
        superclass: Option<Rc<Self>>,
        methods: &[FunctionDeclaration<'a>],
    ) -> Self {
        let closure = Stack::new();
        if let Some(superclass) = &superclass {
            closure.insert("super", Some(Value::Class(Rc::clone(superclass))));
        }

        let methods = methods
            .iter()
            .map(|function| {
                (
                    function.binding.name,
                    Rc::new(FunctionValue {
                        function: function.clone(),
                        closure: closure.clone(),
                    }),
                )
            })
            .collect::<HashMap<_, _>>();

        Self {
            binding,
            superclass,
            methods,
        }
    }

    #[must_use]
    pub fn constructor(&self) -> FunctionValue<'a> {
        FunctionValue::new(FunctionDeclaration {
            binding: VariableBinding {
                span: (0, 0),
                name: self.binding.name,
            },
            body: FunctionKind::Constructor(self.clone()),
            params: self
                .find_method("init")
                .map_or_else(Vec::new, |init| init.function.params.clone()),
        })
    }

    #[must_use]
    pub fn find_method(&self, name: &'a str) -> Option<Rc<FunctionValue<'a>>> {
        self.methods.get(name).cloned().or_else(|| {
            self.superclass
                .as_ref()
                .and_then(|superclass| superclass.find_method(name))
        })
    }
}

#[derive(Clone, Debug)]
pub struct Instance<'a> {
    pub class: Class<'a>,
    pub fields: HashMap<&'a str, Value<'a>>,
}

impl<'a> Instance<'a> {
    #[must_use]
    pub fn new(class: Class<'a>) -> Self {
        Self {
            class,
            fields: HashMap::new(),
        }
    }

    #[must_use]
    pub fn get(&self, target: &'a str) -> Option<Value<'a>> {
        if let Some(value) = self.fields.get(target) {
            return Some(value.clone());
        }
        self.class.find_method(target).map(Value::Function)
    }

    pub fn set(&mut self, target: &'a str, value: Value<'a>) {
        self.fields.insert(target, value);
    }
}

impl Display for Value<'_> {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::String(value) => {
                write!(f, "{value}")
            }
            Self::Number(value) => write!(f, "{value}"),
            Self::Boolean(value) => write!(f, "{value}"),
            Self::Nil => write!(f, "nil"),
            Self::Function(func) => {
                write!(f, "Function<{}>", func.function.binding.name)
            }
            Self::Class(class) => {
                write!(f, "Class<{}>", class.binding.name)
            }
            Self::Instance(instance) => {
                write!(
                    f,
                    "Instance<of {}>",
                    instance.borrow().class.binding.name
                )
            }
        }
    }
}

impl Value<'_> {
    #[must_use]
    pub const fn token_types() -> &'static [TT] {
        &[
            TT::Literal(LT::String),
            TT::Keyword(KT::True),
            TT::Keyword(KT::False),
            TT::Literal(LT::Number),
            TT::Keyword(KT::Nil),
        ]
    }

    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::String(..) => "String",
            Self::Number(..) => "Number",
            Self::Boolean(..) => "Boolean",
            Self::Nil => "nil",
            Self::Function { .. } => "Function",
            Self::Class { .. } => "Class",
            Self::Instance(..) => "Instance",
        }
    }

    #[must_use]
    pub fn cast_to_string(&self) -> String {
        match self {
            Self::String(value) => value.clone(),
            Self::Number(value) => format!("{value}"),
            Self::Boolean(value) => format!("{value}"),
            Self::Nil => "nil".to_owned(),
            Self::Function(..) => "Function".to_owned(),
            Self::Class(class) => class.binding.name.to_owned(),
            Self::Instance(instance) => {
                format!("{} instance", instance.borrow().class.binding.name)
            }
        }
    }
}
