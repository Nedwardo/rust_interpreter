pub mod parser_error;
use crate::evaluator::environment::VariableBinding;
use crate::expressions::BinaryOperator as BinaryOp;
use crate::expressions::LogicalOperator as LogicalOp;
use crate::expressions::{
    ClassDeclaration, Expr, ExprKind, FunctionDeclaration, FunctionKind, Get,
    Statement,
};
use crate::operator_subset;
use crate::parser::parser_error::ParserError as Error;
use crate::token::{Span, Token};
use crate::token_type::KeywordToken as KT;
use crate::token_type::LiteralToken as LT;
use crate::token_type::TokenType as TT;
use crate::token_type::TokenTypeSubset;
use crate::types::Value;
use log::debug;
use log::trace;
use std::iter::Peekable;
use std::vec::IntoIter;
use std::vec::Vec;

pub const fn logical_precedence(token_type: LogicalOp) -> usize {
    match token_type {
        LogicalOp::Or => 1,
        LogicalOp::And => 2,
    }
}

pub const fn infix_precedence(token_type: BinaryOp) -> (usize, usize) {
    match token_type {
        BinaryOp::Comma => (3, 4),
        BinaryOp::EqualEqual | BinaryOp::BangEqual => (7, 8),
        BinaryOp::Less
        | BinaryOp::LessEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterEqual => (9, 10),
        BinaryOp::Plus | BinaryOp::Minus => (11, 12),
        BinaryOp::Star | BinaryOp::Slash => (13, 14),
    }
}

pub const fn tenary_precedence() -> (usize, usize) {
    (6, 5)
}

operator_subset!(Keyword, {Var, Fun, Print, If, While, For, Break, Return, Class} );

#[derive(Clone)]
struct TokenCursor {
    tokens: Peekable<IntoIter<Token>>,
    checked_tokens: Vec<TT>,
}
impl TokenCursor {
    fn new(tokens: IntoIter<Token>) -> Self {
        Self {
            tokens: tokens.peekable(),
            checked_tokens: Vec::new(),
        }
    }

    fn next(&mut self) -> Option<Token> {
        self.checked_tokens.clear();
        self.tokens.next()
    }

    fn peek(&mut self) -> Option<&Token> {
        self.tokens.peek()
    }

    fn consume_if<T>(&mut self, token: T) -> Result<Token, Error>
    where
        T: Into<TT>,
    {
        let token = token.into();
        self.checked_tokens.push(token);
        match self.tokens.peek() {
            Some(t) if t.token_kind == token => {
                self.checked_tokens.clear();
                Ok(self.next().expect("Unwrapping peeked value"))
            }
            Some(t) => Err(Error::UnexpectedToken {
                token: *t,
                expected_token_types: self.checked_tokens.clone(),
            }),
            None => Err(Error::EOFWhileExpecting(self.checked_tokens.clone())),
        }
    }

    fn consume_identifier_span(&mut self) -> Result<Span, Error> {
        debug!("Consume name");
        let token = self.consume_if(LT::Identifier)?;
        Ok(token.span)
    }

    #[allow(clippy::map_err_ignore, reason = "Error data is present in token")]
    fn peek_token_subset<Op: TokenTypeSubset>(
        &mut self,
    ) -> Result<(Op, Span), Error> {
        self.checked_tokens.extend(Op::VARIANTS);
        let token = self.tokens.peek().ok_or_else(|| {
            Error::EOFWhileExpecting(self.checked_tokens.clone())
        })?;
        Op::try_from(token.token_kind)
            .map(|op| (op, token.span))
            .map_err(|_| Error::UnexpectedToken {
                token: *token,
                expected_token_types: self.checked_tokens.clone(),
            })
    }

    fn consume_semicolon_or_eof(&mut self) -> Result<(), Error> {
        if self.peek().is_some() {
            self.consume_if(KT::Semicolon)?;
        }
        Ok(())
    }

    fn failed_to_match(&mut self) -> Error {
        match self.tokens.peek() {
            Some(token) => Error::UnexpectedToken {
                token: *token,
                expected_token_types: self.checked_tokens.clone(),
            },
            None => Error::EOFWhileExpecting(self.checked_tokens.clone()),
        }
    }
}

pub struct Parser<'a> {
    source: &'a str,
    tokens: TokenCursor,
    loop_depth: usize,
    errors: Vec<Error>,
}

