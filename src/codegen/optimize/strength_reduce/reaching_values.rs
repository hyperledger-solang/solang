// SPDX-License-Identifier: Apache-2.0

use super::expression_values::expression_values;
use super::value::{is_single_constant, Value};
use super::{track, Variables, MAX_VALUES};
use crate::codegen::cfg::{ControlFlowGraph, Instr};
use crate::codegen::Expression;
use crate::sema::ast::{Namespace, RetrieveType};
use crate::sema::Recurse;
use num_bigint::{BigInt, Sign};
use num_traits::Signed;
use std::collections::{HashMap, HashSet};

/// Calculate the values which the variables can have at the top of each block. Blocks which are
/// never reached are not in the result.
///
/// The values at the top of a block are the values from all the blocks before it, merged. If this
/// changes, then the block is done again with all the merged values, as any of these can be there
/// in combination with any value of another variable. The rules for merging are in `update_map()`.
pub(super) fn reaching_values(cfg: &ControlFlowGraph, ns: &Namespace) -> HashMap<usize, Variables> {
    let mut block_vars = HashMap::from([(0, Variables::new())]);
    // The blocks to be done, the next one is the last. This is a very hot code path, so a block is
    // in here only once.
    let mut todo = vec![0];

    while let Some(block_no) = todo.pop() {
        let block = &cfg.blocks[block_no];
        let mut vars = block_vars[&block_no].clone();

        for instr in &block.instr {
            transfer(instr, &mut vars, ns);
        }

        if let Some(Instr::BranchCond {
            cond,
            true_block,
            false_block,
        }) = block.instr.last()
        {
            let outcomes = expression_values(cond, &vars, ns);
            let split = split_values(cond, &vars, ns);

            // the body of a loop is the true block. Do this one first
            for (next, outcome) in [(*false_block, false), (*true_block, true)] {
                // if we know the value of the condition, follow only that path
                if !outcomes
                    .iter()
                    .any(|v| !v.known_bits[0] || v.value[0] == outcome)
                {
                    continue;
                }

                let split = split.as_ref().map(|(var_no, if_true, if_false)| {
                    (*var_no, if outcome { if_true } else { if_false })
                });

                merge_values(next, &vars, split, &mut block_vars, &mut todo);
            }
        } else {
            for next in block.successors() {
                merge_values(next, &vars, None, &mut block_vars, &mut todo);
            }
        }
    }

    block_vars
}

/// Merge the values at the end of a block with the values at the top of the next block, which has
/// to be done (again) if there are any changes. One of the variables can have other values than the
/// ones in `vars`.
fn merge_values(
    block_no: usize,
    vars: &Variables,
    other: Option<(usize, &HashSet<Value>)>,
    block_vars: &mut HashMap<usize, Variables>,
    todo: &mut Vec<usize>,
) {
    let mut changes = !block_vars.contains_key(&block_no);
    let map = block_vars.entry(block_no).or_default();

    for (var_no, set) in vars {
        let set = match other {
            Some((other_no, other_set)) if other_no == *var_no => other_set,
            _ => set,
        };

        changes |= update_map(*var_no, set, map);
    }

    if changes && !todo.contains(&block_no) {
        todo.push(block_no);
    }
}

/// If a condition compares one variable with constants, then we know which values of the variable
/// lead to which outcome. Give the variable, the values for which the condition can be true, and the
/// values for which it can be false.
///
/// This is needed for loops like `for (uint i = 0; i < 10; i++)`; `i` would have no upper bound
/// otherwise.
fn split_values(
    cond: &Expression,
    vars: &Variables,
    ns: &Namespace,
) -> Option<(usize, HashSet<Value>, HashSet<Value>)> {
    let mut compared = HashSet::new();

    cond.recurse(&mut compared, |expr, compared| {
        if let Expression::Variable { var_no, .. } = expr {
            compared.insert(*var_no);
        }
        true
    });

    // the variables which are not a constant, there should be just one
    let mut variables = compared.iter().filter(|var_no| {
        vars.get(var_no)
            .is_none_or(|set| is_single_constant(set).is_none())
    });

    let (Some(var_no), None) = (variables.next(), variables.next()) else {
        return None;
    };

    let mut if_true = HashSet::new();
    let mut if_false = HashSet::new();

    for v in vars.get(var_no)? {
        let outcome = if v.all_known() {
            compare(cond, *var_no, v, vars, ns)
        } else {
            None
        };

        if outcome != Some(false) {
            if_true.insert(v.clone());
        }

        if outcome != Some(true) {
            if_false.insert(v.clone());
        }
    }

    Some((*var_no, if_true, if_false))
}

