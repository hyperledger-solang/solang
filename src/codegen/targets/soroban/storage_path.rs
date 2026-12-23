// SPDX-License-Identifier: Apache-2.0

use super::encoding::{soroban_decode_arg, soroban_encode_arg};
use super::map::{is_true, map_del, map_get, map_get_or_default, map_has, map_put};
use super::{soroban_default_handle, soroban_field_index_val};
use crate::codegen::cfg::{ControlFlowGraph, Instr, InternalCallTy};
use crate::codegen::expression::expression;
use crate::codegen::interface::TargetCodegen;
use crate::codegen::vartable::Vartable;
use crate::codegen::Options;
use crate::codegen::{Expression, HostFunctions};
use crate::sema::ast;
use crate::sema::ast::{Function, Namespace, RetrieveType, Type};
use num_bigint::BigInt;
use solang_parser::pt;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Idx {
    Field(usize),
    Array(Box<Expression>),
    Map {
        key: Box<Expression>,
        key_ty: Box<Type>,
        val_ty: Box<Type>,
    },
    /// An already-encoded index/key `Val`, treated as a vec step. Produced when a
    /// descriptor key is decoded back into a `Loc` and fed through the static path
    /// model without re-casting or a field-number lookup.
    #[allow(dead_code)] // constructed by the pipeline-rooting phase (descriptor → Loc)
    Raw(Box<Expression>),
}

#[derive(Debug, Clone)]
pub(crate) struct Loc {
    pub root_key: Expression,
    pub idxs: Vec<Idx>,
}

pub(crate) fn is_array_descent(array_ty: &Type) -> bool {
    match array_ty {
        Type::StorageRef(_, inner) => matches!(inner.as_ref(), Type::Array(..) | Type::Slice(_)),
        _ => false,
    }
}

pub(crate) fn is_map_descent(array_ty: &Type) -> bool {
    matches!(array_ty, Type::StorageRef(_, inner) if matches!(inner.as_ref(), Type::Mapping(_)))
}

fn map_key_val_ty(array_ty: &Type) -> (Type, Type) {
    match array_ty {
        Type::StorageRef(_, inner) => match inner.as_ref() {
            Type::Mapping(m) => ((*m.key).clone(), (*m.value).clone()),
            _ => unreachable!("map_key_val_ty: not a mapping"),
        },
        _ => unreachable!("map_key_val_ty: not a storage ref"),
    }
}

pub(crate) fn is_descent_storage_expr(e: &ast::Expression) -> bool {
    match e {
        // A bare storage-ref local/parameter (`uint[] storage x`). Rooted-at-a-ref
        // `Subscript`/`StructMember` already match the arms below because their
        // `array_ty`/`ty` carry `StorageRef`.
        ast::Expression::Variable { ty, .. } => matches!(ty, Type::StorageRef(..)),
        ast::Expression::StructMember { ty, .. } => ty.is_contract_storage(),
        ast::Expression::Subscript { array_ty, .. } => {
            is_array_descent(array_ty) || is_map_descent(array_ty)
        }
        _ => false,
    }
}

pub(crate) fn root_storage_type(expr: &ast::Expression, ns: &Namespace) -> Option<pt::StorageType> {
    match expr {
        ast::Expression::StorageVariable {
            var_no,
            contract_no,
            ..
        } => ns.contracts[*contract_no]
            .variables
            .get(*var_no)
            .and_then(|v| v.storage_type.clone()),
        ast::Expression::StructMember { expr: inner, .. }
        | ast::Expression::Subscript { array: inner, .. } => root_storage_type(inner, ns),
        // A storage-ref local/parameter roots the path; Phase 1 treats it as persistent
        // (`None` and `Some(Persistent)` are identical in emit — see `storage_type_to_int`).
        // The runtime durability tag lives in the descriptor for Phase 2.
        ast::Expression::Variable { ty, .. } if matches!(ty, Type::StorageRef(..)) => {
            Some(pt::StorageType::Persistent(None))
        }
        _ => None,
    }
}

pub(crate) fn lower_storage_lvalue(
    left: &ast::Expression,
    cfg: &mut ControlFlowGraph,
    contract_no: usize,
    func: Option<&Function>,
    ns: &Namespace,
    vartab: &mut Vartable,
    opt: &Options,
    target: &dyn TargetCodegen,
) -> Expression {
    match left {
        ast::Expression::StructMember {
            loc,
            ty,
            expr: var,
            field,
        } if ty.is_contract_storage() => {
            let inner = lower_storage_lvalue(var, cfg, contract_no, func, ns, vartab, opt, target);
            Expression::StructMember {
                loc: *loc,
                ty: ty.clone(),
                expr: Box::new(inner),
                member: *field,
            }
        }
        ast::Expression::Subscript {
            loc,
            ty,
            array_ty,
            array,
            index,
        } if is_array_descent(array_ty) => {
            let inner =
                lower_storage_lvalue(array, cfg, contract_no, func, ns, vartab, opt, target);
            let idx = expression(index, cfg, contract_no, func, ns, vartab, opt, target)
                .cast(&Type::Uint(64), ns);
            Expression::Subscript {
                loc: *loc,
                ty: ty.clone(),
                array_ty: array_ty.clone(),
                expr: Box::new(inner),
                index: Box::new(idx),
            }
        }
        ast::Expression::Subscript {
            loc,
            ty,
            array_ty,
            array,
            index,
        } if is_map_descent(array_ty) => {
            let inner =
                lower_storage_lvalue(array, cfg, contract_no, func, ns, vartab, opt, target);
            let key = expression(index, cfg, contract_no, func, ns, vartab, opt, target);
            Expression::Subscript {
                loc: *loc,
                ty: ty.clone(),
                array_ty: array_ty.clone(),
                expr: Box::new(inner),
                index: Box::new(key),
            }
        }
        _ => expression(left, cfg, contract_no, func, ns, vartab, opt, target),
    }
}

