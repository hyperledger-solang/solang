// SPDX-License-Identifier: Apache-2.0

use crate::pt::Loc;
use crate::sema::ast;
use crate::{
    codegen::{
        cfg::{ASTFunction, ControlFlowGraph, Instr, InternalCallTy},
        targets::soroban::{
            encoding::{soroban_decode_arg, soroban_encode_arg},
            soroban_host_call,
        },
        vartable::Vartable,
        Expression, HostFunctions, Options,
    },
    sema::ast::{Namespace, Type},
};
use num_bigint::BigInt;
use solang_parser::pt;
use std::sync::Arc;

pub fn function_dispatch(
    contract_no: usize,
    all_cfg: &mut [ControlFlowGraph],
    ns: &mut Namespace,
    _opt: &Options,
) -> Vec<ControlFlowGraph> {
    // For each function in all_cfg, we will generate a wrapper function that will call the function
    // The wrapper function will call abi_encode to encode the arguments, and then call the function

    let mut wrapper_cfgs = Vec::new();

    for (cfg_no, cfg) in all_cfg.iter_mut().enumerate() {
        // A function with modifiers is public through its outermost modifier cfg. That cfg has
        // no function_no; it keeps the function number in `modifier` instead.
        let function_no = match cfg.modifier {
            Some(no) => ASTFunction::SolidityFunction(no),
            None => cfg.function_no,
        };
        let wrapper_name = if cfg.public {
            if cfg.name.contains("constructor") {
                "__constructor".to_string()
            } else {
                let function = match function_no {
                    ASTFunction::SolidityFunction(no) => &ns.functions[no],
                    _ => unreachable!(),
                };

                if function.mangled_name_contracts.contains(&contract_no) {
                    function.mangled_name.clone()
                } else {
                    function.id.name.clone()
                }
            }
        } else {
            continue;
        };

        let mut wrapper_cfg = ControlFlowGraph::new(wrapper_name.to_string(), ASTFunction::None);

        let mut params = Vec::new();
        for p in cfg.params.as_ref() {
            let mut param =
                ast::Parameter::new_default(Type::SorobanHandle(Box::new(p.ty.clone())));
            param.id = p.id.clone();
            params.push(param);
        }

        // Soroban functions return exactly one Val. Several Solidity return values are
        // packed into one Vec, so the wrapper returns a single handle. The spec entry
        // describes that Vec as a tuple of the original return types.
        let ret_ty = match cfg.returns.as_slice() {
            [ret] => ret.ty.clone(),
            _ => Type::Void,
        };
        let returns = vec![ast::Parameter::new_default(Type::SorobanHandle(Box::new(
            ret_ty,
        )))];

        wrapper_cfg.params = Arc::new(params);
        wrapper_cfg.returns = Arc::new(returns);

        wrapper_cfg.public = true;
        wrapper_cfg.function_no = function_no;

        let mut vartab = Vartable::new(ns.next_id);

        let mut value = Vec::new();
        let mut return_tys = Vec::new();

        let mut call_returns = Vec::new();
        for arg in cfg.returns.iter() {
            let new = vartab.temp_anonymous(&arg.ty);
            value.push(Expression::Variable {
                loc: arg.loc,
                ty: arg.ty.clone(),
                var_no: new,
            });
            return_tys.push(arg.ty.clone());
            call_returns.push(new);
        }

        let decoded = decode_args(&mut wrapper_cfg, &mut vartab, ns);

        // call storage initializer if needed
        if wrapper_cfg.name == "__constructor" {
            let placeholder = Instr::Call {
                res: vec![],
                call: InternalCallTy::HostFunction {
                    name: "storage_initializer".to_string(),
                },
                return_tys: vec![],
                args: vec![],
            };
            wrapper_cfg.add(&mut vartab, placeholder);

            // Call the constructor. This also covers the implicit default
            // constructor (which has no function number): its CFG is what
            // calls the base constructors, so skipping it would silently
            // drop them for a derived contract with no constructor of its
            // own (issue #2153).
            let placeholder = Instr::Call {
                res: call_returns.clone(),
                call: InternalCallTy::Static { cfg_no },
                return_tys: vec![],
                args: decoded.clone(),
            };
            wrapper_cfg.add(&mut vartab, placeholder);
        }

        if wrapper_cfg.name != "__constructor" {
            let placeholder = Instr::Call {
                res: call_returns,
                call: InternalCallTy::Static { cfg_no },
                return_tys,
                args: decoded,
            };
            wrapper_cfg.add(&mut vartab, placeholder);
        }

        let ret = encode_return(value, ns, &mut vartab, &mut wrapper_cfg);
        wrapper_cfg.add(&mut vartab, Instr::Return { value: vec![ret] });

        vartab.finalize(ns, &mut wrapper_cfg);
        cfg.public = false;
        wrapper_cfgs.push(wrapper_cfg);
    }

    wrapper_cfgs
}

