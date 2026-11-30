use super::finding::{Finding, Level};
use super::helpers::{callee_name, is_member_of, low_level_call_name, root_name};
use crate::analyze::Analysis;
use crate::file_data::FileData;
use crate::model::SymbolKind;
use crate::Index;
use sol_syntax::ast::*;
use sol_syntax::visit::{walk_block, walk_items, Node};
use sol_syntax::Span;

pub fn run_all(index: &Index, file: &FileData, analysis: &Analysis) -> Vec<Finding> {
    let mut findings = Vec::new();
    expression_checks(file, &mut findings);
    statement_checks(index, file, analysis, &mut findings);
    function_checks(index, file, analysis, &mut findings);
    pragma_checks(file, &mut findings);
    findings.sort_by_key(|item| item.span.start);
    findings
}

fn expression_checks(file: &FileData, findings: &mut Vec<Finding>) {
    walk_items(&file.syntax.items, &mut |node| {
        let Node::Expression(expression) = node else { return };
        if is_member_of(expression, "tx", "origin") {
            findings.push(Finding::new(
                expression.span(),
                Level::Medium,
                "tx-origin",
                "tx.origin used",
                "Do not use tx.origin for authorization. Use msg.sender.",
            ));
        }
        if is_member_of(expression, "block", "timestamp") {
            findings.push(Finding::new(
                expression.span(),
                Level::Low,
                "timestamp",
                "block.timestamp used",
                "Miners can move the timestamp a little. Do not use it for exact time or randomness.",
            ));
        }
        if let Some(name) = callee_name(expression) {
            match name {
                "selfdestruct" | "suicide" => findings.push(Finding::new(
                    expression.span(),
                    Level::Medium,
                    "selfdestruct",
                    "selfdestruct used",
                    "selfdestruct is deprecated and can break other contracts.",
                )),
                "delegatecall" => findings.push(Finding::new(
                    expression.span(),
                    Level::Medium,
                    "delegatecall",
                    "delegatecall used",
                    "delegatecall runs foreign code with this contract's storage. Make sure the target is trusted.",
                )),
                "sha3" | "callcode" | "throw" => findings.push(Finding::new(
                    expression.span(),
                    Level::Info,
                    "deprecated",
                    &format!("'{}' is deprecated", name),
                    "Use the current replacement (keccak256, delegatecall, revert).",
                )),
                _ => {}
            }
        }
    });
}

fn statement_checks(index: &Index, file: &FileData, analysis: &Analysis, findings: &mut Vec<Finding>) {
    walk_items(&file.syntax.items, &mut |node| {
        let Node::Statement(statement) = node else { return };
        match statement {
            Statement::Expression(expression) => {
                if let Some(name) = low_level_call_name(expression) {
                    if matches!(name, "call" | "send" | "delegatecall" | "staticcall") {
                        findings.push(Finding::new(
                            expression.span(),
                            Level::Medium,
                            "unchecked-call",
                            &format!("Result of '{}' is not checked", name),
                            "Low level calls return false on failure. Check the result.",
                        ));
                    }
                }
                check_ignored_token_result(index, analysis, expression, findings);
            }
            Statement::Assembly { span } => findings.push(Finding::new(
                *span,
                Level::Info,
                "assembly",
                "Inline assembly used",
                "Assembly skips safety checks. Review it carefully.",
            )),
            Statement::For { condition: Some(condition), span, .. }
                if length_of_state_array(index, file, analysis, condition) => {
                    findings.push(Finding::new(
                        *span,
                        Level::Gas,
                        "loop-length",
                        "Array length read in every loop turn",
                        "Copy the length of a storage array into a local variable before the loop.",
                    ));
                }
            _ => {}
        }
    });
}

fn check_ignored_token_result(index: &Index, analysis: &Analysis, expression: &Expression, findings: &mut Vec<Finding>) {
    let Expression::Call { span, .. } = expression else { return };
    let Some(record) = analysis.calls.iter().find(|record| record.span == *span) else { return };
    let Some((file, symbol_index)) = index.file_and_symbol(&record.target) else { return };
    let symbol = &file.symbols[symbol_index];
    let returns_bool = symbol.returns.len() == 1 && matches!(&symbol.returns[0], TypeName::Basic(name) if name.text == "bool");
    if returns_bool && matches!(symbol.name.as_str(), "transfer" | "transferFrom" | "approve") {
        findings.push(Finding::new(
            *span,
            Level::Medium,
            "unchecked-transfer",
            &format!("Return value of '{}' is ignored", symbol.name),
            "Some tokens return false instead of reverting. Check the result or use SafeERC20.",
        ));
    }
}