pub(crate) fn lower_storage_path(
    container: &ast::Expression,
    cfg: &mut ControlFlowGraph,
    contract_no: usize,
    func: Option<&Function>,
    ns: &Namespace,
    vartab: &mut Vartable,
    opt: &Options,
    target: &dyn TargetCodegen,
) -> (Expression, Loc, Option<pt::StorageType>) {
    let storage_type = root_storage_type(container, ns);
    let dest = lower_storage_lvalue(container, cfg, contract_no, func, ns, vartab, opt, target);
    let mut path = peel(&dest);
    hoist_indices(&mut path, cfg, vartab);
    (dest, path, storage_type)
}

/// Root a storage access into a [`StorageLoc`]: either a static `Loc` (today's
/// path model) or a runtime `Descriptor` when the path bottoms out at a
/// descriptor-backed storage-ref variable (registered in `vartab.descriptor_refs`
/// by the construction phase). The suffix is the statically-known chain collected
/// at the use site (`.field`, `[i]`) beyond the ref variable.
///
/// Until construction populates `descriptor_refs`, this always returns `Static`,
/// so it is behaviourally identical to [`lower_storage_path`].
pub(crate) fn lower_storage_loc(
    container: &ast::Expression,
    cfg: &mut ControlFlowGraph,
    contract_no: usize,
    func: Option<&Function>,
    ns: &Namespace,
    vartab: &mut Vartable,
    opt: &Options,
    target: &dyn TargetCodegen,
) -> (Expression, StorageLoc, Option<pt::StorageType>) {
    let storage_type = root_storage_type(container, ns);
    let dest = lower_storage_lvalue(container, cfg, contract_no, func, ns, vartab, opt, target);
    let mut path = peel(&dest);
    hoist_indices(&mut path, cfg, vartab);

    if let Expression::Variable { var_no, ty, .. } = &path.root_key {
        if matches!(ty, Type::StorageRef(..)) && vartab.descriptor_refs.contains(var_no) {
            let handle = path.root_key.clone();
            return (
                dest,
                StorageLoc::Descriptor {
                    handle,
                    suffix: path.idxs,
                },
                storage_type,
            );
        }
    }

    (dest, StorageLoc::Static(path), storage_type)
}

/// Load the pointee handle for a [`StorageLoc`] (no map-default handling on the
/// static path — mirrors a bare `path_load`).
pub(crate) fn storage_loc_load(
    sloc: &StorageLoc,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    match sloc {
        StorageLoc::Static(loc) => path_load(loc, storage_type, cfg, vartab, ns),
        StorageLoc::Descriptor { handle, suffix } => {
            desc_load(handle.clone(), suffix, cfg, vartab, ns)
        }
    }
}

/// Load a value for a [`StorageLoc`], honoring absent map keys (static path uses
/// `path_load_map` when the path crosses a mapping; the descriptor path always
/// resolves absent keys to their carried default).
pub(crate) fn storage_loc_load_value(
    sloc: &StorageLoc,
    value_ty: &Type,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    match sloc {
        StorageLoc::Static(loc) => {
            if loc.idxs.iter().any(|i| matches!(i, Idx::Map { .. })) {
                path_load_map(loc, value_ty, storage_type, cfg, vartab, ns)
            } else {
                path_load(loc, storage_type, cfg, vartab, ns)
            }
        }
        StorageLoc::Descriptor { handle, suffix } => {
            desc_load(handle.clone(), suffix, cfg, vartab, ns)
        }
    }
}

/// Store a pointee back for a [`StorageLoc`] (the zipper rebuild).
pub(crate) fn storage_loc_store(
    sloc: &StorageLoc,
    value: Expression,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) {
    match sloc {
        StorageLoc::Static(loc) => path_store(loc, value, storage_type, cfg, vartab, ns),
        StorageLoc::Descriptor { handle, suffix } => {
            desc_store(handle.clone(), suffix, value, cfg, vartab, ns)
        }
    }
}

pub(crate) fn peel(expr: &Expression) -> Loc {
    let mut idxs_rev: Vec<Idx> = Vec::new();
    let mut cur = expr;

    loop {
        match cur {
            Expression::StructMember {
                expr: inner,
                member,
                ty,
                ..
            } if ty.is_contract_storage() => {
                idxs_rev.push(Idx::Field(*member));
                cur = inner;
            }
            Expression::Subscript {
                expr: inner,
                index,
                array_ty,
                ..
            } if is_array_descent(array_ty) => {
                idxs_rev.push(Idx::Array(index.clone()));
                cur = inner;
            }
            Expression::Subscript {
                expr: inner,
                index,
                array_ty,
                ..
            } if is_map_descent(array_ty) => {
                let (key_ty, val_ty) = map_key_val_ty(array_ty);
                idxs_rev.push(Idx::Map {
                    key: index.clone(),
                    key_ty: Box::new(key_ty),
                    val_ty: Box::new(val_ty),
                });
                cur = inner;
            }
            _ => break,
        }
    }
    idxs_rev.reverse();
    Loc {
        root_key: cur.clone(),
        idxs: idxs_rev,
    }
}

pub(crate) fn hoist_indices(loc: &mut Loc, cfg: &mut ControlFlowGraph, vartab: &mut Vartable) {
    for idx in &mut loc.idxs {
        let Idx::Array(expr) = idx else { continue };
        if matches!(
            **expr,
            Expression::Variable { .. } | Expression::NumberLiteral { .. }
        ) {
            continue;
        }
        let ty = expr.ty();
        let var_no = vartab.temp_name("storage_idx", &ty);
        cfg.add(
            vartab,
            Instr::Set {
                loc: pt::Loc::Codegen,
                res: var_no,
                expr: (**expr).clone(),
            },
        );
        **expr = Expression::Variable {
            loc: pt::Loc::Codegen,
            ty,
            var_no,
        };
    }
}

