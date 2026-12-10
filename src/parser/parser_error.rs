use crate::error_utils::StageError;
use crate::token::{Span, Token};
use crate::token_type::TokenType;

#[must_use]
#[derive(Debug, Clone)]
pub enum ParserError {
    UnexpectedToken {
        token: Token,
        expected_token_types: Vec<TokenType>,
    },
    InvalidAssignmentTarget(Span),
    EOFWhileExpecting(Vec<TokenType>),
    UnexpectedEOF(&'static str),
    TooManyArguments(Span),
    NotANumber(Span),
    BreakUsedOutsideOfLoop(Span),
}

impl ParserError {
    const fn span(&self) -> Option<Span> {
        match self {
            Self::UnexpectedToken {
                token: Token { span, .. },
                ..
            }
            | Self::InvalidAssignmentTarget(span)
            | Self::TooManyArguments(span)
            | Self::NotANumber(span)
            | Self::BreakUsedOutsideOfLoop(span) => Some(*span),

            Self::UnexpectedEOF(..) | Self::EOFWhileExpecting(..) => None,
        }
    }

    fn message(&self) -> String {
        match self {
            Self::UnexpectedToken {
                token: Token { token_kind, .. },
                expected_token_types,
                ..
            } => format!(
                "Unexpected Token: Expected one of: {}, found {token_kind}",
                expected_token_types
                    .iter()
                    .map(|c| format!("'{c}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::InvalidAssignmentTarget(..) => {
                "Invalid assignment target".to_owned()
            }
            Self::EOFWhileExpecting(expected_token_types) => {
                format!("Found EOF while expecting {expected_token_types:?}")
            }
            Self::UnexpectedEOF(expected) => {
                format!("Unexpected EOF, while parsing {expected}")
            }
            Self::TooManyArguments(..) => {
                "Can't have more than 254 arguments.".to_owned()
            }
            Self::NotANumber(..) => "Value is not a number".to_owned(),
            Self::BreakUsedOutsideOfLoop(..) => {
                "Break can only be used inside of loops".to_owned()
            }
        }
    }
}

impl From<ParserError> for StageError {
    fn from(val: ParserError) -> Self {
        Self {
            span: val.span(),
            message: val.message(),
            stage: "Parsing",
            children: Vec::new(),
        }
    }
}
