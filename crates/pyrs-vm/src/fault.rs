// SPDX-License-Identifier: GPL-3.0-or-later
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Exception,
    ArithmeticError,
    ZeroDivisionError,
    OverflowError,
    LookupError,
    KeyError,
    IndexError,
    StopIteration,
    ImportError,
    NameError,
    UnboundLocalError,
    RuntimeError,
    RecursionError,
    ValueError,
    TypeError,
    MemoryError,
    OSError,
    JSONDecodeError,
    PatternError,
}

impl Kind {
    pub fn builtin(name: &str) -> Option<Self> {
        Some(match name {
            "Exception" => Self::Exception,
            "ArithmeticError" => Self::ArithmeticError,
            "ZeroDivisionError" => Self::ZeroDivisionError,
            "OverflowError" => Self::OverflowError,
            "LookupError" => Self::LookupError,
            "KeyError" => Self::KeyError,
            "IndexError" => Self::IndexError,
            "StopIteration" => Self::StopIteration,
            "ImportError" => Self::ImportError,
            "NameError" => Self::NameError,
            "UnboundLocalError" => Self::UnboundLocalError,
            "RuntimeError" => Self::RuntimeError,
            "RecursionError" => Self::RecursionError,
            "ValueError" => Self::ValueError,
            "TypeError" => Self::TypeError,
            "MemoryError" => Self::MemoryError,
            "OSError" => Self::OSError,
            _ => return None,
        })
    }

    pub fn matches(self, handler: Self) -> bool {
        self == handler
            || handler == Self::Exception
            || matches!(
                (self, handler),
                (
                    Self::ZeroDivisionError | Self::OverflowError,
                    Self::ArithmeticError
                ) | (Self::KeyError | Self::IndexError, Self::LookupError)
                    | (Self::UnboundLocalError, Self::NameError)
                    | (Self::RecursionError, Self::RuntimeError)
                    | (Self::JSONDecodeError, Self::ValueError)
            )
    }

    pub fn error(self, message: impl Into<String>) -> Fault {
        Fault::Python(Exception {
            kind: self,
            message: message.into(),
        })
    }
}

#[derive(Clone)]
pub(super) struct Exception {
    pub kind: Kind,
    pub message: String,
}

pub(super) enum Fault {
    Python(Exception),
    Unsupported(String),
    System(&'static str),
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Python(e) if e.message.is_empty() => write!(out, "{:?}", e.kind),
            Self::Python(e) => write!(out, "{:?}: {}", e.kind, e.message),
            Self::Unsupported(message) => write!(out, "NotImplementedError: {message}"),
            Self::System(message) => write!(out, "SystemError: {message}"),
        }
    }
}