fn decode_args(
    wrapper_cfg: &mut ControlFlowGraph,
    vartab: &mut Vartable,
    ns: &Namespace,
) -> Vec<Expression> {
    let mut args = Vec::new();

    let params = wrapper_cfg.params.clone();

    for (i, arg) in params.iter().enumerate() {
        // An unread `Context[]` (e.g. an account that only checks signatures) is not decoded.
        if let Type::SorobanHandle(ty) = &arg.ty {
            if is_context_array(ty, ns) && !param_is_read(&wrapper_cfg.function_no, i, ns) {
                args.push(Expression::AllocDynamicBytes {
                    loc: pt::Loc::Codegen,
                    ty: *ty.clone(),
                    size: Box::new(Expression::NumberLiteral {
                        loc: pt::Loc::Codegen,
                        ty: Type::Uint(32),
                        value: BigInt::from(0),
                    }),
                    initializer: None,
                });
                continue;
            }
        }

        let arg = Expression::FunctionArg {
            loc: pt::Loc::Codegen,
            ty: arg.ty.clone(),
            arg_no: i,
        };

        let decoded = soroban_decode_arg(arg.clone(), wrapper_cfg, vartab, ns, None);

        args.push(decoded);
    }

    args
}

fn is_context_array(ty: &Type, ns: &Namespace) -> bool {
    matches!(ty, Type::Array(elem, _)
        if matches!(elem.as_ref(), Type::Struct(ast::StructType::UserDefined(n)) if ns.is_soroban_context(*n)))
}

fn param_is_read(function_no: &ASTFunction, param_no: usize, ns: &Namespace) -> bool {
    let ASTFunction::SolidityFunction(function_no) = function_no else {
        return true;
    };
    let symtable = &ns.functions[*function_no].symtable;
    symtable.arguments[param_no].is_some_and(|var_no| symtable.vars[&var_no].read)
}

fn encode_return(
    returns: Vec<Expression>,
    ns: &Namespace,
    vartab: &mut Vartable,
    cfg: &mut ControlFlowGraph,
) -> Expression {
    match returns.len() {
        0 => Expression::NumberLiteral {
            loc: Loc::Codegen,
            ty: Type::Uint(64),
            value: BigInt::from(2),
        },
        1 => soroban_encode_arg(returns[0].clone(), cfg, vartab, ns),
        _ => {
            // Multiple return values are returned as a Vec, the way Rust contracts return tuples.
            let mut vec_obj = soroban_host_call(
                &Loc::Codegen,
                "ret_vec",
                HostFunctions::VectorNew,
                &Type::Uint(64),
                vec![],
                cfg,
                vartab,
            );
            for ret in returns {
                let encoded = soroban_encode_arg(ret, cfg, vartab, ns);
                vec_obj = soroban_host_call(
                    &Loc::Codegen,
                    "ret_vec",
                    HostFunctions::VecPushBack,
                    &Type::Uint(64),
                    vec![vec_obj, encoded],
                    cfg,
                    vartab,
                );
            }
            vec_obj
        }
    }
}