/// Evaluate a comparison in which one variable has the given value, and all others are constants.
/// Returns None if there is something else in the condition.
fn compare(
    cond: &Expression,
    var_no: usize,
    value: &Value,
    vars: &Variables,
    ns: &Namespace,
) -> Option<bool> {
    let number = |expr: &Expression, signed: bool| number(expr, signed, var_no, value, vars);

    match cond {
        Expression::More {
            left,
            right,
            signed,
            ..
        } => Some(number(left, *signed)? > number(right, *signed)?),
        Expression::MoreEqual {
            left,
            right,
            signed,
            ..
        } => Some(number(left, *signed)? >= number(right, *signed)?),
        Expression::Less {
            left,
            right,
            signed,
            ..
        } => Some(number(left, *signed)? < number(right, *signed)?),
        Expression::LessEqual {
            left,
            right,
            signed,
            ..
        } => Some(number(left, *signed)? <= number(right, *signed)?),
        Expression::Equal { left, right, .. } => {
            let signed = left.ty().is_signed_int(ns);

            Some(number(left, signed)? == number(right, signed)?)
        }
        Expression::NotEqual { left, right, .. } => {
            let signed = left.ty().is_signed_int(ns);

            Some(number(left, signed)? != number(right, signed)?)
        }
        Expression::Not { expr, .. } => Some(!compare(expr, var_no, value, vars, ns)?),
        _ => None,
    }
}

/// The number on one side of a comparison, see `compare()`.
fn number(
    expr: &Expression,
    signed: bool,
    var_no: usize,
    value: &Value,
    vars: &Variables,
) -> Option<BigInt> {
    let number = match expr {
        Expression::NumberLiteral { value, .. } => value.clone(),
        Expression::ZeroExt { expr, .. } => number(expr, false, var_no, value, vars)?,
        Expression::SignExt { expr, .. } => number(expr, true, var_no, value, vars)?,
        Expression::Variable { var_no: no, .. } => {
            let value = if *no == var_no {
                value
            } else {
                vars.get(no)?.iter().next()?
            };

            let mut bits = value.value;
            let negative = signed && bits[value.bits - 1];

            bits[value.bits..].fill(negative);

            if signed {
                BigInt::from_signed_bytes_le(&bits.into_inner())
            } else {
                BigInt::from_bytes_le(Sign::Plus, &bits.into_inner())
            }
        }
        _ => return None,
    };

    // a negative number cannot be compared with an unsigned number
    (signed || !number.is_negative()).then_some(number)
}

/// Update the Variable's map based on the incoming set of values. Returns true if there was any
/// changes in the set.
/// There is a discussion to improve this function: https://github.com/hyperledger-solang/solang/issues/934
fn update_map(var_no: usize, set: &HashSet<Value>, map: &mut Variables) -> bool {
    if let Some(existing) = map.get_mut(&var_no) {
        if existing.iter().next().is_some_and(|v| v.all_unknown()) {
            // If we already think it is unknown, nothing can improve on that
            false
        } else if let Some(v) = set.iter().find(|v| v.all_unknown()) {
            // If we are merging an unknown value, set the entire value set to unknown
            let mut set = HashSet::new();

            set.insert(v.clone());

            map.insert(var_no, set);
            true
        } else {
            let mut changes = false;
            for v in set {
                if !existing.contains(v) {
                    existing.insert(v.clone());
                    changes = true;
                }
            }

            if existing.len() > MAX_VALUES {
                let bits = existing.iter().next().unwrap().bits;

                let mut set = HashSet::new();

                set.insert(Value::unknown(bits));

                changes = true;
                map.insert(var_no, set);
            }
            changes
        }
    } else {
        // We have no existing set. Create one but folding unknown

        if set.len() > MAX_VALUES || set.iter().any(|v| v.all_unknown()) {
            let bits = set.iter().next().unwrap().bits;

            let mut set = HashSet::new();

            set.insert(Value::unknown(bits));

            map.insert(var_no, set);
        } else {
            map.insert(var_no, set.clone());
        }

        true
    }
}

/// For a given instruction, calculate the new reaching values
pub(super) fn transfer(instr: &Instr, vars: &mut Variables, ns: &Namespace) {
    match instr {
        Instr::Set { res, expr, .. } => {
            let v = expression_values(expr, vars, ns);

            vars.insert(*res, v);
        }
        Instr::Call {
            res, return_tys, ..
        } => {
            for (i, var_no) in res.iter().enumerate() {
                let mut set = HashSet::new();

                let ty = &return_tys[i];

                if track(ty) {
                    let bits = ty.bits(ns) as usize;

                    set.insert(Value::unknown(bits));

                    vars.insert(*var_no, set);
                }
            }
        }
        Instr::LoadStorage { res, ty, .. }
        | Instr::PopStorage {
            res: Some(res), ty, ..
        }
        | Instr::PopMemory { res, ty, .. } => {
            if track(ty) {
                let mut set = HashSet::new();

                let bits = ty.bits(ns) as usize;

                set.insert(Value::unknown(bits));

                vars.insert(*res, set);
            }
        }
        _ => (),
    }
}