pub(crate) fn path_load(
    loc: &Loc,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let ploc = pt::Loc::Codegen;
    let mut handle = load_root(&ploc, loc.root_key.clone(), storage_type, cfg, vartab);
    for idx in &loc.idxs {
        let idx_val = encode_index(&ploc, idx, cfg, vartab, ns);
        // Map-aware descent, mirroring path_store: a mapping step reads via
        // map_get_or_default (absent key -> a default container), everything else
        // via vec_get. (A plain vec_get on a MapObject root traps InvalidInput.)
        handle = match idx {
            Idx::Map { val_ty, .. } => {
                map_get_or_default(&ploc, handle, idx_val, val_ty, cfg, vartab, ns)
            }
            Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                vec_get(&ploc, handle, idx_val, cfg, vartab)
            }
        };
    }
    handle
}

fn load_root(
    loc: &pt::Loc,
    root_key: Expression,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let handle_no = vartab.temp_name("storage_handle", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::LoadStorage {
            res: handle_no,
            ty: Type::Uint(64),
            storage: root_key,
            storage_type: storage_type.clone(),
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: handle_no,
    }
}

fn encode_index(
    loc: &pt::Loc,
    idx: &Idx,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    match idx {
        Idx::Field(field_no) => soroban_field_index_val(loc, *field_no, cfg, vartab, ns),
        Idx::Array(index) => {
            soroban_encode_arg((**index).clone().cast(&Type::Uint(32), ns), cfg, vartab, ns)
        }
        Idx::Map { key, key_ty, .. } => {
            soroban_encode_arg((**key).clone().cast(key_ty, ns), cfg, vartab, ns)
        }
        Idx::Raw(val) => (**val).clone(),
    }
}

fn vec_get(
    loc: &pt::Loc,
    handle: Expression,
    idx_val: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let elem_no = vartab.temp_name("path_vec_get", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Call {
            res: vec![elem_no],
            return_tys: vec![Type::Uint(64)],
            call: InternalCallTy::HostFunction {
                name: HostFunctions::VecGet.name().to_string(),
            },
            args: vec![handle, idx_val],
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: elem_no,
    }
}

fn vec_put(
    loc: &pt::Loc,
    handle: Expression,
    idx_val: Expression,
    value: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let new_no = vartab.temp_name("path_vec_put", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Call {
            res: vec![new_no],
            return_tys: vec![Type::Uint(64)],
            call: InternalCallTy::HostFunction {
                name: HostFunctions::VecPut.name().to_string(),
            },
            args: vec![handle, idx_val, value],
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: new_no,
    }
}

pub(crate) fn path_load_map(
    loc: &Loc,
    value_ty: &Type,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let ploc = pt::Loc::Codegen;
    let res_no = vartab.temp_name("map_read", &Type::Uint(64));
    let result = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(64),
        var_no: res_no,
    };

    vartab.new_dirty_tracker();
    let absent = cfg.new_basic_block("map_read_absent".to_string());
    let merge = cfg.new_basic_block("map_read_merge".to_string());

    let mut cur = load_root(&ploc, loc.root_key.clone(), storage_type, cfg, vartab);
    for idx in &loc.idxs {
        let idx_val = encode_index(&ploc, idx, cfg, vartab, ns);
        match idx {
            Idx::Map { .. } => {
                let has = map_has(&ploc, cur.clone(), idx_val.clone(), cfg, vartab);
                let hit = cfg.new_basic_block("map_read_hit".to_string());
                cfg.add(
                    vartab,
                    Instr::BranchCond {
                        cond: is_true(has),
                        true_block: hit,
                        false_block: absent,
                    },
                );
                cfg.set_basic_block(hit);
                cur = map_get(&ploc, cur, idx_val, cfg, vartab);
            }
            Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                cur = vec_get(&ploc, cur, idx_val, cfg, vartab);
            }
        }
    }
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: res_no,
            expr: cur,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(absent);
    let def = soroban_default_handle(&ploc, value_ty, cfg, vartab, ns);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: res_no,
            expr: def,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(merge);
    cfg.set_phis(merge, vartab.pop_dirty_tracker());
    result
}

pub(crate) fn path_store(
    loc: &Loc,
    value: Expression,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) {
    let ploc = pt::Loc::Codegen;
    let n = loc.idxs.len();

    let mut new_root = value;
    if n > 0 {
        let encoded: Vec<Expression> = loc
            .idxs
            .iter()
            .map(|idx| encode_index(&ploc, idx, cfg, vartab, ns))
            .collect();

        let mut handles = Vec::with_capacity(n);
        handles.push(load_root(
            &ploc,
            loc.root_key.clone(),
            storage_type,
            cfg,
            vartab,
        ));
        for k in 1..n {
            let parent = handles[k - 1].clone();
            let addr = encoded[k - 1].clone();
            let h = match &loc.idxs[k - 1] {
                Idx::Map { val_ty, .. } => {
                    map_get_or_default(&ploc, parent, addr, val_ty, cfg, vartab, ns)
                }
                Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                    vec_get(&ploc, parent, addr, cfg, vartab)
                }
            };
            handles.push(h);
        }

        for k in (0..n).rev() {
            let parent = handles[k].clone();
            let addr = encoded[k].clone();
            new_root = match &loc.idxs[k] {
                Idx::Map { .. } => map_put(&ploc, parent, addr, new_root, cfg, vartab),
                Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                    vec_put(&ploc, parent, addr, new_root, cfg, vartab)
                }
            };
        }
    }

    cfg.add(
        vartab,
        Instr::SetStorage {
            ty: Type::Uint(64),
            value: new_root,
            storage: loc.root_key.clone(),
            storage_type: storage_type.clone(),
        },
    );
}