pub fn parse(
    source: &str,
    tokens: Vec<Token>,
) -> Result<Vec<Statement<'_>>, Vec<Error>> {
    Parser::new(source, tokens).parse()
}

impl<'a> Parser<'a> {
    pub fn new(source: &'a str, tokens: Vec<Token>) -> Self {
        Parser {
            source,
            tokens: TokenCursor::new(tokens.into_iter()),
            loop_depth: 0,
            errors: Vec::new(),
        }
    }

    fn parse(&mut self) -> Result<Vec<Statement<'a>>, Vec<Error>> {
        let mut statements = Vec::new();
        while self.tokens.peek().is_some() {
            if let Some(statement) = self.declaration() {
                statements.push(statement);
            }
        }

        if self.errors.is_empty() {
            Ok(statements)
        } else {
            Err(self.errors.clone())
        }
    }

    fn declaration(&mut self) -> Option<Statement<'a>> {
        match self.statement() {
            Ok(statement) => Some(statement),
            Err(e) => {
                self.errors.push(e);
                self.synchronise();
                None
            }
        }
    }

    fn block(&mut self) -> Result<Statement<'a>, Error> {
        debug!("Block");
        let mut members = Vec::new();
        while let Some(next_token) = self.tokens.peek()
            && next_token.token_kind != KT::RightBrace
        {
            if let Some(statement) = self.declaration() {
                members.push(statement);
            }
        }
        self.tokens.consume_if(KT::RightBrace)?;
        Ok(Statement::Group(members))
    }

    fn statement(&mut self) -> Result<Statement<'a>, Error> {
        if self.tokens.peek().is_none() {
            return Err(Error::UnexpectedEOF("Start of statement"));
        }
        if self.tokens.consume_if(KT::LeftBrace).is_ok() {
            self.block()
        } else {
            self.keyword()
        }
    }

    fn keyword(&mut self) -> Result<Statement<'a>, Error> {
        debug!("Keyword");
        let Ok((keyword, span)) = self.tokens.peek_token_subset() else {
            let statement = self.expression(0).map(Statement::Expression)?;
            self.tokens.consume_semicolon_or_eof()?;
            return Ok(statement);
        };
        let _ = self.tokens.next();

        let statement = match keyword {
            Keyword::Class => self.class_declaration()?,
            Keyword::Var => {
                debug!("Var statement");
                let declaration = self.var_declaration()?;
                self.tokens.consume_semicolon_or_eof()?;
                declaration
            }
            Keyword::Fun => self.function_declaration(span)?,
            Keyword::Print => {
                let statement = self.expression(0).map(Statement::Print)?;
                self.tokens.consume_semicolon_or_eof()?;
                statement
            }
            Keyword::If => self.if_statement()?,
            Keyword::While => self.while_statement()?,
            Keyword::For => self.for_statement()?,
            Keyword::Break => {
                if self.loop_depth == 0 {
                    self.errors.push(Error::BreakUsedOutsideOfLoop(span));
                }
                self.tokens.consume_semicolon_or_eof()?;
                Statement::Break(span)
            }
            Keyword::Return => self.return_statement(span)?,
        };

        Ok(statement)
    }

    fn class_declaration(&mut self) -> Result<Statement<'a>, Error> {
        debug!("Class");
        let span = self.tokens.consume_identifier_span()?;
        let name = VariableBinding::from_span(span, self.source);

        let superclass = if self.tokens.consume_if(KT::Less).is_ok() {
            Some(VariableBinding::from_span(
                self.tokens.consume_identifier_span()?,
                self.source,
            ))
        } else {
            None
        };

        self.tokens.consume_if(KT::LeftBrace)?;

        let mut methods = Vec::new();
        while matches!(self.tokens.peek(), Some(t) if t.token_kind == LT::Identifier)
        {
            debug!("Eating func");
            let span = self.tokens.consume_identifier_span()?;
            let binding = VariableBinding::from_span(span, self.source);
            methods.push(self.function(binding, true)?);
        }
        self.tokens.consume_if(KT::RightBrace)?;
        Ok(Statement::Class(ClassDeclaration {
            name,
            superclass,
            methods,
        }))
    }

    fn function_declaration(
        &mut self,
        span: Span,
    ) -> Result<Statement<'a>, Error> {
        debug!("Function");
        let is_named = matches!(self.tokens.peek(), Some(t) if t.token_kind == LT::Identifier);

        if is_named {
            let span = self.tokens.consume_identifier_span()?;
            let binding = VariableBinding::from_span(span, self.source);
            self.function(binding, false).map(Statement::Function)
        } else {
            self.function(
                VariableBinding {
                    span,
                    name: "lambda",
                },
                false,
            )
            .map(Expr::lambda)
            .map(Statement::Expression)
        }
    }

    fn function(
        &mut self,
        binding: VariableBinding<'a>,
        class_function: bool,
    ) -> Result<FunctionDeclaration<'a>, Error> {
        self.tokens.consume_if(KT::LeftParen)?;

        let mut params = Vec::new();
        while let Ok(param) = self.tokens.consume_identifier_span() {
            if params.len() == 255 {
                self.errors.push(Error::TooManyArguments(binding.span));
            }
            if params.len() < 255 {
                params.push(VariableBinding::from_span(param, self.source));
            }
            if self.tokens.consume_if(KT::Comma).is_err() {
                break;
            }
        }

        self.tokens.consume_if(KT::RightParen)?;
        self.tokens.consume_if(KT::LeftBrace)?;

        let loop_depth = self.loop_depth;
        self.loop_depth = 0;
        let body = self.block()?;
        self.loop_depth = loop_depth;

        let kind = if class_function && binding.name == "init" {
            FunctionKind::custom_constructor
        } else {
            FunctionKind::lox
        };
        Ok(FunctionDeclaration {
            binding,
            params,
            body: kind(body),
        })
    }

    fn var_declaration(&mut self) -> Result<Statement<'a>, Error> {
        debug!("Declaration");
        let span = self.tokens.consume_identifier_span()?;
        let binding = VariableBinding::from_span(span, self.source);
        let expression = if self.tokens.consume_if(KT::Equal).is_ok() {
            Some(self.expression(0)?)
        } else {
            None
        };
        Ok(Statement::Declaration {
            binding,
            expression,
        })
    }

    fn if_statement(&mut self) -> Result<Statement<'a>, Error> {
        debug!("If");
        self.tokens.consume_if(KT::LeftParen)?;
        let condition = self.expression(0)?;
        self.tokens.consume_if(KT::RightParen)?;

        let true_branch = Box::new(self.statement()?);
        let false_branch = match self.tokens.consume_if(KT::Else) {
            Ok(_) => Some(Box::new(self.statement()?)),
            Err(_) => None,
        };

        Ok(Statement::If {
            condition,
            true_branch,
            false_branch,
        })
    }

    fn while_statement(&mut self) -> Result<Statement<'a>, Error> {
        trace!("While loop - condition");
        self.tokens.consume_if(KT::LeftParen)?;
        let condition = self.expression(0)?;
        self.tokens.consume_if(KT::RightParen)?;
        trace!("While loop - body");

        self.loop_depth += 1;
        let body = Box::new(self.statement()?);
        self.loop_depth -= 1;

        trace!("Finished while loop");
        Ok(Statement::While { condition, body })
    }

    fn for_statement(&mut self) -> Result<Statement<'a>, Error> {
        debug!("For");
        self.tokens.consume_if(KT::LeftParen)?;

        let mut next_token = self
            .tokens
            .peek()
            .ok_or(Error::UnexpectedEOF("For statement"))?;
        let span = next_token.span;

        let initialiser = if let Some(token) = self.tokens.peek()
            && token.token_kind == KT::Semicolon
        {
            None
        } else if self.tokens.consume_if(KT::Var).is_ok() {
            Some(self.var_declaration()?)
        } else {
            Some(self.expression(0).map(Statement::Expression)?)
        };

        self.tokens.consume_if(KT::Semicolon)?;
        debug!("For condition");

        next_token = self
            .tokens
            .peek()
            .ok_or(Error::UnexpectedEOF("For statement"))?;
        let condition = match next_token.token_kind {
            TT::Keyword(KT::Semicolon) => None,
            _ => Some(self.expression(0)?),
        };
        self.tokens.consume_if(KT::Semicolon)?;
        debug!("For increment");

        next_token = self
            .tokens
            .peek()
            .ok_or(Error::UnexpectedEOF("For statement"))?;
        let increment = match next_token.token_kind {
            TT::Keyword(KT::Semicolon) => None,
            _ => Some(self.expression(0)?),
        };
        self.tokens.consume_if(KT::RightParen)?;
        debug!("For body");

        self.loop_depth += 1;
        let body = Box::new(self.statement()?);
        self.loop_depth -= 1;

        Ok(Statement::r#for(
            initialiser,
            condition,
            increment,
            body,
            span,
        ))
    }

    fn return_statement(&mut self, span: Span) -> Result<Statement<'a>, Error> {
        let return_expr = match self
            .tokens
            .peek()
            .ok_or(Error::UnexpectedEOF("Return statement"))?
            .token_kind
        {
            TT::Keyword(KT::Semicolon) => None,
            _ => Some(self.expression(0)?),
        };

        self.tokens.consume_if(KT::Semicolon)?;

        Ok(Statement::Return {
            span,
            value: return_expr,
        })
    }

    fn expression(
        &mut self,
        current_precedence: usize,
    ) -> Result<Expr<'a>, Error> {
        debug!("Expression - {current_precedence}");
        let lhs = self.build_logical(current_precedence)?;

        if let Ok(token) = self.tokens.consume_if(KT::Equal) {
            let rhs = self.expression(current_precedence)?;

            match lhs.kind {
                ExprKind::Identifier(name) => {
                    Ok(Expr::assignment(name, Box::new(rhs), token.span))
                }
                ExprKind::Get(Get { object, target }) => {
                    Ok(Expr::set(object, target, Box::new(rhs), token.span))
                }
                _ => {
                    self.errors
                        .push(Error::InvalidAssignmentTarget(token.span));
                    Ok(lhs)
                }
            }
        } else {
            Ok(lhs)
        }
    }

    pub fn build_logical(
        &mut self,
        current_precedence: usize,
    ) -> Result<Expr<'a>, Error> {
        debug!("Logical: {:?}", self.tokens.peek());
        let mut lhs = self.build_tenary(current_precedence)?;

        while let Ok((infix, span)) = self.tokens.peek_token_subset() {
            let precedence = logical_precedence(infix);
            if precedence < current_precedence {
                break;
            }
            self.tokens.next();

            let rhs = self.build_logical(precedence)?;
            lhs = Expr::logical(Box::new(lhs), infix, Box::new(rhs), span);
        }
        Ok(lhs)
    }

    pub fn build_tenary(
        &mut self,
        current_precedence: usize,
    ) -> Result<Expr<'a>, Error> {
        debug!("Tenary");
        let mut condition = self.build_binary(current_precedence)?;

        while self
            .tokens
            .peek()
            .is_some_and(|next_token| next_token.token_kind == KT::QuestionMark)
        {
            let (l_precedence, r_precedence) = tenary_precedence();
            if l_precedence < current_precedence {
                break;
            }
            self.tokens.next();

            let truthy_branch = self.expression(r_precedence)?;
            self.tokens.consume_if(KT::Colon)?;
            let falsy_branch = self.expression(r_precedence)?;
            condition = Expr::tenary(
                Box::new(condition),
                Box::new(truthy_branch),
                Box::new(falsy_branch),
            );
        }

        Ok(condition)
    }

    pub fn build_binary(
        &mut self,
        current_precedence: usize,
    ) -> Result<Expr<'a>, Error> {
        debug!("Binary");
        let mut lhs = self.parse_prefix()?;

        while let Ok((infix, span)) = self.tokens.peek_token_subset() {
            let (l_precedence, r_precedence) = infix_precedence(infix);
            if l_precedence < current_precedence {
                break;
            }
            self.tokens.next();

            let rhs = self.build_binary(r_precedence)?;
            lhs = Expr::binary(Box::new(lhs), infix, Box::new(rhs), span);
        }
        Ok(lhs)
    }

    pub fn parse_prefix(&mut self) -> Result<Expr<'a>, Error> {
        debug!("Prefix");

        if let Ok((unary_op, span)) = self.tokens.peek_token_subset() {
            self.tokens.next();
            let expr = Box::new(self.parse_prefix()?);
            return Ok(Expr::unary(unary_op, expr, span));
        }

        let mut expr = if let Ok(expr) = self.parse_value() {
            expr
        } else if self.tokens.consume_if(KT::LeftParen).is_ok() {
            let inner = self.expression(0)?;
            let token = self.tokens.consume_if(KT::RightParen)?;
            Expr::grouping(Box::new(inner), token.span)
        } else if let Ok(token) = self.tokens.consume_if(KT::Fun) {
            Expr::lambda(self.function(
                VariableBinding {
                    span: token.span,
                    name: "lambda",
                },
                false,
            )?)
        } else {
            return Err(self.tokens.failed_to_match());
        };

        loop {
            if self.tokens.consume_if(KT::LeftParen).is_ok() {
                expr = self.build_call(expr)?;
            } else if self.tokens.consume_if(KT::Dot).is_ok() {
                let span = self.tokens.consume_identifier_span()?;
                let binding = VariableBinding::from_span(span, self.source);
                expr = Expr::get(Box::new(expr), binding);
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_value(&mut self) -> Result<Expr<'a>, Error> {
        debug!("Value");
        if let Ok(span) = self.tokens.consume_identifier_span() {
            let identifier = &self.source[span.0..span.1];
            Ok(Expr::identifier(identifier, span))
        } else if let Ok(token) = self.tokens.consume_if(KT::This) {
            Ok(Expr::this(token.span))
        } else if let Ok(token) = self.tokens.consume_if(KT::Super) {
            let span = token.span;
            self.tokens.consume_if(KT::Dot)?;
            let target_span = self.tokens.consume_identifier_span()?;
            let target_binding = VariableBinding {
                span: target_span,
                name: &self.source[target_span.0..target_span.1],
            };

            Ok(Expr::super_expr(span, target_binding))
        } else {
            self.parse_literal()
        }
    }

    fn parse_literal(&mut self) -> Result<Expr<'a>, Error> {
        if let Ok(token) = self.tokens.consume_if(LT::String) {
            let sub_string = &self.source[token.span.0 + 1..token.span.1 - 1];
            Ok(Expr::literal(
                Value::String(sub_string.to_owned()),
                token.span,
            ))
        } else if let Ok(token) = self.tokens.consume_if(KT::True) {
            Ok(Expr::literal(Value::Boolean(true), token.span))
        } else if let Ok(token) = self.tokens.consume_if(KT::False) {
            Ok(Expr::literal(Value::Boolean(false), token.span))
        } else if let Ok(token) = self.tokens.consume_if(KT::Nil) {
            Ok(Expr::literal(Value::Nil, token.span))
        } else if let Ok(token) = self.tokens.consume_if(LT::Number) {
            let sub_string = &self.source[token.span.0..token.span.1];
            sub_string.parse::<f64>().map_or_else(
                |_e| {
                    self.errors.push(Error::NotANumber(token.span));
                    Ok(Expr::literal(Value::Nil, token.span))
                },
                |v| Ok(Expr::literal(Value::Number(v), token.span)),
            )
        } else {
            let error = match self.tokens.peek() {
                Some(token) => Error::UnexpectedToken {
                    token: *token,
                    expected_token_types: self.tokens.checked_tokens.clone(),
                },
                None => Error::UnexpectedEOF("Value"),
            };
            Err(error)
        }
    }

    fn build_call(&mut self, callee: Expr<'a>) -> Result<Expr<'a>, Error> {
        debug!("Call");
        let mut arguments: Vec<Expr<'a>> = Vec::new();

        while let Some(next) = self.tokens.peek()
            && next.token_kind != KT::RightParen
        {
            let arg = self.expression(5)?;

            if arguments.len() == 254 {
                self.errors.push(Error::TooManyArguments(
                    arguments[arguments.len() - 1].span,
                ));
            }
            if arguments.len() < 255 {
                arguments.push(arg);
            }
            if self.tokens.consume_if(KT::Comma).is_err() {
                break;
            }
        }

        self.tokens.consume_if(KT::RightParen)?;

        Ok(Expr::call(Box::new(callee), arguments))
    }

    fn synchronise(&mut self) {
        debug!("Synchronising {:?}", self.tokens.peek());
        while let Some(token) = self.tokens.next() {
            if token.token_kind == KT::Semicolon {
                break;
            }
            if self.tokens.peek().is_some_and(|next_token| {
                [
                    TT::Keyword(KT::RightBrace),
                    TT::Keyword(KT::Class),
                    TT::Keyword(KT::Fun),
                    TT::Keyword(KT::Var),
                    TT::Keyword(KT::For),
                    TT::Keyword(KT::If),
                    TT::Keyword(KT::While),
                    TT::Keyword(KT::Print),
                    TT::Keyword(KT::Return),
                    TT::Keyword(KT::Break),
                ]
                .contains(&next_token.token_kind)
            }) {
                break;
            }
        }
    }
}