fn length_of_state_array(index: &Index, file: &FileData, analysis: &Analysis, condition: &Expression) -> bool {
    let Expression::Binary { right, left, .. } = condition else { return false };
    for side in [&**left, &**right] {
        if let Expression::Member { object, member, .. } = side {
            if member.text != "length" {
                continue;
            }
            if let Some(name) = root_name(object) {
                if let Some(usage) = analysis.use_at(name.span.start as usize) {
                    if let Some(target) = &usage.target {
                        if let Some((target_file, symbol_index)) = index.file_and_symbol(target) {
                            let _ = file;
                            if target_file.symbols[symbol_index].kind == SymbolKind::StateVariable {
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }
    false
}

fn function_checks(index: &Index, file: &FileData, analysis: &Analysis, findings: &mut Vec<Finding>) {
    let counts = index.reference_counts();
    for item in &file.syntax.items {
        let Item::Contract(contract) = item else { continue };
        for member in &contract.members {
            let Item::Function(function) = member else { continue };
            check_reentrancy(index, analysis, function, findings);
            check_public_function(file, &counts, function, findings);
        }
    }
    check_shadowing(index, file, findings);
    check_unused_private(file, &counts, findings);
}

fn check_public_function(
    file: &FileData,
    counts: &rustc_hash::FxHashMap<crate::model::Target, usize>,
    function: &Function,
    findings: &mut Vec<Finding>,
) {
    let Some(name) = &function.name else { return };
    if function.kind != FunctionKind::Function || function.visibility.as_deref() != Some("public") || function.is_virtual || function.overrides {
        return;
    }
    let Some(index) = file.by_start.get(&name.span.start) else { return };
    let internal_uses = counts.get(&file.target_of(*index)).copied().unwrap_or(0);
    if internal_uses == 0 && function.body.is_some() {
        findings.push(Finding::new(
            name.span,
            Level::Gas,
            "public-to-external",
            &format!("'{}' can be external", name.text),
            "Functions that are not called inside the contract are cheaper as external.",
        ));
    }
}

fn check_unused_private(file: &FileData, counts: &rustc_hash::FxHashMap<crate::model::Target, usize>, findings: &mut Vec<Finding>) {
    for (index, symbol) in file.symbols.iter().enumerate() {
        if symbol.kind == SymbolKind::StateVariable && symbol.visibility.as_deref() == Some("private")
            && counts.get(&file.target_of(index)).copied().unwrap_or(0) == 0 {
                findings.push(Finding::new(
                    symbol.name_span,
                    Level::Low,
                    "unused-state",
                    &format!("Private variable '{}' is never used", symbol.name),
                    "Remove it to save deployment gas.",
                ));
            }
    }
}

fn check_shadowing(index: &Index, file: &FileData, findings: &mut Vec<Finding>) {
    for symbol in &file.symbols {
        if !symbol.kind.is_local() {
            continue;
        }
        let mut current = symbol.parent;
        let mut contract_symbol = None;
        while let Some(parent) = current {
            if file.symbols[parent].kind.is_contract_like() {
                contract_symbol = Some(parent);
                break;
            }
            current = file.symbols[parent].parent;
        }
        let Some(contract_index) = contract_symbol else { continue };
        let contract = file.target_of(contract_index);
        let shadowed = index
            .find_members(&contract, &symbol.name)
            .iter()
            .any(|target| index.file_and_symbol(target).is_some_and(|(other, position)| other.symbols[position].kind == SymbolKind::StateVariable));
        if shadowed {
            findings.push(Finding::new(
                symbol.name_span,
                Level::Low,
                "shadowing",
                &format!("'{}' hides a state variable", symbol.name),
                "Rename the local variable so it does not hide the state variable.",
            ));
        }
    }
}

fn check_reentrancy(index: &Index, analysis: &Analysis, function: &Function, findings: &mut Vec<Finding>) {
    let Some(body) = &function.body else { return };
    if function.modifiers.iter().any(|modifier| modifier.path.last().is_some_and(|name| name.text.to_lowercase().contains("nonreentrant"))) {
        return;
    }
    let mut first_call: Option<Span> = None;
    let mut writes_after: Option<Span> = None;
    walk_block(body, &mut |node| {
        let Node::Expression(expression) = node else { return };
        if first_call.is_none() {
            if let Some(name) = low_level_call_name(expression) {
                if matches!(name, "call" | "transfer" | "send") {
                    first_call = Some(expression.span());
                }
            }
            return;
        }
        if writes_after.is_some() {
            return;
        }
        if let Expression::Assign { left, span, .. } = expression {
            if let Some(name) = root_name(left) {
                if is_state_variable(index, analysis, name.span.start as usize) && span.start > first_call.map(|item| item.start).unwrap_or(0) {
                    writes_after = Some(*span);
                }
            }
        }
    });
    if let (Some(call), Some(write)) = (first_call, writes_after) {
        findings.push(Finding::new(
            call,
            Level::High,
            "reentrancy",
            "State changes after an external call",
            &format!("A state variable is written at offset {} after this call. Update state before the call or use a reentrancy guard.", write.start),
        ));
    }
}

fn is_state_variable(index: &Index, analysis: &Analysis, offset: usize) -> bool {
    let Some(usage) = analysis.use_at(offset) else { return false };
    let Some(target) = &usage.target else { return false };
    index.file_and_symbol(target).is_some_and(|(file, position)| file.symbols[position].kind == SymbolKind::StateVariable)
}

fn pragma_checks(file: &FileData, findings: &mut Vec<Finding>) {
    for item in &file.syntax.items {
        if let Item::Pragma(pragma) = item {
            if pragma.name == "solidity" && (pragma.value.contains('^') || pragma.value.contains(">=")) && !pragma.value.contains('<') && !pragma.value.contains("||") {
                findings.push(Finding::new(
                    pragma.span,
                    Level::Info,
                    "floating-pragma",
                    "Floating pragma",
                    "Lock the pragma to one compiler version for contracts you deploy.",
                ));
            }
        }
    }
}
