// SPDX-License-Identifier: Apache-2.0

use super::cfg::{ControlFlowGraph, Instr};
use super::expression::expression;
use super::interface::TargetCodegen;
use super::revert::{assert_failure, log_runtime_error, SolidityError};
use super::vartable::Vartable;
use super::{Builtin, Expression, Options};
use crate::sema::ast;
use crate::sema::ast::{Function, Namespace, RetrieveType, Type};
use num_bigint::BigInt;
use num_traits::Zero;
use solang_parser::pt;

/// Copy the elements of `args[0]` from index `args[1]` up to, but not including, index `args[2]` to a new
/// array. If there is no `args[2]`, all elements up to the end of the array are copied.
pub(super) fn array_slice(
    loc: &pt::Loc,
    args: &[ast::Expression],
    cfg: &mut ControlFlowGraph,
    contract_no: usize,
    func: Option<&Function>,
    ns: &Namespace,
    vartab: &mut Vartable,
    opt: &Options,
    target: &dyn TargetCodegen,
) -> Expression {
    let ty = args[0].ty();
    let index_ty = Type::Uint(256);
    let len_ty = Type::Uint(32);

    let array = expression(&args[0], cfg, contract_no, func, ns, vartab, opt, target);
    let array = set_temp(loc, "array", array, cfg, vartab);

    let start = expression(&args[1], cfg, contract_no, func, ns, vartab, opt, target);
    let start = set_temp(loc, "slice_start", start, cfg, vartab);

    let length = Expression::Builtin {
        loc: *loc,
        tys: vec![len_ty.clone()],
        kind: Builtin::ArrayLength,
        args: vec![array.clone()],
    }
    .cast(&index_ty, ns);

    let end = if let Some(end) = args.get(2) {
        let end = expression(end, cfg, contract_no, func, ns, vartab, opt, target);
        let end = set_temp(loc, "slice_end", end, cfg, vartab);

        revert_if_greater(
            loc,
            end.clone(),
            length,
            "slice ends after the end of the array",
            cfg,
            vartab,
            ns,
            opt,
        );

        end
    } else {
        set_temp(loc, "slice_end", length, cfg, vartab)
    };

    revert_if_greater(
        loc,
        start.clone(),
        end.clone(),
        "slice starts after its end",
        cfg,
        vartab,
        ns,
        opt,
    );

    // The array has less than 2^32 elements, so these fit now.
    let start = set_temp(loc, "slice_start", start.cast(&len_ty, ns), cfg, vartab);
    let length = Expression::Subtract {
        loc: *loc,
        ty: len_ty.clone(),
        overflowing: true,
        left: end.cast(&len_ty, ns).into(),
        right: start.clone().into(),
    };
    let length = set_temp(loc, "slice_length", length, cfg, vartab);

    let slice = Expression::AllocDynamicBytes {
        loc: *loc,
        ty: ty.clone(),
        size: length.clone().into(),
        initializer: None,
    };
    let slice = set_temp(loc, "slice", slice, cfg, vartab);

    if matches!(ty, Type::DynamicBytes | Type::String) {
        cfg.add(
            vartab,
            Instr::MemCopy {
                source: Expression::AdvancePointer {
                    pointer: array.into(),
                    bytes_offset: start.into(),
                },
                destination: slice.clone(),
                bytes: length,
            },
        );

        return slice;
    }

    let elem_ty = ty.array_elem();

    let zero = Expression::NumberLiteral {
        loc: *loc,
        ty: len_ty.clone(),
        value: BigInt::zero(),
    };
    let index = set_temp(loc, "index", zero, cfg, vartab);

    let cond = cfg.new_basic_block("slice_cond".to_string());
    let body = cfg.new_basic_block("slice_body".to_string());
    let done = cfg.new_basic_block("slice_done".to_string());

    vartab.new_dirty_tracker();

    cfg.add(vartab, Instr::Branch { block: cond });
    cfg.set_basic_block(cond);
    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::Less {
                loc: *loc,
                signed: false,
                left: index.clone().into(),
                right: length.into(),
            },
            true_block: body,
            false_block: done,
        },
    );

    cfg.set_basic_block(body);

    let add = |left: &Expression, right: Expression| Expression::Add {
        loc: *loc,
        ty: len_ty.clone(),
        overflowing: true,
        left: left.clone().into(),
        right: right.into(),
    };
    let element = |ty: Type, array: Expression, index: Expression| Expression::Subscript {
        loc: *loc,
        ty,
        array_ty: args[0].ty(),
        expr: array.into(),
        index: index.into(),
    };

    let element_ty = if elem_ty.is_fixed_reference_type(ns) {
        elem_ty.clone()
    } else {
        Type::Ref(elem_ty.clone().into())
    };
    let data = Expression::Load {
        loc: *loc,
        ty: elem_ty.clone(),
        expr: element(element_ty, array, add(&start, index.clone())).into(),
    };
    cfg.add(
        vartab,
        Instr::Store {
            dest: element(Type::Ref(elem_ty.into()), slice.clone(), index.clone()),
            data,
        },
    );

    let one = Expression::NumberLiteral {
        loc: *loc,
        ty: len_ty.clone(),
        value: BigInt::from(1),
    };
    let Expression::Variable { var_no, .. } = &index else {
        unreachable!();
    };
    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: *var_no,
            expr: add(&index, one),
        },
    );
    cfg.add(vartab, Instr::Branch { block: cond });

    cfg.set_basic_block(done);
    let phis = vartab.pop_dirty_tracker();
    cfg.set_phis(cond, phis.clone());
    cfg.set_phis(done, phis);

    slice
}

/// Save the value of an expression in a new temporary variable
fn set_temp(
    loc: &pt::Loc,
    name: &str,
    expr: Expression,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
) -> Expression {
    let ty = expr.ty();
    let var_no = vartab.temp_name(name, &ty);

    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: var_no,
            expr,
        },
    );

    Expression::Variable {
        loc: *loc,
        ty,
        var_no,
    }
}

/// Revert without data if left > right
fn revert_if_greater(
    loc: &pt::Loc,
    left: Expression,
    right: Expression,
    reason: &str,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
    opt: &Options,
) {
    let greater = cfg.new_basic_block("slice_out_of_bounds".to_string());
    let in_bounds = cfg.new_basic_block("slice_in_bounds".to_string());

    cfg.add(
        vartab,
        Instr::BranchCond {
            cond: Expression::More {
                loc: *loc,
                signed: false,
                left: left.into(),
                right: right.into(),
            },
            true_block: greater,
            false_block: in_bounds,
        },
    );

    cfg.set_basic_block(greater);
    log_runtime_error(opt.log_runtime_errors, reason, *loc, cfg, vartab, ns);
    assert_failure(loc, SolidityError::Empty, ns, cfg, vartab);

    cfg.set_basic_block(in_bounds);
}
