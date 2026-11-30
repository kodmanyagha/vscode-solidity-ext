use crate::ast::*;

pub enum Node<'a> {
    Statement(&'a Statement),
    Expression(&'a Expression),
}

pub fn walk_items(items: &[Item], visitor: &mut dyn FnMut(Node)) {
    for item in items {
        match item {
            Item::Contract(contract) => walk_items(&contract.members, visitor),
            Item::Function(function) => {
                for modifier in &function.modifiers {
                    for argument in &modifier.arguments {
                        walk_expression(argument, visitor);
                    }
                }
                if let Some(body) = &function.body {
                    walk_block(body, visitor);
                }
            }
            Item::Variable(variable) => {
                if let Some(value) = &variable.value {
                    walk_expression(value, visitor);
                }
            }
            _ => {}
        }
    }
}

pub fn walk_block(block: &Block, visitor: &mut dyn FnMut(Node)) {
    for statement in &block.statements {
        walk_statement(statement, visitor);
    }
}

pub fn walk_statement(statement: &Statement, visitor: &mut dyn FnMut(Node)) {
    visitor(Node::Statement(statement));
    match statement {
        Statement::Block(block) => walk_block(block, visitor),
        Statement::Declaration { value, .. } => {
            if let Some(value) = value {
                walk_expression(value, visitor);
            }
        }
        Statement::Expression(expression) => walk_expression(expression, visitor),
        Statement::If { condition, then, otherwise, .. } => {
            walk_expression(condition, visitor);
            walk_statement(then, visitor);
            if let Some(other) = otherwise {
                walk_statement(other, visitor);
            }
        }
        Statement::For { init, condition, step, body, .. } => {
            if let Some(init) = init {
                walk_statement(init, visitor);
            }
            if let Some(condition) = condition {
                walk_expression(condition, visitor);
            }
            if let Some(step) = step {
                walk_expression(step, visitor);
            }
            walk_statement(body, visitor);
        }
        Statement::While { condition, body, .. } => {
            walk_expression(condition, visitor);
            walk_statement(body, visitor);
        }
        Statement::DoWhile { body, condition, .. } => {
            walk_statement(body, visitor);
            walk_expression(condition, visitor);
        }
        Statement::Return { value, .. } => {
            if let Some(value) = value {
                walk_expression(value, visitor);
            }
        }
        Statement::Emit { call, .. } => walk_expression(call, visitor),
        Statement::Revert { call, .. } => {
            if let Some(call) = call {
                walk_expression(call, visitor);
            }
        }
        Statement::Try { call, body, catches, .. } => {
            walk_expression(call, visitor);
            walk_block(body, visitor);
            for catch in catches {
                walk_block(&catch.body, visitor);
            }
        }
        Statement::Assembly { .. } | Statement::Break(_) | Statement::Continue(_) | Statement::Broken(_) => {}
    }
}

pub fn walk_expression(expression: &Expression, visitor: &mut dyn FnMut(Node)) {
    visitor(Node::Expression(expression));
    match expression {
        Expression::Member { object, .. } => walk_expression(object, visitor),
        Expression::Call { callee, arguments, named, options, .. } => {
            walk_expression(callee, visitor);
            for argument in arguments {
                walk_expression(argument, visitor);
            }
            for item in named.iter().chain(options.iter()) {
                walk_expression(&item.value, visitor);
            }
        }
        Expression::Index { object, index, end, .. } => {
            walk_expression(object, visitor);
            if let Some(index) = index {
                walk_expression(index, visitor);
            }
            if let Some(end) = end {
                walk_expression(end, visitor);
            }
        }
        Expression::Unary { operand, .. } => walk_expression(operand, visitor),
        Expression::Binary { left, right, .. } | Expression::Assign { left, right, .. } => {
            walk_expression(left, visitor);
            walk_expression(right, visitor);
        }
        Expression::Conditional { condition, then, otherwise, .. } => {
            walk_expression(condition, visitor);
            walk_expression(then, visitor);
            walk_expression(otherwise, visitor);
        }
        Expression::Tuple { items, .. } => {
            for item in items.iter().flatten() {
                walk_expression(item, visitor);
            }
        }
        _ => {}
    }
}