pub(crate) fn path_delete_map(
    loc: &Loc,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) {
    let ploc = pt::Loc::Codegen;
    let n = loc.idxs.len();
    debug_assert!(n >= 1, "path_delete_map requires at least one index");

    let encoded: Vec<Expression> = loc
        .idxs
        .iter()
        .map(|idx| encode_index(&ploc, idx, cfg, vartab, ns))
        .collect();

    let mut handles = Vec::with_capacity(n);
    handles.push(load_root(
        &ploc,
        loc.root_key.clone(),
        storage_type,
        cfg,
        vartab,
    ));
    for k in 1..n {
        let parent = handles[k - 1].clone();
        let addr = encoded[k - 1].clone();
        let h = match &loc.idxs[k - 1] {
            Idx::Map { val_ty, .. } => {
                map_get_or_default(&ploc, parent, addr, val_ty, cfg, vartab, ns)
            }
            Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                vec_get(&ploc, parent, addr, cfg, vartab)
            }
        };
        handles.push(h);
    }

    let has = map_has(
        &ploc,
        handles[n - 1].clone(),
        encoded[n - 1].clone(),
        cfg,
        vartab,
    );

    vartab.new_dirty_tracker();
    let present = cfg.new_basic_block("map_del_present".to_string());
    let done = cfg.new_basic_block("map_del_done".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: is_true(has),
            true_block: present,
            false_block: done,
        },
    );

    cfg.set_basic_block(present);
    let mut new_root = map_del(
        &ploc,
        handles[n - 1].clone(),
        encoded[n - 1].clone(),
        cfg,
        vartab,
    );

    for k in (0..n - 1).rev() {
        let parent = handles[k].clone();
        let addr = encoded[k].clone();
        new_root = match &loc.idxs[k] {
            Idx::Map { .. } => map_put(&ploc, parent, addr, new_root, cfg, vartab),
            Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => {
                vec_put(&ploc, parent, addr, new_root, cfg, vartab)
            }
        };
    }

    cfg.add(
        vartab,
        Instr::SetStorage {
            ty: Type::Uint(64),
            value: new_root,
            storage: loc.root_key.clone(),
            storage_type: storage_type.clone(),
        },
    );
    cfg.add(vartab, Instr::Branch { block: done });

    cfg.set_basic_block(done);
    cfg.set_phis(done, vartab.pop_dirty_tracker());
}

// ---------------------------------------------------------------------------
// Storage-ref descriptor model (final-model Phase 1 infrastructure).
//
// A storage reference is one runtime `VecObject` handle encoding its path:
//
//   [ storage_type_tag, root_slot, (kind, key, default?)₀, (kind, key, default?)₁, … ]
//
// * storage_type_tag / root_slot are the two header slots.
// * each prefix step is a fixed stride of three slots: a `kind` tag (vec vs map),
//   the already-encoded index/key `Val`, and — for map steps — the pre-built
//   zero-value default handle used when the key is absent (VOID for vec steps).
//
// `encode_descriptor` builds one from a static `Loc`; `desc_load` / `desc_store`
// consume one with a runtime loop, so the path depth may be only known at runtime
// (storage-ref parameters, phi-merged shapes, recursion).
// ---------------------------------------------------------------------------

/// `kind` tag: an array index or struct field — `vec_get` / `vec_put`.
const STEP_VEC: u64 = 0;
/// `kind` tag: a mapping key — `map_get` / `map_put`.
const STEP_MAP: u64 = 1;
/// Header slots before the first step: `[tag, root_slot]`.
const DESC_HEADER: u64 = 2;
/// Slots per step: `(kind, key, default)`.
const DESC_STRIDE: u64 = 3;

/// Where a storage access is rooted: a statically-known path, or a runtime
/// descriptor (the root is a storage-ref variable / parameter) plus the
/// statically-known suffix collected at the use site.
#[allow(dead_code)]
pub(crate) enum StorageLoc {
    Static(Loc),
    Descriptor {
        handle: Expression,
        suffix: Vec<Idx>,
    },
}

/// Encode the durability of a rooting state variable into the descriptor tag.
#[allow(dead_code)] // wired by the pipeline-rooting / construction phase
pub(crate) fn storage_type_tag(storage_type: &Option<pt::StorageType>) -> u64 {
    match storage_type {
        None | Some(pt::StorageType::Persistent(_)) => 0,
        Some(pt::StorageType::Temporary(_)) => 1,
        Some(pt::StorageType::Instance(_)) => 2,
    }
}

fn num_lit(loc: &pt::Loc, ty: Type, value: u64) -> Expression {
    Expression::NumberLiteral {
        loc: *loc,
        ty,
        value: BigInt::from(value),
    }
}

fn add_u32(loc: &pt::Loc, left: Expression, right: u64) -> Expression {
    Expression::Add {
        loc: *loc,
        ty: Type::Uint(32),
        overflowing: false,
        left: Box::new(left),
        right: Box::new(num_lit(loc, Type::Uint(32), right)),
    }
}

fn save_val(
    loc: &pt::Loc,
    name: &str,
    expr: Expression,
    ty: &Type,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let no = vartab.temp_name(name, ty);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: no,
            expr,
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: ty.clone(),
        var_no: no,
    }
}

fn host_vec_new(loc: &pt::Loc, cfg: &mut ControlFlowGraph, vartab: &mut Vartable) -> Expression {
    let no = vartab.temp_name("desc_new", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Call {
            res: vec![no],
            return_tys: vec![Type::Uint(64)],
            call: InternalCallTy::HostFunction {
                name: HostFunctions::VectorNew.name().to_string(),
            },
            args: vec![],
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: no,
    }
}

fn host_vec_push(
    loc: &pt::Loc,
    handle: Expression,
    value: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let no = vartab.temp_name("desc_push", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Call {
            res: vec![no],
            return_tys: vec![Type::Uint(64)],
            call: InternalCallTy::HostFunction {
                name: HostFunctions::VecPushBack.name().to_string(),
            },
            args: vec![handle, value],
        },
    );
    Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: no,
    }
}

