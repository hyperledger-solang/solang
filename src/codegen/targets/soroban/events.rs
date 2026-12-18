// SPDX-License-Identifier: Apache-2.0

use crate::codegen::cfg::{ControlFlowGraph, Instr};
use crate::codegen::expression::expression;
use crate::codegen::interface::EventEmitter;
use crate::codegen::interface::TargetCodegen;
use crate::codegen::targets::soroban::encoding::soroban_encode_arg;
use crate::codegen::targets::soroban::soroban_host_call;
use crate::codegen::vartable::Vartable;
use crate::codegen::{Expression, HostFunctions, Options};
use crate::sema::ast::{self, Function, Namespace, Type};
use num_bigint::BigInt;
use solang_parser::pt;

/// Implements [EventEmitter] for the Soroban target.
///
/// Each indexed Solidity event field becomes a topic Val in the Soroban
/// `contract_event` call. If there are no non-indexed fields, a zero Val is
/// passed as data. A single non-indexed field is passed as-is, and two or more
/// non-indexed fields are packed into a Soroban Vec in declaration order.
pub(crate) struct SorobanEventEmitter<'a> {
    pub(crate) args: &'a [ast::Expression],
    pub(crate) ns: &'a Namespace,
    pub(crate) event_no: usize,
}

impl EventEmitter for SorobanEventEmitter<'_> {
    fn selector(&self, _: usize) -> Vec<u8> {
        // Soroban events are identified by topics, not a selector discriminator.
        vec![]
    }

    fn emit(
        &self,
        contract_no: usize,
        func: &Function,
        cfg: &mut ControlFlowGraph,
        vartab: &mut Vartable,
        opt: &Options,
        target: &dyn TargetCodegen,
    ) {
        let event = &self.ns.events[self.event_no];
        let mut topics: Vec<Expression> = Vec::new();
        let mut data_args: Vec<Expression> = Vec::new();

        for (ast_exp, field) in self.args.iter().zip(event.fields.iter()) {
            let value = expression(
                ast_exp,
                cfg,
                contract_no,
                Some(func),
                self.ns,
                vartab,
                opt,
                target,
            );
            let encoded = soroban_encode_arg(value, cfg, vartab, self.ns);
            if field.indexed {
                topics.push(encoded);
            } else {
                data_args.push(encoded);
            }
        }

        // Soroban's contract_event takes a single Val for data:
        // 0 fields -> zero Val, 1 field -> that Val as-is, 2+ fields -> Vec of Vals.
        let data = match data_args.len() {
            0 => Expression::NumberLiteral {
                loc: pt::Loc::Codegen,
                ty: Type::Uint(64),
                value: BigInt::from(0u64),
            },
            1 => data_args.into_iter().next().unwrap(),
            _ => {
                let mut vec_obj = soroban_host_call(
                    &pt::Loc::Codegen,
                    "event_data_vec",
                    HostFunctions::VectorNew,
                    &Type::Uint(64),
                    vec![],
                    cfg,
                    vartab,
                );
                for arg in data_args {
                    vec_obj = soroban_host_call(
                        &pt::Loc::Codegen,
                        "event_data_vec",
                        HostFunctions::VecPushBack,
                        &Type::Uint(64),
                        vec![vec_obj, arg],
                        cfg,
                        vartab,
                    );
                }
                vec_obj
            }
        };

        cfg.add(
            vartab,
            Instr::EmitEvent {
                event_no: self.event_no,
                data,
                topics,
            },
        );
    }
}
