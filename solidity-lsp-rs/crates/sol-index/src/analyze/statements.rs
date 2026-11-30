use super::walker::Walker;
use crate::model::Ty;
use rustc_hash::FxHashMap;
use sol_syntax::ast::*;

impl<'a> Walker<'a> {
    pub fn walk_block(&mut self, block: &Block) {
        self.scopes.push(FxHashMap::default());
        for statement in &block.statements {
            self.statement(statement);
        }
        self.scopes.pop();
    }

    fn walk_parameter_local(&mut self, parameter: &Parameter) {
        self.walk_type(&parameter.type_name);
        if let Some(name) = &parameter.name {
            let ty = self.index.resolve_type(&self.context(), &parameter.type_name);
            self.declare_local(name, ty);
        }
    }

    pub fn statement(&mut self, statement: &Statement) {
        let span = statement.span();
        self.capture_before(span);
        match statement {
            Statement::Block(block) => self.walk_block(block),
            Statement::Declaration { variables, value, .. } => {
                let value_ty = value.as_ref().map(|expression| self.expression(expression));
                for variable in variables.iter().flatten() {
                    self.walk_type(&variable.type_name);
                    if let Some(name) = &variable.name {
                        let ty = self.index.resolve_type(&self.context(), &variable.type_name);
                        let ty = if ty.is_unknown() && variables.len() == 1 { value_ty.clone().unwrap_or(ty) } else { ty };
                        self.declare_local(name, ty);
                    }
                }
            }
            Statement::Expression(expression) => {
                self.expression(expression);
            }
            Statement::If { condition, then, otherwise, .. } => {
                self.expression(condition);
                self.scoped_statement(then);
                if let Some(other) = otherwise {
                    self.scoped_statement(other);
                }
            }
            Statement::For { init, condition, step, body, .. } => {
                self.scopes.push(FxHashMap::default());
                if let Some(init) = init {
                    self.statement(init);
                }
                if let Some(condition) = condition {
                    self.expression(condition);
                }
                if let Some(step) = step {
                    self.expression(step);
                }
                self.scoped_statement(body);
                self.scopes.pop();
            }
            Statement::While { condition, body, .. } => {
                self.expression(condition);
                self.scoped_statement(body);
            }
            Statement::DoWhile { body, condition, .. } => {
                self.scoped_statement(body);
                self.expression(condition);
            }
            Statement::Return { value, .. } => {
                if let Some(value) = value {
                    self.expression(value);
                }
            }
            Statement::Emit { call, .. } => {
                self.expression(call);
            }
            Statement::Revert { call, .. } => {
                if let Some(call) = call {
                    self.expression(call);
                }
            }
            Statement::Try { call, returns, body, catches, .. } => {
                self.expression(call);
                self.scopes.push(FxHashMap::default());
                for parameter in returns {
                    self.walk_parameter_local(parameter);
                }
                self.walk_block(body);
                self.scopes.pop();
                for catch in catches {
                    self.scopes.push(FxHashMap::default());
                    for parameter in &catch.parameters {
                        self.walk_parameter_local(parameter);
                    }
                    self.walk_block(&catch.body);
                    self.scopes.pop();
                }
            }
            Statement::Assembly { .. } | Statement::Break(_) | Statement::Continue(_) | Statement::Broken(_) => {}
        }
        self.capture_after(span);
    }

    fn scoped_statement(&mut self, statement: &Statement) {
        self.scopes.push(FxHashMap::default());
        self.statement(statement);
        self.scopes.pop();
    }

    pub fn unknown() -> Ty {
        Ty::Unknown
    }
}
