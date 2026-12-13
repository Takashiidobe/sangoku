#![feature(rustc_private)]

extern crate rustc_abi;
extern crate rustc_codegen_ssa;
extern crate rustc_data_structures;
extern crate rustc_errors;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_structures;
extern crate rustc_target;

#[allow(unused_extern_crates)]
extern crate rustc_driver;

mod egraph;
mod emit;
mod error;
mod ir;
mod lower;
mod regalloc;
mod rvsdg;

use std::any::Any;
use std::path::{Path, PathBuf};

use rustc_codegen_ssa::back::write::produce_final_output_artifacts;
use rustc_codegen_ssa::traits::CodegenBackend;
use rustc_codegen_ssa::{CompiledModule, CompiledModules, CrateInfo, ModuleKind, TargetConfig};
use rustc_middle::dep_graph::WorkProductMap;
use rustc_middle::mono::MonoItem;
use rustc_middle::ty::TyCtxt;
use rustc_session::config::{OutputFilenames, OutputType};
use rustc_session::{CodegenBackendInit, EarlySession, IncrCompSession, Session};
use rustc_structures::CrateType;
use rustc_target::spec::Arch;

use crate::error::{CodegenError, Result};

#[derive(Default)]
pub struct Sm83CodegenBackend {
    mir_dump: Option<PathBuf>,
}

// A bare `CompiledModules` makes rustc skip `join_codegen` as if this were a check build.
struct Codegened(CompiledModules);

impl Sm83CodegenBackend {
    fn try_init(&mut self, sess: &EarlySession) -> Result<()> {
        match &sess.target.arch {
            Arch::Other(arch) if arch == "z80" => {}
            other => {
                return Err(CodegenError::UnsupportedArch {
                    arch: other.desc().to_string(),
                });
            }
        }
        if sess.opts.incremental.is_some() {
            return Err(CodegenError::IncrementalUnsupported);
        }
        for arg in &sess.opts.cg.llvm_args {
            match arg.split_once('=') {
                Some(("dump-mir", path)) => self.mir_dump = Some(PathBuf::from(path)),
                _ => return Err(CodegenError::UnknownLlvmArg { arg: arg.clone() }),
            }
        }
        Ok(())
    }
}

impl CodegenBackend for Sm83CodegenBackend {
    fn name(&self) -> &'static str {
        "sm83"
    }

    fn init(&mut self, sess: &EarlySession) -> CodegenBackendInit {
        if let Err(err) = self.try_init(sess) {
            report_early_error(sess, &err);
        }
        CodegenBackendInit::default()
    }

    fn target_config(&self, _sess: &EarlySession) -> TargetConfig {
        TargetConfig {
            internal_target_features: Default::default(),
            has_reliable_f16: false,
            has_reliable_f16_math: false,
            has_reliable_f16b: false,
            has_reliable_f128: false,
            has_reliable_f128_math: false,
        }
    }

    fn supported_crate_types(&self, _sess: &Session) -> Vec<CrateType> {
        vec![CrateType::Rlib, CrateType::StaticLib]
    }

    fn target_cpu(&self, sess: &Session) -> String {
        sess.opts
            .cg
            .target_cpu
            .clone()
            .unwrap_or_else(|| sess.target.cpu.to_string())
    }

    fn codegen_crate<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Box<dyn Any> {
        let modules = try_codegen_crate(tcx, self.mir_dump.as_deref())
            .unwrap_or_else(|err| report_error(tcx, &err));
        Box::new(Codegened(modules))
    }

    fn join_codegen(
        &self,
        ongoing_codegen: Box<dyn Any>,
        sess: &Session,
        _incr_comp_session: Option<&IncrCompSession>,
        outputs: &OutputFilenames,
        _crate_info: &CrateInfo,
    ) -> (CompiledModules, WorkProductMap) {
        let Codegened(modules) = *ongoing_codegen.downcast::<Codegened>().unwrap();
        produce_final_output_artifacts(sess, &modules, outputs);
        (modules, WorkProductMap::default())
    }
}

fn report_early_error(sess: &EarlySession, err: &CodegenError) -> ! {
    let mut diag = sess
        .dcx()
        .struct_fatal(format!("rustc_codegen_sm83: {err}"));
    if let Some(help) = miette::Diagnostic::help(err) {
        diag.help(help.to_string());
    }
    diag.emit();
    rustc_errors::FatalError.raise()
}

