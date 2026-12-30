// SPDX-License-Identifier: Apache-2.0

use super::cfg::{ControlFlowGraph, Instr};
use super::vartable::Vartable;
use super::{Builtin, Expression};
use crate::sema::ast::{self, ArrayLength, Namespace, RetrieveType, Type};
use solang_parser::pt;

/// Is this cast a conversion to an array with other elements or another length? A literal can be
/// the value of a dynamic array without this, see `array_literal_to_memory_array()`.
pub(super) fn is_array_conversion(expr: &ast::Expression, to: &Type) -> bool {
    let from = expr.ty();
    let from = from.deref_any();

    if from == to || !matches!((from, to), (Type::Array(..), Type::Array(..))) {
        return false;
    }

    let literal = matches!(expr, ast::Expression::ArrayLiteral { .. });

    !(literal && to.array_length().is_none() && from.array_elem() == to.array_elem())
}

/// Copy an array to a new array in memory of another type. Arrays which are assigned to a variable
/// in contract storage can have shorter elements than that variable, or a fixed length which is
/// less. The elements which are not in `array` are zero.
///
/// sema only allows this if the array fits, see `array_converts_to_storage()`.
pub(super) fn convert_array(
    loc: &pt::Loc,
    array: Expression,
    from: &Type,
    to: &Type,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Expression {
    let array = set_temp(loc, "array", array, cfg, vartab);
    let length = array_length(loc, &array, from);
    let length = set_temp(loc, "array_length", length, cfg, vartab);

    let converted = if is_dynamic(to) {
        Expression::AllocDynamicBytes {
            loc: *loc,
            ty: to.clone(),
            size: length.clone().into(),
            initializer: None,
        }
    } else {
        Expression::ArrayLiteral {
            loc: *loc,
            ty: to.clone(),
            dimensions: Vec::new(),
            values: Vec::new(),
        }
    };
    let converted = set_temp(loc, "converted_array", converted, cfg, vartab);

    convert_elements(loc, &array, from, length, &converted, to, cfg, vartab, ns);

    converted
}

/// Convert the elements of one array, and write them to the start of another array
fn convert_elements(
    loc: &pt::Loc,
    array: &Expression,
    from: &Type,
    length: Expression,
    converted: &Expression,
    to: &Type,
    cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) {
    let index_ty = Type::Uint(32);

    let index = set_temp(loc, "index", number(loc, 0), cfg, vartab);
    let Expression::Variable {
        var_no: index_no, ..
    } = index
    else {
        unreachable!();
    };

    let cond = cfg.new_basic_block("convert_cond".to_string());
    let body = cfg.new_basic_block("convert_body".to_string());
    let done = cfg.new_basic_block("convert_done".to_string());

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

    let from_elem = from.array_elem();
    let to_elem = to.array_elem();

    // Structs, and arrays in which every dimension has a fixed length, are stored in the outer
    // array. The value of such an expression is a pointer to it. For all other arrays, the outer
    // array has a pointer.
    let source_ty = if from_elem.is_fixed_reference_type(ns) {
        from_elem.clone()
    } else {
        Type::Ref(from_elem.clone().into())
    };
    let source = element(loc, source_ty, array, from, &index);

    if matches!((&from_elem, &to_elem), (Type::Array(..), Type::Array(..))) && from_elem != to_elem
    {
        if !to_elem.is_fixed_reference_type(ns) {
            let source = if from_elem.is_fixed_reference_type(ns) {
                source
            } else {
                load(loc, source, &from_elem)
            };
            let data = convert_array(loc, source, &from_elem, &to_elem, cfg, vartab, ns);
            let dest = element(loc, Type::Ref(to_elem.into()), converted, to, &index);

            cfg.add(vartab, Instr::Store { dest, data });
        } else {
            let source = set_temp(loc, "array", source, cfg, vartab);
            let dest = element(loc, to_elem.clone(), converted, to, &index);
            let dest = set_temp(loc, "converted_array", dest, cfg, vartab);
            let length = array_length(loc, &source, &from_elem);

            convert_elements(
                loc, &source, &from_elem, length, &dest, &to_elem, cfg, vartab, ns,
            );
        }
    } else {
        let data = load(loc, source, &from_elem).cast(&to_elem, ns);
        let dest = element(loc, Type::Ref(to_elem.into()), converted, to, &index);

        cfg.add(vartab, Instr::Store { dest, data });
    }

    cfg.add(
        vartab,
        Instr::Set {
            loc: *loc,
            res: index_no,
            expr: Expression::Add {
                loc: *loc,
                ty: index_ty,
                overflowing: true,
                left: index.into(),
                right: number(loc, 1).into(),
            },
        },
    );
    cfg.add(vartab, Instr::Branch { block: cond });

    cfg.set_basic_block(done);
    let phis = vartab.pop_dirty_tracker();
    cfg.set_phis(cond, phis.clone());
    cfg.set_phis(done, phis);
}

fn is_dynamic(array_ty: &Type) -> bool {
    matches!(array_ty, Type::Array(_, dims) if dims.last() == Some(&ArrayLength::Dynamic))
}

fn array_length(loc: &pt::Loc, array: &Expression, array_ty: &Type) -> Expression {
    match array_ty.array_length() {
        Some(length) => Expression::NumberLiteral {
            loc: *loc,
            ty: Type::Uint(32),
            value: length.clone(),
        },
        None => Expression::Builtin {
            loc: *loc,
            tys: vec![Type::Uint(32)],
            kind: Builtin::ArrayLength,
            args: vec![array.clone()],
        },
    }
}

fn element(
    loc: &pt::Loc,
    ty: Type,
    array: &Expression,
    array_ty: &Type,
    index: &Expression,
) -> Expression {
    Expression::Subscript {
        loc: *loc,
        ty,
        array_ty: array_ty.clone(),
        expr: array.clone().into(),
        index: index.clone().into(),
    }
}

fn load(loc: &pt::Loc, expr: Expression, ty: &Type) -> Expression {
    Expression::Load {
        loc: *loc,
        ty: ty.clone(),
        expr: expr.into(),
    }
}

fn number(loc: &pt::Loc, value: u32) -> Expression {
    Expression::NumberLiteral {
        loc: *loc,
        ty: Type::Uint(32),
        value: value.into(),
    }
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
