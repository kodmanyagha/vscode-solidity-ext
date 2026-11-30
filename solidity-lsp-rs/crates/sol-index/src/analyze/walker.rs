use super::result::{Analysis, CallRecord, Captured, LocalVar, ResolvedUse, UseKind};
use crate::file_data::FileData;
use crate::lookup::PathPart;
use crate::lookup::TypeContext;
use crate::model::{Target, Ty};
use crate::Index;
use rustc_hash::FxHashMap;
use sol_syntax::ast::*;
use sol_syntax::Span;
use std::sync::Arc;

pub struct Walker<'a> {
    pub index: &'a Index,
    pub file: &'a Arc<FileData>,
    pub uses: Vec<ResolvedUse>,
    pub calls: Vec<CallRecord>,
    pub scopes: Vec<FxHashMap<String, LocalVar>>,
    pub contract: Option<Target>,
    pub capture_offset: Option<usize>,
    pub captured: Option<Captured>,
}

impl<'a> Walker<'a> {
    pub fn new(index: &'a Index, file: &'a Arc<FileData>, capture_offset: Option<usize>) -> Walker<'a> {
        Walker {
            index,
            file,
            uses: Vec::new(),
            calls: Vec::new(),
            scopes: Vec::new(),
            contract: None,
            capture_offset,
            captured: None,
        }
    }

    pub fn run(mut self) -> (Analysis, Option<Captured>) {
        self.snapshot();
        self.walk_imports();
        let items = &self.file.clone().syntax.items;
        self.walk_items(items);
        self.uses.sort_by_key(|item| (item.span.start, item.span.end));
        (Analysis { uses: self.uses, calls: self.calls }, self.captured)
    }

    pub fn context(&self) -> TypeContext {
        TypeContext { file: self.file.path.clone(), contract: self.contract.clone() }
    }

    pub fn push_use(&mut self, span: Span, kind: UseKind, target: Option<Target>) {
        if span.is_empty() {
            return;
        }
        self.uses.push(ResolvedUse { span, kind, target });
    }

    fn declared_target(&self, name: &Name) -> Option<Target> {
        let index = self.file.by_start.get(&name.span.start)?;
        Some(self.file.target_of(*index))
    }

    pub fn declare(&mut self, name: &Name) -> Option<Target> {
        let target = self.declared_target(name);
        self.push_use(name.span, UseKind::Declaration, target.clone());
        target
    }

    pub fn declare_local(&mut self, name: &Name, ty: Ty) {
        let Some(target) = self.declare(name) else { return };
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.text.clone(), LocalVar { name: name.text.clone(), target, ty });
        }
    }

    pub fn snapshot(&mut self) {
        let Some(_) = self.capture_offset else { return };
        let mut merged: FxHashMap<String, LocalVar> = FxHashMap::default();
        for scope in &self.scopes {
            for (name, local) in scope {
                merged.insert(name.clone(), local.clone());
            }
        }
        self.captured = Some(Captured { locals: merged.into_values().collect(), contract: self.contract.clone() });
    }

    pub fn capture_before(&mut self, span: Span) {
        if self.capture_offset.is_some_and(|offset| (span.start as usize) <= offset) {
            self.snapshot();
        }
    }

    pub fn capture_after(&mut self, span: Span) {
        if self.capture_offset.is_some_and(|offset| (span.end as usize) <= offset) {
            self.snapshot();
        }
    }

    fn walk_imports(&mut self) {
        let file = self.file.clone();
        for import in &file.imports {
            let resolved = self.index.resolve_import_path(&file.path, &import.path);
            let file_target = resolved.as_ref().map(|path| Target { file: path.clone(), name_start: 0 });
            self.push_use(import.path_span, UseKind::ImportPath, file_target.clone());
            let other = resolved.as_ref().and_then(|path| self.index.get(path));
            match &import.kind {
                ImportKind::Names(names) => {
                    for item in names {
                        let found = other
                            .as_ref()
                            .map(|other| self.index.lookup_global(other, &item.name.text))
                            .unwrap_or_default();
                        let first = found.into_iter().next();
                        self.push_use(item.name.span, UseKind::Reference, first.clone());
                        if let Some(alias) = &item.alias {
                            self.push_use(alias.span, UseKind::Alias, first);
                        }
                    }
                }
                ImportKind::Whole(Some(alias)) => self.push_use(alias.span, UseKind::Alias, file_target),
                ImportKind::Whole(None) => {}
            }
        }
    }

    pub fn walk_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Contract(contract) => self.walk_contract(contract),
                Item::Function(function) => self.walk_function(function),
                Item::Variable(variable) => {
                    self.capture_before(variable.span);
                    self.walk_type(&variable.type_name);
                    self.declare(&variable.name);
                    if let Some(value) = &variable.value {
                        self.expression(value);
                    }
                    self.capture_after(variable.span);
                }
                Item::Struct(definition) => {
                    self.declare(&definition.name);
                    for field in &definition.fields {
                        self.walk_type(&field.type_name);
                        if let Some(name) = &field.name {
                            self.declare(name);
                        }
                    }
                }
                Item::Enum(definition) => {
                    self.declare(&definition.name);
                    for value in &definition.values {
                        self.declare(value);
                    }
                }
                Item::Event(definition) => {
                    self.declare(&definition.name);
                    for parameter in &definition.parameters {
                        self.walk_type(&parameter.type_name);
                    }
                }
                Item::Error(definition) => {
                    self.declare(&definition.name);
                    for parameter in &definition.parameters {
                        self.walk_type(&parameter.type_name);
                    }
                }
                Item::UserType(definition) => {
                    self.declare(&definition.name);
                    self.walk_type(&definition.underlying);
                }
                Item::Using(using) => {
                    if !using.library.is_empty() {
                        self.walk_path(&using.library);
                    }
                    for path in &using.functions {
                        self.walk_path(path);
                    }
                    if let Some(type_name) = &using.for_type {
                        self.walk_type(type_name);
                    }
                }
                Item::Import(_) | Item::Pragma(_) => {}
            }
        }
    }

    fn walk_contract(&mut self, contract: &Contract) {
        let target = self.declare(&contract.name);
        let previous = std::mem::replace(&mut self.contract, target);
        self.capture_before(contract.span);
        for base in &contract.bases {
            self.walk_path(&base.path);
            for argument in &base.arguments {
                self.expression(argument);
            }
        }
        self.walk_items(&contract.members);
        self.capture_after(contract.span);
        self.contract = previous;
    }

    fn walk_function(&mut self, function: &Function) {
        self.capture_before(function.span);
        if let Some(name) = &function.name {
            self.declare(name);
        }
        self.scopes.push(FxHashMap::default());
        for parameter in function.parameters.iter().chain(function.returns.iter()) {
            self.walk_type(&parameter.type_name);
            if let Some(name) = &parameter.name {
                let ty = self.index.resolve_type(&self.context(), &parameter.type_name);
                self.declare_local(name, ty);
            }
        }
        for modifier in &function.modifiers {
            self.walk_path(&modifier.path);
            for argument in &modifier.arguments {
                self.expression(argument);
            }
        }
        self.snapshot_if_inside(function.span);
        if let Some(body) = &function.body {
            self.walk_block(body);
        }
        self.scopes.pop();
        self.capture_after(function.span);
    }

    fn snapshot_if_inside(&mut self, span: Span) {
        if self.capture_offset.is_some_and(|offset| span.contains(offset)) {
            self.snapshot();
        }
    }

    pub fn walk_type(&mut self, type_name: &TypeName) {
        match type_name {
            TypeName::Path(parts) => self.walk_path(parts),
            TypeName::Mapping { key, value, .. } => {
                self.walk_type(key);
                self.walk_type(value);
            }
            TypeName::Array { base, length, .. } => {
                self.walk_type(base);
                if let Some(length) = length {
                    self.expression(length);
                }
            }
            TypeName::Basic(_) | TypeName::Function { .. } | TypeName::Missing(_) => {}
        }
    }

    pub fn walk_path(&mut self, parts: &[Name]) {
        let resolved = self.index.resolve_path_parts(&self.context(), parts);
        for (name, part) in parts.iter().zip(resolved) {
            let target = match part {
                PathPart::Targets(found) => found.into_iter().next(),
                PathPart::Namespace(other) => Some(Target { file: other.path.clone(), name_start: 0 }),
                PathPart::Nothing => None,
            };
            self.push_use(name.span, UseKind::Reference, target);
        }
    }
}

impl<'a> Walker<'a> {
    pub fn with_captured(index: &'a Index, file: &'a Arc<FileData>, captured: Captured) -> Walker<'a> {
        let mut walker = Walker::new(index, file, None);
        let mut scope = FxHashMap::default();
        for local in captured.locals {
            scope.insert(local.name.clone(), local);
        }
        walker.scopes.push(scope);
        walker.contract = captured.contract;
        walker
    }
}

pub fn analyze_file(index: &Index, file: &Arc<FileData>) -> Analysis {
    Walker::new(index, file, None).run().0
}

pub fn scope_at(index: &Index, file: &Arc<FileData>, offset: usize) -> Captured {
    Walker::new(index, file, Some(offset)).run().1.unwrap_or_default()
}
