// SPDX-License-Identifier: Apache-2.0

use crate::codegen::cfg::{ControlFlowGraph, Instr, InternalCallTy};
use crate::codegen::expression::expression;
use crate::codegen::interface::EventEmitter;
use crate::codegen::interface::TargetCodegen;
use crate::codegen::targets::soroban::encoding::soroban_encode_arg;
use crate::codegen::vartable::Vartable;
use crate::codegen::{Expression, HostFunctions, Options};
use crate::sema::ast::{self, Function, Namespace, Type};
use num_bigint::BigInt;
use solang_parser::pt;

/// Implements [EventEmitter] for the Soroban target.
///
/// Each indexed Solidity event field becomes a topic Val in the Soroban
/// `contract_event` call. Non-indexed fields are packed into a Soroban Vec
/// when there is more than one. If there are no non-indexed fields, a zero
/// Val is passed as data.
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

        let data = match data_args.len() {
            0 => Expression::NumberLiteral {
                loc: pt::Loc::Codegen,
                ty: Type::Uint(64),
                value: BigInt::from(0u64),
            },
            1 => data_args.pop().unwrap(),
            _ => {
                // The host event API accepts one data Val, so preserve all
                // non-indexed values in a Vec instead of silently dropping
                // every value after the first.
                let handle_ty = Type::SorobanHandle(Box::new(Type::Void));
                let vec_no = vartab.temp_name("event_data_vec", &handle_ty);
                cfg.add(
                    vartab,
                    Instr::Call {
                        res: vec![vec_no],
                        return_tys: vec![handle_ty.clone()],
                        call: InternalCallTy::HostFunction {
                            name: HostFunctions::VectorNew.name().to_string(),
                        },
                        args: vec![],
                    },
                );

                let mut current_vec_no = vec_no;
                for value in data_args {
                    let vec_expr = Expression::Variable {
                        loc: pt::Loc::Codegen,
                        ty: handle_ty.clone(),
                        var_no: current_vec_no,
                    };
                    let next_vec_no = vartab.temp_name("event_data_vec", &handle_ty);
                    cfg.add(
                        vartab,
                        Instr::Call {
                            res: vec![next_vec_no],
                            return_tys: vec![handle_ty.clone()],
                            call: InternalCallTy::HostFunction {
                                name: HostFunctions::VecPushBack.name().to_string(),
                            },
                            args: vec![vec_expr, value],
                        },
                    );
                    current_vec_no = next_vec_no;
                }

                Expression::Variable {
                    loc: pt::Loc::Codegen,
                    ty: handle_ty,
                    var_no: current_vec_no,
                }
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
