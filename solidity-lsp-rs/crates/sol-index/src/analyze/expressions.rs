use super::result::{CallRecord, LocalVar, UseKind};
use super::walker::Walker;
use crate::lookup::magic;
use crate::model::{SymbolKind, Target, Ty};
use sol_syntax::ast::*;
use sol_syntax::Span;

pub enum Resolved {
    Local(LocalVar),
    Targets(Vec<Target>),
    Namespace(Target),
    Magic(Ty),
    Nothing,
}

impl<'a> Walker<'a> {
    pub fn expression(&mut self, expression: &Expression) -> Ty {
        self.expression_with(expression, None)
    }

    pub fn expression_with(&mut self, expression: &Expression, arity: Option<usize>) -> Ty {
        match expression {
            Expression::Name(name) => self.name_expression(name, arity),
            Expression::Number(_) => Ty::basic("uint256"),
            Expression::Text(_) => Ty::basic("string"),
            Expression::Bool(_) => Ty::basic("bool"),
            Expression::Member { object, member, .. } => {
                let object_ty = self.expression(object);
                self.member_expression(&object_ty, member, arity)
            }
            Expression::Call { callee, arguments, named, options, span } => {
                for option in options {
                    self.expression(&option.value);
                }
                let callee_ty = self.expression_with(callee, Some(arguments.len() + named.len()));
                for argument in arguments {
                    self.expression(argument);
                }
                for item in named {
                    self.expression(&item.value);
                }
                if let Ty::Function(target) = &callee_ty {
                    let spans = arguments.iter().map(|argument| argument.span()).collect();
                    self.calls.push(CallRecord { target: target.clone(), span: *span, arguments: spans });
                }
                self.call_result(&callee_ty)
            }
            Expression::Index { object, index, end, .. } => {
                let object_ty = self.expression(object);
                if let Some(index) = index {
                    self.expression(index);
                }
                if let Some(end) = end {
                    self.expression(end);
                }
                index_result(object_ty, end.is_some())
            }
            Expression::Unary { operand, .. } => self.expression(operand),
            Expression::Binary { left, operator, right, .. } => {
                let left_ty = self.expression(left);
                self.expression(right);
                match operator.as_str() {
                    "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" => Ty::basic("bool"),
                    _ => left_ty,
                }
            }
            Expression::Assign { left, right, .. } => {
                let left_ty = self.expression(left);
                self.expression(right);
                left_ty
            }
            Expression::Conditional { condition, then, otherwise, .. } => {
                self.expression(condition);
                let then_ty = self.expression(then);
                self.expression(otherwise);
                then_ty
            }
            Expression::Tuple { items, .. } => {
                for item in items.iter().flatten() {
                    self.expression(item);
                }
                Ty::Unknown
            }
            Expression::New { type_name, .. } => {
                self.walk_type(type_name);
                Ty::Creator(Box::new(self.index.resolve_type(&self.context(), type_name)))
            }
            Expression::Type { type_name, .. } => match type_name {
                TypeName::Basic(name) => Ty::BasicType(crate::lookup::normal_basic_name(&name.text)),
                _ => Ty::Unknown,
            },
            Expression::Missing(_) => Ty::Unknown,
        }
    }

    pub fn pick(&self, targets: Vec<Target>, arity: Option<usize>) -> Option<Target> {
        if let Some(count) = arity {
            if targets.len() > 1 {
                let matching = targets.iter().find(|target| {
                    self.index
                        .file_and_symbol(target)
                        .is_some_and(|(file, index)| file.symbols[index].parameters.len() == count)
                });
                if let Some(found) = matching {
                    return Some(found.clone());
                }
            }
        }
        targets.into_iter().next()
    }

    pub fn resolve_name(&self, text: &str) -> Resolved {
        for scope in self.scopes.iter().rev() {
            if let Some(local) = scope.get(text) {
                return Resolved::Local(local.clone());
            }
        }
        if let Some(contract) = &self.contract {
            let found = self.index.find_members(contract, text);
            if !found.is_empty() {
                return Resolved::Targets(found);
            }
        }
        let found = self.index.lookup_global(self.file, text);
        if !found.is_empty() {
            return Resolved::Targets(found);
        }
        if let Some(other) = self.index.lookup_namespace(self.file, text) {
            return Resolved::Namespace(Target { file: other.path.clone(), name_start: u32::MAX });
        }
        self.magic_name(text)
    }

    fn magic_name(&self, text: &str) -> Resolved {
        for (name, _) in magic::MAGIC_GLOBALS {
            if name == text {
                return Resolved::Magic(Ty::Magic(name));
            }
        }
        if text == "this" {
            return match &self.contract {
                Some(contract) => Resolved::Magic(Ty::Contract(contract.clone())),
                None => Resolved::Nothing,
            };
        }
        if text == "super" {
            let base = self.contract.as_ref().and_then(|contract| self.index.direct_bases(contract).into_iter().next());
            return match base {
                Some(base) => Resolved::Magic(Ty::Contract(base)),
                None => Resolved::Nothing,
            };
        }
        for (name, _, _) in magic::GLOBAL_FUNCTIONS {
            if name == text {
                return Resolved::Magic(Ty::Magic(name));
            }
        }
        Resolved::Nothing
    }