fn report_error(tcx: TyCtxt<'_>, err: &CodegenError) -> ! {
    let msg = format!("rustc_codegen_sm83: {err}");
    let mut diag = match err.span() {
        Some(span) => tcx.dcx().struct_span_fatal(span, msg),
        None => tcx.dcx().struct_fatal(msg),
    };
    if let Some(help) = miette::Diagnostic::help(err) {
        diag.help(help.to_string());
    }
    diag.emit();
    rustc_errors::FatalError.raise()
}

fn write_file(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    std::fs::write(path, contents).map_err(|source| CodegenError::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}

fn try_codegen_crate(tcx: TyCtxt<'_>, mir_dump: Option<&Path>) -> Result<CompiledModules> {
    let outputs = tcx.output_filenames(());
    let want_asm = tcx
        .sess
        .opts
        .output_types
        .contains_key(&OutputType::Assembly);
    let want_obj = tcx.sess.opts.output_types.contains_key(&OutputType::Object);
    let mut modules = Vec::new();
    let mut mir_text = String::new();

    let partitioning = tcx.collect_and_partition_mono_items(());
    let collected_fns: std::collections::HashSet<String> = partitioning
        .codegen_units
        .iter()
        .flat_map(|cgu| cgu.items_in_deterministic_order(tcx))
        .filter_map(|(item, _)| match item {
            MonoItem::Fn(inst) => Some(format!("__rust_{}", tcx.symbol_name(inst).name)),
            _ => None,
        })
        .collect();

    for cgu in partitioning.codegen_units {
        let mut funcs = Vec::new();
        let mut statics: Vec<emit::StaticItem> = Vec::new();
        let mut const_allocs = std::collections::BTreeMap::new();
        let cgu_prefix: String = cgu
            .name()
            .as_str()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        for (item, _) in cgu.items_in_deterministic_order(tcx) {
            match item {
                MonoItem::Fn(instance) => {
                    let func_ir = ir::lower_mir(
                        tcx,
                        instance,
                        &cgu_prefix,
                        &mut const_allocs,
                        &collected_fns,
                    )?;
                    mir_text.push_str(&format!(
                        "// symbol: {}\n{}\n",
                        func_ir.symbol, func_ir.mir_text
                    ));
                    let rvsdg = rvsdg::func_ir_to_rvsdg(&func_ir);
                    let opt_rvsdg = egraph::optimize(rvsdg)?;
                    let opt_ir =
                        rvsdg::rvsdg_to_func_ir(&opt_rvsdg, &func_ir.symbol, &func_ir.mir_text);
                    let lowered = lower::lower_func(&opt_ir)?;
                    let allocated = regalloc::allocate(lowered)?;
                    funcs.push(allocated);
                }
                MonoItem::Static(def_id) => {
                    let sym = format!(
                        "__rust_{}",
                        tcx.symbol_name(rustc_middle::ty::Instance::mono(tcx, def_id))
                            .name
                    );
                    let item = match tcx.eval_static_initializer(def_id) {
                        Ok(alloc) => ir::static_item(
                            tcx,
                            &cgu_prefix,
                            &mut const_allocs,
                            sym,
                            alloc.inner(),
                        )?,
                        Err(_) => emit::StaticItem {
                            sym,
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                    };
                    statics.push(item);
                }
                MonoItem::GlobalAsm(_) => {}
            }
        }
        statics.extend(const_allocs.into_values());

        let name = cgu.name().to_string();
        let object = if want_obj {
            let path = outputs.temp_path_for_cgu(OutputType::Object, &name);
            emit::write_object(&funcs, &path)?;
            Some(path)
        } else {
            None
        };

        let assembly = if want_asm {
            let path = outputs.temp_path_for_cgu(OutputType::Assembly, &name);
            write_file(&path, emit::assembly_text(&funcs, &statics))?;
            Some(path)
        } else {
            None
        };

        modules.push(CompiledModule {
            name,
            kind: ModuleKind::Regular,
            object,
            global_asm_object: None,
            dwarf_object: None,
            bytecode: None,
            assembly,
            llvm_ir: None,
        });
    }

    if let Some(path) = mir_dump {
        write_file(path, mir_text)?;
    }

    Ok(CompiledModules {
        modules,
        allocator_module: None,
    })
}

#[unsafe(no_mangle)]
pub fn __rustc_codegen_backend() -> Box<dyn CodegenBackend> {
    Box::new(Sm83CodegenBackend::default())
}
