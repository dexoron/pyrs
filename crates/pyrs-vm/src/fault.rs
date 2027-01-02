// SPDX-License-Identifier: GPL-3.0-or-later
use pyrs_bytecode::Span;
use std::{fmt, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Exception,
    BaseException,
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
            "BaseException" => Self::BaseException,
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
            || handler == Self::BaseException
            || (handler == Self::Exception && self != Self::BaseException)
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
        Fault::Python(Exception::new(self, message.into()))
    }
}

#[derive(Clone)]
pub(super) struct TraceFrame {
    pub function: String,
    pub span: Span,
}

#[derive(Clone)]
pub(super) struct Exception {
    pub data: Rc<ExceptionData>,
    trace: Rc<Trace>,
}

#[derive(Clone, Default)]
struct Trace {
    frames: Vec<TraceFrame>,
    parent: Option<Exception>,
    explicit: bool,
}

pub(super) struct ExceptionData {
    pub kind: Kind,
    pub message: String,
}

impl std::ops::Deref for Exception {
    type Target = ExceptionData;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl Exception {
    pub fn new(kind: Kind, message: String) -> Self {
        Self {
            data: Rc::new(ExceptionData { kind, message }),
            trace: Rc::new(Trace::default()),
        }
    }

    pub fn record(&mut self, frame: TraceFrame) {
        Rc::make_mut(&mut self.trace).frames.push(frame);
    }

    pub fn set_cause(&mut self, cause: Option<Exception>) {
        let trace = Rc::make_mut(&mut self.trace);
        trace.parent = cause;
        trace.explicit = true;
    }

    pub fn set_context(&mut self, active: &Exception) {
        if !self.trace.explicit && !Rc::ptr_eq(&self.data, &active.data) {
            Rc::make_mut(&mut self.trace).parent = Some(active.clone());
        }
    }

    fn summary(&self) -> String {
        if self.message.is_empty() {
            format!("{:?}", self.kind)
        } else {
            format!("{:?}: {}", self.kind, self.message)
        }
    }
}

pub(super) enum Fault {
    Python(Exception),
    Propagate(Exception),
    Unsupported(String),
    System(&'static str),
}

impl Fault {
    pub fn diagnostic(&self, filename: &str, source: &str) -> String {
        use std::fmt::Write;
        let Self::Python(exception) = self else {
            return self.to_string();
        };
        let lines: Vec<_> = source.lines().collect();
        let mut chain = vec![exception];
        let mut current = exception;
        while let Some(parent) = &current.trace.parent {
            chain.push(parent);
            current = parent;
        }
        let mut text = String::new();
        for error in chain.into_iter().rev() {
            if !text.is_empty() {
                let relation = if error.trace.explicit {
                    "The above exception was the direct cause of the following exception:"
                } else {
                    "During handling of the above exception, another exception occurred:"
                };
                let _ = write!(text, "\n\n{relation}\n\n");
            }
            if !error.trace.frames.is_empty() {
                text.push_str("Traceback (most recent call last):\n");
            }
            for frame in error.trace.frames.iter().rev() {
                let span = frame.span;
                let _ = writeln!(
                    text,
                    "  File \"{filename}\", line {}, in {}",
                    span.line, frame.function
                );
                if let Some(line) = lines.get(span.line - 1) {
                    let trimmed = line.trim_start();
                    let indent = line.len() - trimmed.len();
                    let _ = writeln!(text, "    {trimmed}");
                    let end = if span.line == span.end_line {
                        span.end_column
                    } else {
                        line.len()
                    };
                    if let (Some(prefix), Some(expression)) =
                        (line.get(indent..span.column), line.get(span.column..end))
                    {
                        let padding: String = prefix
                            .chars()
                            .map(|ch| if ch == '\t' { '\t' } else { ' ' })
                            .collect();
                        let _ = writeln!(
                            text,
                            "    {padding}{}",
                            "^".repeat(expression.chars().count().max(1))
                        );
                    }
                }
            }
            text.push_str(&error.summary());
        }
        text
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Python(e) | Self::Propagate(e) => out.write_str(&e.summary()),
            Self::Unsupported(message) => write!(out, "NotImplementedError: {message}"),
            Self::System(message) => write!(out, "SystemError: {message}"),
        }
    }
}
