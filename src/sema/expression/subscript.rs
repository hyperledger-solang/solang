// SPDX-License-Identifier: Apache-2.0

use crate::sema::ast::{ArrayLength, Builtin, Expression, Mapping, Namespace, RetrieveType, Type};
use crate::sema::diagnostics::Diagnostics;
use crate::sema::expression::resolve_expression::expression;
use crate::sema::expression::{ExprContext, ResolveTo};
use crate::sema::symtable::Symtable;
use crate::sema::unused_variable::used_variable;
use num_bigint::BigInt;
use num_traits::Zero;
use solang_parser::diagnostics::Diagnostic;
use solang_parser::pt;
use solang_parser::pt::CodeLocation;

/// Resolve an array subscript expression
pub(super) fn array_subscript(
    loc: &pt::Loc,
    array: &pt::Expression,
    index: &pt::Expression,
    context: &mut ExprContext,
    ns: &mut Namespace,
    symtable: &mut Symtable,
    diagnostics: &mut Diagnostics,
) -> Result<Expression, ()> {
    let mut array = expression(
        array,
        context,
        ns,
        symtable,
        diagnostics,
        ResolveTo::Unknown,
    )?;
    let array_ty = array.ty();

    if array.ty().is_mapping() {
        return mapping_subscript(loc, array, index, context, ns, symtable, diagnostics);
    }

    let index_width_ty = if array_ty.is_contract_storage() && !array_ty.is_storage_bytes() {
        Type::Uint(256)
    } else {
        Type::Uint(32)
    };

    let mut index = expression(
        index,
        context,
        ns,
        symtable,
        diagnostics,
        ResolveTo::Type(&index_width_ty),
    )?;

    let index_ty = index.ty();

    index.check_constant_overflow(diagnostics);

    match index_ty.deref_any() {
        Type::Uint(_) => (),
        _ => {
            diagnostics.push(Diagnostic::error(
                *loc,
                format!(
                    "array subscript must be an unsigned integer, not '{}'",
                    index.ty().to_string(ns)
                ),
            ));
            return Err(());
        }
    };

    if array_ty.is_storage_bytes() {
        return Ok(Expression::Subscript {
            loc: *loc,
            ty: Type::StorageRef(false, Box::new(Type::Bytes(1))),
            array_ty,
            array: Box::new(array),
            index: Box::new(index.cast(&index.loc(), &Type::Uint(32), false, ns, diagnostics)?),
        });
    }

    // make sure we load the index value if needed
    index = index.cast(&index.loc(), index_ty.deref_any(), true, ns, diagnostics)?;

    let deref_ty = array_ty.deref_any();
    match deref_ty {
        Type::Bytes(_) | Type::Array(..) | Type::DynamicBytes | Type::Slice(_) => {
            if array_ty.is_contract_storage() {
                let elem_ty = array_ty.storage_array_elem();

                // When subscripting a bytes32 type array, we need to load it. It is not
                // assignable and the value is calculated by shifting in codegen
                if let Type::Bytes(_) = deref_ty {
                    array = array.cast(&array.loc(), deref_ty, true, ns, diagnostics)?;
                }

                Ok(Expression::Subscript {
                    loc: *loc,
                    ty: elem_ty,
                    array_ty,
                    array: Box::new(array),
                    index: Box::new(index),
                })
            } else {
                let elem_ty = array_ty.array_deref();

                array = array.cast(
                    &array.loc(),
                    if array_ty.deref_memory().is_fixed_reference_type(ns) {
                        &array_ty
                    } else {
                        array_ty.deref_any()
                    },
                    true,
                    ns,
                    diagnostics,
                )?;

                Ok(Expression::Subscript {
                    loc: *loc,
                    ty: elem_ty,
                    array_ty,
                    array: Box::new(array),
                    index: Box::new(index),
                })
            }
        }
        Type::String => {
            diagnostics.push(Diagnostic::error(
                array.loc(),
                "array subscript is not permitted on string".to_string(),
            ));
            Err(())
        }
        _ => {
            diagnostics.push(Diagnostic::error(
                array.loc(),
                "expression is not an array".to_string(),
            ));
            Err(())
        }
    }
}

