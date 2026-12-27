// SPDX-License-Identifier: Apache-2.0

use crate::codegen::cfg::{ControlFlowGraph, Instr};
use crate::codegen::expression::expression;
use crate::codegen::interface::EventEmitter;
use crate::codegen::interface::TargetCodegen;
use crate::codegen::targets::soroban::encoding::{
    soroban_encode_arg, soroban_encode_event_data, soroban_symbol,
};
use crate::codegen::vartable::Vartable;
use crate::codegen::{Expression, Options};
use crate::sema::ast::{self, Function, Namespace};
use solang_parser::pt;

/// Implements [EventEmitter] for the Soroban target.
///
/// A non-anonymous event's name becomes `topic[0]` (a `Symbol`), matching the
/// soroban-sdk convention and the EVM/Polkadot identity-topic rule; each indexed
/// Solidity field then follows as a topic Val. All non-indexed fields are packed
/// into the data Val as a `MapObject` keyed by field-name `Symbol` (the
/// soroban-sdk default `data_format = "map"`); an event with no non-indexed
/// fields emits an empty `MapObject`, matching the SDK.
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
        let mut data_fields: Vec<(String, Expression)> = Vec::new();

        // A non-anonymous event is identified by its name in topic[0] (a Symbol),
        // mirroring soroban-sdk and the EVM/Polkadot identity-topic rule. Indexed
        // fields follow in declaration order.
        if !event.anonymous {
            topics.push(soroban_symbol(
                &event.id.name,
                pt::Loc::Codegen,
                cfg,
                vartab,
                self.ns,
            ));
        }

        for (index, (ast_exp, field)) in self.args.iter().zip(event.fields.iter()).enumerate() {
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
                // Key the data Map by the field name, falling back to the field
                // position for unnamed fields (mirrors the struct→Map encoding).
                let name = field
                    .id
                    .as_ref()
                    .map(|id| id.name.clone())
                    .unwrap_or_else(|| index.to_string());
                data_fields.push((name, encoded));
            }
        }

        // Soroban's contract_event takes a single Val for data. Pack every
        // non-indexed field into one MapObject keyed by field name (empty → empty map).
        let data = soroban_encode_event_data(data_fields, pt::Loc::Codegen, cfg, vartab, self.ns);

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