/// The length of a host vec, as a raw `Uint(32)` (decoded from the returned `Val`).
fn host_vec_len(
    loc: &pt::Loc,
    handle: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let no = vartab.temp_name("desc_len", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Call {
            res: vec![no],
            return_tys: vec![Type::Uint(64)],
            call: InternalCallTy::HostFunction {
                name: HostFunctions::VecLen.name().to_string(),
            },
            args: vec![handle],
        },
    );
    let len_val = Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: no,
    };
    soroban_decode_arg(len_val, cfg, vartab, ns, Some(Type::Uint(32)))
}

/// Read descriptor element at a raw `Uint(32)` index, returning the stored `Val`.
fn desc_elem(
    loc: &pt::Loc,
    desc: Expression,
    index_raw: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let idx_val = soroban_encode_arg(index_raw.cast(&Type::Uint(32), ns), cfg, vartab, ns);
    vec_get(loc, desc, idx_val, cfg, vartab)
}

/// Push one `(kind, key, default)` step onto a descriptor under construction.
fn push_step(
    loc: &pt::Loc,
    desc: Expression,
    idx: &Idx,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let key = encode_index(loc, idx, cfg, vartab, ns);
    let (kind, default) = match idx {
        Idx::Map { val_ty, .. } => (STEP_MAP, soroban_default_handle(loc, val_ty, cfg, vartab, ns)),
        Idx::Field(_) | Idx::Array(_) | Idx::Raw(_) => (
            STEP_VEC,
            // VOID placeholder: never read for vec steps, keeps the stride uniform.
            num_lit(loc, Type::Uint(64), super::encoding::tags::VOID),
        ),
    };
    let kind_val = soroban_encode_arg(num_lit(loc, Type::Uint(32), kind), cfg, vartab, ns);
    let desc = host_vec_push(loc, desc, kind_val, cfg, vartab);
    let desc = host_vec_push(loc, desc, key, cfg, vartab);
    host_vec_push(loc, desc, default, cfg, vartab)
}

/// Build a descriptor `VecObject` from a static `Loc`. Keys are evaluated once
/// here (Solidity's freeze-at-declaration semantics) via `encode_index`.
///
/// Ref-from-ref: when the `Loc` roots at a descriptor-backed ref variable (e.g.
/// `it.tags`, where `it` is itself a ref), the existing descriptor is *extended*
/// with the new steps rather than treated as a fresh root — so `it`'s prefix and
/// carried defaults are preserved.
pub(crate) fn encode_descriptor(
    loc: &Loc,
    storage_type: &Option<pt::StorageType>,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let ploc = pt::Loc::Codegen;

    if let Expression::Variable { var_no, ty, .. } = &loc.root_key {
        if matches!(ty, Type::StorageRef(..)) && vartab.descriptor_refs.contains(var_no) {
            return append_suffix(&ploc, loc.root_key.clone(), &loc.idxs, cfg, vartab, ns);
        }
    }

    let desc = host_vec_new(&ploc, cfg, vartab);
    let tag = soroban_encode_arg(
        num_lit(&ploc, Type::Uint(32), storage_type_tag(storage_type)),
        cfg,
        vartab,
        ns,
    );
    let desc = host_vec_push(&ploc, desc, tag, cfg, vartab);
    let root = soroban_encode_arg(
        loc.root_key.clone().cast(&Type::Uint(64), ns),
        cfg,
        vartab,
        ns,
    );
    let mut desc = host_vec_push(&ploc, desc, root, cfg, vartab);
    for idx in &loc.idxs {
        desc = push_step(&ploc, desc, idx, cfg, vartab, ns);
    }
    desc
}

/// Append the statically-known use-site suffix onto a (copy of a) descriptor,
/// producing the full path to walk. The original descriptor handle is immutable
/// and therefore unchanged.
fn append_suffix(
    loc: &pt::Loc,
    desc: Expression,
    suffix: &[Idx],
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let mut d = desc;
    for idx in suffix {
        d = push_step(loc, d, idx, cfg, vartab, ns);
    }
    d
}

/// Descend one level: `(kind == Map) ? (has ? map_get : default) : vec_get`.
fn desc_step_load(
    loc: &pt::Loc,
    parent: Expression,
    kind_raw: Expression,
    key: Expression,
    default: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let child_no = vartab.temp_name("desc_child", &Type::Uint(64));
    let child = Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: child_no,
    };

    vartab.new_dirty_tracker();
    let map_blk = cfg.new_basic_block("desc_map".to_string());
    let vec_blk = cfg.new_basic_block("desc_vec".to_string());
    let kmerge = cfg.new_basic_block("desc_kind_merge".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Equal {
                loc: *loc,
                left: Box::new(kind_raw),
                right: Box::new(num_lit(loc, Type::Uint(32), STEP_MAP)),
            },
            true_block: map_blk,
            false_block: vec_blk,
        },
    );

    cfg.set_basic_block(map_blk);
    let has = map_has(loc, parent.clone(), key.clone(), cfg, vartab);
    vartab.new_dirty_tracker();
    let hit = cfg.new_basic_block("desc_map_hit".to_string());
    let miss = cfg.new_basic_block("desc_map_miss".to_string());
    let hmerge = cfg.new_basic_block("desc_map_merge".to_string());
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: is_true(has),
            true_block: hit,
            false_block: miss,
        },
    );

    cfg.set_basic_block(hit);
    let got = map_get(loc, parent.clone(), key.clone(), cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: child_no,
            expr: got,
        },
    );
    cfg.add(vartab, Instr::Branch { block: hmerge });

    cfg.set_basic_block(miss);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: child_no,
            expr: default,
        },
    );
    cfg.add(vartab, Instr::Branch { block: hmerge });

    cfg.set_basic_block(hmerge);
    cfg.set_phis(hmerge, vartab.pop_dirty_tracker());
    cfg.add(vartab, Instr::Branch { block: kmerge });

    cfg.set_basic_block(vec_blk);
    let got = vec_get(loc, parent, key, cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: child_no,
            expr: got,
        },
    );
    cfg.add(vartab, Instr::Branch { block: kmerge });

    cfg.set_basic_block(kmerge);
    cfg.set_phis(kmerge, vartab.pop_dirty_tracker());
    child
}