/// Resolve the slice of a calldata array, e.g. `array[start:end]`. The start and the end can be omitted.
///
/// In solc a slice refers to the elements in calldata. In Solang calldata is held in memory, and the
/// slice is a copy. This makes no difference, since calldata cannot be modified.
pub(super) fn array_slice(
    loc: &pt::Loc,
    array: &pt::Expression,
    start: Option<&pt::Expression>,
    end: Option<&pt::Expression>,
    context: &mut ExprContext,
    ns: &mut Namespace,
    symtable: &mut Symtable,
    diagnostics: &mut Diagnostics,
) -> Result<Expression, ()> {
    let array = expression(
        array,
        context,
        ns,
        symtable,
        diagnostics,
        ResolveTo::Unknown,
    )?;

    let ty = array.ty().deref_any().clone();

    if !matches!(ty, Type::Array(..) | Type::DynamicBytes | Type::String) {
        diagnostics.push(Diagnostic::error(
            array.loc(),
            "expression is not an array".to_string(),
        ));
        return Err(());
    }

    if matches!(&ty, Type::Array(_, dims) if dims.last() != Some(&ArrayLength::Dynamic))
        || !is_calldata(&array, symtable)
    {
        diagnostics.push(Diagnostic::error(
            *loc,
            "slice is only supported for dynamic calldata arrays".to_string(),
        ));
        return Err(());
    }

    if matches!(ty, Type::Array(..)) && ty.array_elem().is_dynamic(ns) {
        diagnostics.push(Diagnostic::error(
            *loc,
            format!(
                "slice is not supported for arrays with elements of dynamic type '{}'",
                ty.array_elem().to_string(ns)
            ),
        ));
        return Err(());
    }

    used_variable(ns, &array, symtable);

    let mut args = vec![array.cast(&array.loc(), &ty, true, ns, diagnostics)?];

    for index in [start, end] {
        if let Some(index) = index {
            let index_ty = Type::Uint(256);

            let index = expression(
                index,
                context,
                ns,
                symtable,
                diagnostics,
                ResolveTo::Type(&index_ty),
            )?;

            index.check_constant_overflow(diagnostics);
            used_variable(ns, &index, symtable);

            args.push(index.cast(&index.loc(), &index_ty, true, ns, diagnostics)?);
        } else if args.len() == 1 {
            args.push(Expression::NumberLiteral {
                loc: *loc,
                ty: Type::Uint(256),
                value: BigInt::zero(),
            });
        }
    }

    Ok(Expression::Builtin {
        loc: *loc,
        tys: vec![ty],
        kind: Builtin::ArraySlice,
        args,
    })
}

/// Is this expression an array in calldata? The location of the return values of a function is not known
/// here, so these are accepted too.
fn is_calldata(expr: &Expression, symtable: &Symtable) -> bool {
    match expr {
        Expression::Variable { var_no, .. } => matches!(
            symtable.vars[var_no].storage_location,
            Some(pt::StorageLocation::Calldata(_))
        ),
        Expression::Builtin { kind, .. } => {
            matches!(kind, Builtin::ArraySlice | Builtin::Calldata)
        }
        Expression::InternalFunctionCall { .. } => true,
        Expression::Load { expr, .. }
        | Expression::Cast { expr, .. }
        | Expression::BytesCast { expr, .. }
        | Expression::StructMember { expr, .. } => is_calldata(expr, symtable),
        Expression::Subscript { array, .. } => is_calldata(array, symtable),
        Expression::ConditionalOperator {
            true_option,
            false_option,
            ..
        } => is_calldata(true_option, symtable) && is_calldata(false_option, symtable),
        _ => false,
    }
}

/// Calculate storage subscript
fn mapping_subscript(
    loc: &pt::Loc,
    mapping: Expression,
    index: &pt::Expression,
    context: &mut ExprContext,
    ns: &mut Namespace,
    symtable: &mut Symtable,
    diagnostics: &mut Diagnostics,
) -> Result<Expression, ()> {
    let ty = mapping.ty();
    let elem_ty = ty.storage_array_elem();

    if let Type::Mapping(Mapping { key, .. }) = ty.deref_any() {
        let index_expr = expression(
            index,
            context,
            ns,
            symtable,
            diagnostics,
            ResolveTo::Type(key),
        )?
        .cast(&index.loc(), key, true, ns, diagnostics)?;

        Ok(Expression::Subscript {
            loc: *loc,
            ty: elem_ty,
            array_ty: ty,
            array: Box::new(mapping),
            index: Box::new(index_expr),
        })
    } else {
        unreachable!()
    }
}