    fn name_expression(&mut self, name: &Name, arity: Option<usize>) -> Ty {
        if name.text.is_empty() || name.text == "_" {
            return Ty::Unknown;
        }
        match self.resolve_name(&name.text) {
            Resolved::Local(local) => {
                self.push_use(name.span, UseKind::Reference, Some(local.target));
                local.ty
            }
            Resolved::Targets(targets) => {
                let target = self.pick(targets, arity);
                self.push_use(name.span, UseKind::Reference, target.clone());
                match target {
                    Some(target) => self.index.ty_of_target(&target),
                    None => Ty::Unknown,
                }
            }
            Resolved::Namespace(target) => {
                self.push_use(name.span, UseKind::Reference, None);
                Ty::Namespace(target)
            }
            Resolved::Magic(ty) => ty,
            Resolved::Nothing => {
                self.push_use(name.span, UseKind::Reference, None);
                Ty::Unknown
            }
        }
    }

    fn member_expression(&mut self, object_ty: &Ty, member: &Name, arity: Option<usize>) -> Ty {
        if member.text.is_empty() {
            return Ty::Unknown;
        }
        let (target, ty) = self.lookup_member(object_ty, &member.text, arity);
        if target.is_some() {
            self.push_use(member.span, UseKind::Reference, target);
        }
        ty
    }

    pub fn lookup_member(&self, object_ty: &Ty, name: &str, arity: Option<usize>) -> (Option<Target>, Ty) {
        let found = self.member_targets(object_ty, name);
        if let Some(target) = self.pick(found, arity) {
            let ty = self.index.ty_of_target(&target);
            return (Some(target), ty);
        }
        match self.magic_member(object_ty, name) {
            Some(ty) => (None, ty),
            None => (None, Ty::Unknown),
        }
    }

    pub fn member_targets(&self, object_ty: &Ty, name: &str) -> Vec<Target> {
        let mut found = match object_ty {
            Ty::Namespace(target) => match self.index.get(&target.file) {
                Some(other) => self.index.lookup_global(&other, name),
                None => Vec::new(),
            },
            Ty::TypeOf(target) => match self.kind_of(target) {
                Some(kind) if kind.is_contract_like() || kind == SymbolKind::Enum => self.index.find_members(target, name),
                _ => Vec::new(),
            },
            Ty::Contract(target) | Ty::Struct(target) => self.index.find_members(target, name),
            _ => Vec::new(),
        };
        let needs_using = !matches!(object_ty, Ty::Namespace(_) | Ty::TypeOf(_) | Ty::Magic(_) | Ty::Unknown);
        if found.is_empty() && needs_using && self.magic_member(object_ty, name).is_none() {
            found = self.index.using_targets(self.file, self.contract.as_ref(), object_ty, name);
        }
        found
    }

    fn kind_of(&self, target: &Target) -> Option<SymbolKind> {
        self.index.file_and_symbol(target).map(|(file, index)| file.symbols[index].kind)
    }

    pub fn magic_member(&self, object_ty: &Ty, name: &str) -> Option<Ty> {
        let items = match object_ty {
            Ty::Magic("typeinfo") => magic::type_info_members(true).into_iter().chain(magic::type_info_members(false)).collect(),
            Ty::Magic(magic_name) => magic::magic_members(magic_name),
            Ty::BasicType(basic) => magic::basic_members(basic).into_iter().filter(|(item, _)| item == "concat").collect(),
            Ty::Basic(basic) => {
                let base = if basic.starts_with("bytes") && basic != "bytes" { "bytes32" } else { basic.as_str() };
                magic::basic_members(base)
            }
            Ty::Array(_) => magic::array_members(),
            Ty::Function(_) => magic::function_members(),
            Ty::Contract(_) => magic::basic_members("address"),
            _ => Vec::new(),
        };
        items.into_iter().find(|(item, _)| item == name).map(|(_, ty)| ty)
    }

    fn call_result(&self, callee_ty: &Ty) -> Ty {
        match callee_ty {
            Ty::Function(target) => self.index.return_ty_of(target),
            Ty::TypeOf(target) => self.index.ty_from_target(target.clone()),
            Ty::BasicType(name) => Ty::Basic(name.clone()),
            Ty::Creator(inner) => (**inner).clone(),
            Ty::Mapping(_, value) => (**value).clone(),
            Ty::Array(inner) => (**inner).clone(),
            Ty::Magic("type") => Ty::Magic("typeinfo"),
            Ty::Magic(name) => magic::global_function_result(name),
            _ => Ty::Unknown,
        }
    }

    pub fn span_of(expression: &Expression) -> Span {
        expression.span()
    }
}

fn index_result(object_ty: Ty, is_slice: bool) -> Ty {
    match object_ty {
        Ty::Mapping(_, value) => *value,
        Ty::Array(inner) => {
            if is_slice {
                Ty::Array(inner)
            } else {
                *inner
            }
        }
        Ty::Basic(name) if name.starts_with("bytes") => Ty::basic("bytes1"),
        _ => Ty::Unknown,
    }
}
