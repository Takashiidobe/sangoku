use std::path::PathBuf;

use miette::Diagnostic;
use rustc_span::Span;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, CodegenError>;

#[derive(Debug, Error, Diagnostic)]
pub enum CodegenError {
    #[error("only targets z80/lr35902 (got `{arch}`)")]
    #[diagnostic(code(sm83::init::unsupported_arch))]
    UnsupportedArch { arch: String },

    #[error("incremental compilation is not supported")]
    #[diagnostic(code(sm83::init::incremental_unsupported))]
    IncrementalUnsupported,

    #[error("unknown -Cllvm-args option `{arg}`")]
    #[diagnostic(code(sm83::init::unknown_llvm_arg), help("expected `dump-mir=<path>`"))]
    UnknownLlvmArg { arg: String },

    #[error("statics are not supported yet")]
    #[diagnostic(code(sm83::codegen::unsupported_static))]
    UnsupportedStatic { span: Span },

    #[error("global_asm! is not supported yet")]
    #[diagnostic(code(sm83::codegen::unsupported_global_asm))]
    UnsupportedGlobalAsm,

    #[error("unsupported type `{ty}`")]
    #[diagnostic(
        code(sm83::lower::unsupported_type),
        help("currently only `bool`, `u8`/`i8`, and `u16`/`i16` are supported")
    )]
    UnsupportedType { span: Span, ty: String },

    #[error("unsupported statement")]
    #[diagnostic(code(sm83::lower::unsupported_statement))]
    UnsupportedStatement { span: Span },

    #[error("unsupported rvalue `{kind}`")]
    #[diagnostic(code(sm83::lower::unsupported_rvalue))]
    UnsupportedRvalue { span: Span, kind: &'static str },

    #[error("unsupported terminator `{kind}`")]
    #[diagnostic(code(sm83::lower::unsupported_terminator))]
    UnsupportedTerminator { span: Span, kind: &'static str },

    #[error("unsupported place projection: {detail}")]
    #[diagnostic(code(sm83::lower::unsupported_place_projection))]
    UnsupportedPlaceProjection { span: Span, detail: String },

    #[error("could not evaluate constant")]
    #[diagnostic(code(sm83::lower::const_eval))]
    ConstEval { span: Span },

    #[error("egglog optimization failed: {detail}")]
    #[diagnostic(code(sm83::egraph::failed))]
    Egglog { detail: String },

    #[error("register allocation failed: {detail}")]
    #[diagnostic(code(sm83::regalloc::failed))]
    Regalloc { detail: String },

    #[error("failed to write `{path}`: {source}")]
    #[diagnostic(code(sm83::io::write))]
    WriteFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl CodegenError {
    pub fn span(&self) -> Option<Span> {
        match self {
            Self::UnsupportedStatic { span }
            | Self::UnsupportedType { span, .. }
            | Self::UnsupportedStatement { span }
            | Self::UnsupportedRvalue { span, .. }
            | Self::UnsupportedTerminator { span, .. }
            | Self::UnsupportedPlaceProjection { span, .. }
            | Self::ConstEval { span } => Some(*span),
            Self::UnsupportedArch { .. }
            | Self::IncrementalUnsupported
            | Self::UnknownLlvmArg { .. }
            | Self::UnsupportedGlobalAsm
            | Self::Egglog { .. }
            | Self::Regalloc { .. }
            | Self::WriteFile { .. } => None,
        }
    }
}