/// Ascend one level: `(kind == Map) ? map_put : vec_put`.
fn desc_put_step(
    loc: &pt::Loc,
    parent: Expression,
    kind_raw: Expression,
    key: Expression,
    new: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let res_no = vartab.temp_name("desc_put", &Type::Uint(64));
    let res = Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: res_no,
    };

    vartab.new_dirty_tracker();
    let map_blk = cfg.new_basic_block("desc_put_map".to_string());
    let vec_blk = cfg.new_basic_block("desc_put_vec".to_string());
    let merge = cfg.new_basic_block("desc_put_merge".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Equal {
                loc: *loc,
                left: Box::new(kind_raw),
                right: Box::new(num_lit(loc, Type::Uint(32), STEP_MAP)),
            },
            true_block: map_blk,
            false_block: vec_blk,
        },
    );

    cfg.set_basic_block(map_blk);
    let put = map_put(loc, parent.clone(), key.clone(), new.clone(), cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: res_no,
            expr: put,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(vec_blk);
    let put = vec_put(loc, parent, key, new, cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: res_no,
            expr: put,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(merge);
    cfg.set_phis(merge, vartab.pop_dirty_tracker());
    res
}

fn tag_is(loc: &pt::Loc, tag: Expression, n: u64) -> Expression {
    Expression::Equal {
        loc: *loc,
        left: Box::new(tag),
        right: Box::new(num_lit(loc, Type::Uint(32), n)),
    }
}

/// Read the descriptor's durability tag (slot 0) as a raw `Uint(32)`.
fn desc_tag(
    loc: &pt::Loc,
    full: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let tag_val = desc_elem(loc, full, num_lit(loc, Type::Uint(32), 0), cfg, vartab, ns);
    let tag = soroban_decode_arg(tag_val, cfg, vartab, ns, Some(Type::Uint(32)));
    save_val(loc, "desc_tag", tag, &Type::Uint(32), cfg, vartab)
}

/// Load the root ledger entry, dispatching on the descriptor's runtime
/// `storage_type_tag` (0=persistent, 1=temporary, 2=instance) — a descriptor may
/// root in any durability, or merge durabilities across branches. `Instr::LoadStorage`
/// takes a compile-time durability, so this is a 3-arm branch merged at a join.
fn load_root_dyn(
    loc: &pt::Loc,
    root_slot: Expression,
    tag: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let res_no = vartab.temp_name("desc_root_load", &Type::Uint(64));
    let res = Expression::Variable {
        loc: *loc,
        ty: Type::Uint(64),
        var_no: res_no,
    };

    vartab.new_dirty_tracker();
    let persist = cfg.new_basic_block("desc_dur_persist".to_string());
    let check1 = cfg.new_basic_block("desc_dur_check1".to_string());
    let temp = cfg.new_basic_block("desc_dur_temp".to_string());
    let inst = cfg.new_basic_block("desc_dur_inst".to_string());
    let merge = cfg.new_basic_block("desc_dur_merge".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: tag_is(loc, tag.clone(), 0),
            true_block: persist,
            false_block: check1,
        },
    );

    cfg.set_basic_block(persist);
    let h = load_root(
        loc,
        root_slot.clone(),
        &Some(pt::StorageType::Persistent(None)),
        cfg,
        vartab,
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: res_no,
            expr: h,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(check1);
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: tag_is(loc, tag, 1),
            true_block: temp,
            false_block: inst,
        },
    );

    cfg.set_basic_block(temp);
    let h = load_root(
        loc,
        root_slot.clone(),
        &Some(pt::StorageType::Temporary(None)),
        cfg,
        vartab,
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: res_no,
            expr: h,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(inst);
    let h = load_root(
        loc,
        root_slot,
        &Some(pt::StorageType::Instance(None)),
        cfg,
        vartab,
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: res_no,
            expr: h,
        },
    );
    cfg.add(vartab, Instr::Branch { block: merge });

    cfg.set_basic_block(merge);
    cfg.set_phis(merge, vartab.pop_dirty_tracker());
    res
}

/// Store the root ledger entry, dispatching on the runtime durability tag.
fn set_storage_dyn(
    loc: &pt::Loc,
    root_slot: Expression,
    value: Expression,
    tag: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) {
    let persist = cfg.new_basic_block("desc_set_persist".to_string());
    let check1 = cfg.new_basic_block("desc_set_check1".to_string());
    let temp = cfg.new_basic_block("desc_set_temp".to_string());
    let inst = cfg.new_basic_block("desc_set_inst".to_string());
    let done = cfg.new_basic_block("desc_set_done".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: tag_is(loc, tag.clone(), 0),
            true_block: persist,
            false_block: check1,
        },
    );

    cfg.set_basic_block(persist);
    cfg.add(
        vartab,
        Instr::SetStorage {
            ty: Type::Uint(64),
            value: value.clone(),
            storage: root_slot.clone(),
            storage_type: Some(pt::StorageType::Persistent(None)),
        },
    );
    cfg.add(vartab, Instr::Branch { block: done });

    cfg.set_basic_block(check1);
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: tag_is(loc, tag, 1),
            true_block: temp,
            false_block: inst,
        },
    );

    cfg.set_basic_block(temp);
    cfg.add(
        vartab,
        Instr::SetStorage {
            ty: Type::Uint(64),
            value: value.clone(),
            storage: root_slot.clone(),
            storage_type: Some(pt::StorageType::Temporary(None)),
        },
    );
    cfg.add(vartab, Instr::Branch { block: done });

    cfg.set_basic_block(inst);
    cfg.add(
        vartab,
        Instr::SetStorage {
            ty: Type::Uint(64),
            value,
            storage: root_slot,
            storage_type: Some(pt::StorageType::Instance(None)),
        },
    );
    cfg.add(vartab, Instr::Branch { block: done });

    cfg.set_basic_block(done);
}

