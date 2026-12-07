use crate::evaluator::evaluation_error::EvaluationError;
use crate::evaluator::evaluation_error::EvaluationError::{
    UndefinedVariable, UninitialisedVariable,
};
use crate::evaluator::globals::define_globals;
use crate::token::Span;
use crate::types::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fmt::Debug;
use std::fmt::Display;
use std::fmt::Formatter;
use std::rc::Rc;

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct VariableBinding<'a> {
    pub span: Span,
    pub name: &'a str,
}

impl<'a> VariableBinding<'a> {
    pub fn from_span(span: Span, source: &'a str) -> Self {
        Self {
            span,
            name: &source[span.0..span.1],
        }
    }
}

pub type LookupMap<'a> = HashMap<VariableBinding<'a>, usize>;

#[derive(Clone)]
pub struct Frame<'a>(Rc<RefCell<HashMap<&'a str, Option<Value<'a>>>>>);

impl<'a> Frame<'a> {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(HashMap::new())))
    }

    pub fn insert(&self, key: &'a str, value: Option<Value<'a>>) {
        self.0.borrow_mut().insert(key, value);
    }

    pub fn contains_key(&self, key: &'a str) -> bool {
        self.0.borrow().contains_key(key)
    }

    pub fn get(&self, key: &'a str) -> Result<Value<'a>, GetError> {
        self.0
            .borrow()
            .get(key)
            .map_or(Err(GetError::Undefined), |value| {
                value.clone().ok_or(GetError::Uninitalised)
            })
    }
}

impl Display for Frame<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Frame{{")?;
        for (i, (name, value)) in self.0.borrow().iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{name}: ")?;
            match value {
                None => write!(f, "Uninitalised"),
                Some(value) => write!(f, "{value}"),
            }?;
        }
        write!(f, "}}")
    }
}

impl Debug for Frame<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Frame").field(&self.0).finish()
    }
}

#[derive(Clone)]
pub struct Stack<'a> {
    current: Frame<'a>,
    children: Vec<Frame<'a>>,
}

impl<'a> Stack<'a> {
    pub fn new() -> Self {
        Self {
            current: Frame::new(),
            children: vec![],
        }
    }

    pub fn narrow(&mut self) {
        self.children.push(Frame::new());
    }

    pub fn pop(&mut self) -> Option<Frame<'a>> {
        self.children.pop()
    }

    fn get(&self, dist: usize) -> &Frame<'a> {
        if dist == self.len() {
            &self.current
        } else {
            &self.children[self.children.len() - dist - 1]
        }
    }

    fn top(&self) -> &Frame<'a> {
        self.children.last().unwrap_or(&self.current)
    }

    pub fn truncate(&mut self, count: usize) -> Option<()> {
        let size = self.children.len();
        self.children.truncate(self.children.len() - count);

        if count > size { Some(()) } else { None }
    }

    pub fn get_local(&self, name: &'a str) -> Result<Value<'a>, GetError> {
        self.top().get(name)
    }

    pub fn insert(&self, key: &'a str, value: Option<Value<'a>>) {
        self.top().insert(key, value);
    }

    pub fn insert_at(
        &self,
        dist: usize,
        key: &'a str,
        value: Option<Value<'a>>,
    ) {
        self.get(dist).insert(key, value);
    }

    pub fn get_at(
        &self,
        dist: usize,
        key: &'a str,
    ) -> Result<Value<'a>, GetError> {
        self.get(dist).get(key)
    }

    pub fn extend(&mut self, other: Self) {
        self.children.push(other.current);
        self.children.extend(other.children);
    }

    pub const fn len(&self) -> usize {
        self.children.len() + 1
    }
}

impl Debug for Stack<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "Frames: [")?;
        writeln!(f, "\t{},", self.current)?;

        for frame in &self.children {
            writeln!(f, "\t{frame},")?;
        }
        write!(f, "]}}")
    }
}

#[derive(Debug)]
pub struct Environment<'a> {
    stack: Stack<'a>,
    locals: LookupMap<'a>,
}

#[derive(Debug)]
pub enum GetError {
    Undefined,
    Uninitalised,
}

impl<'a> Environment<'a> {
    pub fn new(locals: LookupMap<'a>) -> Self {
        let env = Environment {
            locals,
            stack: Stack::new(),
        };
        define_globals(&env);
        env
    }

    pub fn narrow(&mut self) {
        self.stack.narrow();
    }

    pub fn push(&mut self, closure: Stack<'a>) {
        self.stack.extend(closure);
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }

    pub fn pop_x(&mut self, count: usize) {
        self.stack.truncate(count);
    }

    pub fn stack(&self) -> Stack<'a> {
        self.stack.clone()
    }

    pub fn insert(
        &self,
        binding: &VariableBinding<'a>,
        value: Option<Value<'a>>,
    ) {
        self.stack.insert(binding.name, value);
    }

    pub fn update(
        &self,
        binding: &VariableBinding<'a>,
        value: Value<'a>,
    ) -> Result<(), ()> {
        let distance = self.locals.get(binding);

        if let Some(dist) = distance {
            self.stack.insert_at(*dist, binding.name, Some(value));
            Ok(())
        } else if self.stack.current.contains_key(binding.name) {
            self.stack.current.insert(binding.name, Some(value));
            Ok(())
        } else {
            Err(())
        }
    }

    pub fn get(
        &self,
        binding: &VariableBinding<'a>,
    ) -> Result<Value<'a>, EvaluationError<'a>> {
        let distance = self.locals.get(binding);
        distance
            .map_or_else(
                || self.stack.current.get(binding.name),
                |dist| self.stack.get_at(*dist, binding.name),
            )
            .map_err(|err| match err {
                GetError::Undefined => UndefinedVariable(binding.clone()),
                GetError::Uninitalised => {
                    UninitialisedVariable(binding.clone())
                }
            })
    }

    pub fn get_local(&self, name: &'a str) -> Result<Value<'a>, GetError> {
        self.stack.top().get(name)
    }

    pub fn add_global(&self, name: &'a str, value: Value<'a>) {
        self.stack.current.insert(name, Some(value));
    }
}