/// Read the pointee named by `handle ++ suffix` by walking the descriptor at
/// runtime. Absent map keys resolve to their carried default (no persistence).
/// Durability is read from the descriptor's runtime tag.
pub(crate) fn desc_load(
    handle: Expression,
    suffix: &[Idx],
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let ploc = pt::Loc::Codegen;
    let full = append_suffix(&ploc, handle, suffix, cfg, vartab, ns);

    let len = host_vec_len(&ploc, full.clone(), cfg, vartab, ns);
    let len = save_val(&ploc, "desc_len", len, &Type::Uint(32), cfg, vartab);
    let tag = desc_tag(&ploc, full.clone(), cfg, vartab, ns);
    let root_val = desc_elem(
        &ploc,
        full.clone(),
        num_lit(&ploc, Type::Uint(32), 1),
        cfg,
        vartab,
        ns,
    );
    let root_slot = soroban_decode_arg(root_val, cfg, vartab, ns, Some(Type::Uint(64)));
    let root_slot = save_val(&ploc, "desc_root", root_slot, &Type::Uint(64), cfg, vartab);

    // Loop-carried state (must exist before the dirty tracker): acc handle, cursor.
    let acc_no = vartab.temp_name("desc_acc", &Type::Uint(64));
    let acc = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(64),
        var_no: acc_no,
    };
    let root_handle = load_root_dyn(&ploc, root_slot, tag, cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: acc_no,
            expr: root_handle,
        },
    );
    let p_no = vartab.temp_name("desc_p", &Type::Uint(32));
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: p_no,
            expr: num_lit(&ploc, Type::Uint(32), DESC_HEADER),
        },
    );
    let p = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(32),
        var_no: p_no,
    };

    let cond_block = cfg.new_basic_block("desc_load_cond".to_string());
    let body_block = cfg.new_basic_block("desc_load_body".to_string());
    let end_block = cfg.new_basic_block("desc_load_end".to_string());

    vartab.new_dirty_tracker();
    cfg.add(vartab, Instr::Branch { block: cond_block });

    cfg.set_basic_block(cond_block);
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Less {
                loc: ploc,
                signed: false,
                left: Box::new(p.clone()),
                right: Box::new(len),
            },
            true_block: body_block,
            false_block: end_block,
        },
    );

    cfg.set_basic_block(body_block);
    let kind_val = desc_elem(&ploc, full.clone(), p.clone(), cfg, vartab, ns);
    let kind_raw = soroban_decode_arg(kind_val, cfg, vartab, ns, Some(Type::Uint(32)));
    let key = desc_elem(&ploc, full.clone(), add_u32(&ploc, p.clone(), 1), cfg, vartab, ns);
    let default = desc_elem(&ploc, full.clone(), add_u32(&ploc, p.clone(), 2), cfg, vartab, ns);
    let child = desc_step_load(&ploc, acc.clone(), kind_raw, key, default, cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: acc_no,
            expr: child,
        },
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: p_no,
            expr: add_u32(&ploc, p, DESC_STRIDE),
        },
    );
    cfg.add(vartab, Instr::Branch { block: cond_block });

    cfg.set_basic_block(end_block);
    let phis = vartab.pop_dirty_tracker();
    cfg.set_phis(cond_block, phis.clone());
    cfg.set_phis(end_block, phis);

    acc
}

/// Write `new_pointee` into the location named by `handle ++ suffix`: descend
/// caching every parent, then ascend rebuilding each immutable parent bottom-up
/// and re-store the root. Absent prefix map keys materialize their carried
/// default; persistence happens only at the final `SetStorage`.
pub(crate) fn desc_store(
    handle: Expression,
    suffix: &[Idx],
    new_pointee: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) {
    let ploc = pt::Loc::Codegen;
    let full = append_suffix(&ploc, handle, suffix, cfg, vartab, ns);

    let len = host_vec_len(&ploc, full.clone(), cfg, vartab, ns);
    let len = save_val(&ploc, "desc_len", len, &Type::Uint(32), cfg, vartab);
    let tag = desc_tag(&ploc, full.clone(), cfg, vartab, ns);
    let root_val = desc_elem(
        &ploc,
        full.clone(),
        num_lit(&ploc, Type::Uint(32), 1),
        cfg,
        vartab,
        ns,
    );
    let root_slot = soroban_decode_arg(root_val, cfg, vartab, ns, Some(Type::Uint(64)));
    let root_slot = save_val(&ploc, "desc_root", root_slot, &Type::Uint(64), cfg, vartab);

    // number of steps = (len - HEADER) / STRIDE
    let n_steps = Expression::UnsignedDivide {
        loc: ploc,
        ty: Type::Uint(32),
        left: Box::new(Expression::Subtract {
            loc: ploc,
            ty: Type::Uint(32),
            overflowing: false,
            left: Box::new(len.clone()),
            right: Box::new(num_lit(&ploc, Type::Uint(32), DESC_HEADER)),
        }),
        right: Box::new(num_lit(&ploc, Type::Uint(32), DESC_STRIDE)),
    };
    let n_steps = save_val(&ploc, "desc_n", n_steps, &Type::Uint(32), cfg, vartab);

    // ---- DESCEND: cache every parent into a scratch stack vec ----
    let root_handle = load_root_dyn(&ploc, root_slot.clone(), tag.clone(), cfg, vartab);
    let stack_no = vartab.temp_name("desc_stack", &Type::Uint(64));
    let stack_init = host_vec_new(&ploc, cfg, vartab);
    let stack_init = host_vec_push(&ploc, stack_init, root_handle.clone(), cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: stack_no,
            expr: stack_init,
        },
    );
    let cur_no = vartab.temp_name("desc_cur", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: cur_no,
            expr: root_handle,
        },
    );
    let dp_no = vartab.temp_name("desc_dp", &Type::Uint(32));
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: dp_no,
            expr: num_lit(&ploc, Type::Uint(32), DESC_HEADER),
        },
    );
    let stack = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(64),
        var_no: stack_no,
    };
    let cur = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(64),
        var_no: cur_no,
    };
    let dp = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(32),
        var_no: dp_no,
    };

    let d_cond = cfg.new_basic_block("desc_store_descend_cond".to_string());
    let d_body = cfg.new_basic_block("desc_store_descend_body".to_string());
    let d_end = cfg.new_basic_block("desc_store_descend_end".to_string());

    vartab.new_dirty_tracker();
    cfg.add(vartab, Instr::Branch { block: d_cond });

    cfg.set_basic_block(d_cond);
    // more steps after dp?  dp + STRIDE < len
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Less {
                loc: ploc,
                signed: false,
                left: Box::new(add_u32(&ploc, dp.clone(), DESC_STRIDE)),
                right: Box::new(len.clone()),
            },
            true_block: d_body,
            false_block: d_end,
        },
    );

    cfg.set_basic_block(d_body);
    let kind_val = desc_elem(&ploc, full.clone(), dp.clone(), cfg, vartab, ns);
    let kind_raw = soroban_decode_arg(kind_val, cfg, vartab, ns, Some(Type::Uint(32)));
    let key = desc_elem(&ploc, full.clone(), add_u32(&ploc, dp.clone(), 1), cfg, vartab, ns);
    let default = desc_elem(&ploc, full.clone(), add_u32(&ploc, dp.clone(), 2), cfg, vartab, ns);
    let child = desc_step_load(&ploc, cur.clone(), kind_raw, key, default, cfg, vartab);
    let new_stack = host_vec_push(&ploc, stack.clone(), child.clone(), cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: stack_no,
            expr: new_stack,
        },
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: cur_no,
            expr: child,
        },
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: dp_no,
            expr: add_u32(&ploc, dp, DESC_STRIDE),
        },
    );
    cfg.add(vartab, Instr::Branch { block: d_cond });

    cfg.set_basic_block(d_end);
    let phis = vartab.pop_dirty_tracker();
    cfg.set_phis(d_cond, phis.clone());
    cfg.set_phis(d_end, phis);

    // ---- ASCEND: rebuild each parent bottom-up ----
    let new_no = vartab.temp_name("desc_new", &Type::Uint(64));
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: new_no,
            expr: new_pointee,
        },
    );
    let c_no = vartab.temp_name("desc_c", &Type::Uint(32));
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: c_no,
            expr: num_lit(&ploc, Type::Uint(32), 0),
        },
    );
    let new = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(64),
        var_no: new_no,
    };
    let c = Expression::Variable {
        loc: ploc,
        ty: Type::Uint(32),
        var_no: c_no,
    };

    let a_cond = cfg.new_basic_block("desc_store_ascend_cond".to_string());
    let a_body = cfg.new_basic_block("desc_store_ascend_body".to_string());
    let a_end = cfg.new_basic_block("desc_store_ascend_end".to_string());

    vartab.new_dirty_tracker();
    cfg.add(vartab, Instr::Branch { block: a_cond });

    cfg.set_basic_block(a_cond);
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Less {
                loc: ploc,
                signed: false,
                left: Box::new(c.clone()),
                right: Box::new(n_steps.clone()),
            },
            true_block: a_body,
            false_block: a_end,
        },
    );

    cfg.set_basic_block(a_body);
    // j = (n_steps - 1) - c   (in range because c < n_steps)
    let j = Expression::Subtract {
        loc: ploc,
        ty: Type::Uint(32),
        overflowing: false,
        left: Box::new(Expression::Subtract {
            loc: ploc,
            ty: Type::Uint(32),
            overflowing: false,
            left: Box::new(n_steps.clone()),
            right: Box::new(num_lit(&ploc, Type::Uint(32), 1)),
        }),
        right: Box::new(c.clone()),
    };
    let j = save_val(&ploc, "desc_j", j, &Type::Uint(32), cfg, vartab);
    // p_asc = HEADER + STRIDE * j
    let p_asc = Expression::Add {
        loc: ploc,
        ty: Type::Uint(32),
        overflowing: false,
        left: Box::new(num_lit(&ploc, Type::Uint(32), DESC_HEADER)),
        right: Box::new(Expression::Multiply {
            loc: ploc,
            ty: Type::Uint(32),
            overflowing: false,
            left: Box::new(num_lit(&ploc, Type::Uint(32), DESC_STRIDE)),
            right: Box::new(j.clone()),
        }),
    };
    let p_asc = save_val(&ploc, "desc_pa", p_asc, &Type::Uint(32), cfg, vartab);

    let parent = desc_elem(&ploc, stack.clone(), j, cfg, vartab, ns);
    let kind_val = desc_elem(&ploc, full.clone(), p_asc.clone(), cfg, vartab, ns);
    let kind_raw = soroban_decode_arg(kind_val, cfg, vartab, ns, Some(Type::Uint(32)));
    let key = desc_elem(&ploc, full.clone(), add_u32(&ploc, p_asc, 1), cfg, vartab, ns);
    let folded = desc_put_step(&ploc, parent, kind_raw, key, new.clone(), cfg, vartab);
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: new_no,
            expr: folded,
        },
    );
    cfg.add(
        vartab,
        Instr::Set {
            loc: ploc,
            res: c_no,
            expr: add_u32(&ploc, c, 1),
        },
    );
    cfg.add(vartab, Instr::Branch { block: a_cond });

    cfg.set_basic_block(a_end);
    let phis = vartab.pop_dirty_tracker();
    cfg.set_phis(a_cond, phis.clone());
    cfg.set_phis(a_end, phis);

    set_storage_dyn(&ploc, root_slot, new, tag, cfg, vartab);
}
