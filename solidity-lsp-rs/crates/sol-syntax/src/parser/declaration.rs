use super::cursor::Parser;
use crate::ast::{
    EnumDef, ErrorDef, EventDef, Item, StructDef, UserTypeDef, UsingDirective, Variable,
};
use crate::lexer::TokenKind;

impl<'a> Parser<'a> {
    pub fn parse_struct(&mut self) -> StructDef {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        self.advance();
        let name = self.expect_name();
        let mut fields = Vec::new();
        self.expect_symbol("{");
        while !self.is_symbol("}") && !self.at_end() {
            let before = self.position;
            fields.push(self.parse_parameter());
            self.expect_symbol(";");
            if self.position == before {
                self.advance();
            }
        }
        self.expect_symbol("}");
        StructDef { name, fields, span: self.span_from(start), doc }
    }

    pub fn parse_enum(&mut self) -> EnumDef {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        self.advance();
        let name = self.expect_name();
        let mut values = Vec::new();
        self.expect_symbol("{");
        while self.is_any_word() {
            values.push(self.take_name());
            if !self.eat_symbol(",") {
                break;
            }
        }
        self.expect_symbol("}");
        EnumDef { name, values, span: self.span_from(start), doc }
    }

    pub fn parse_event(&mut self) -> EventDef {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        self.advance();
        let name = self.expect_name();
        let parameters = self.parse_parameters();
        self.eat_word("anonymous");
        self.expect_symbol(";");
        EventDef { name, parameters, span: self.span_from(start), doc }
    }

    pub fn parse_error(&mut self) -> ErrorDef {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        self.advance();
        let name = self.expect_name();
        let parameters = self.parse_parameters();
        self.expect_symbol(";");
        ErrorDef { name, parameters, span: self.span_from(start), doc }
    }

    pub fn parse_user_type(&mut self) -> UserTypeDef {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        self.advance();
        let name = self.expect_name();
        self.eat_word("is");
        let underlying = self.parse_type_name();
        self.expect_symbol(";");
        UserTypeDef { name, underlying, span: self.span_from(start), doc }
    }

    pub fn parse_using(&mut self) -> UsingDirective {
        let start = self.current().span.start as usize;
        self.advance();
        let mut library = Vec::new();
        let mut functions = Vec::new();
        if self.eat_symbol("{") {
            while self.is_any_word() {
                functions.push(self.parse_name_path());
                if self.eat_word("as") {
                    self.advance();
                }
                if !self.eat_symbol(",") {
                    break;
                }
            }
            self.expect_symbol("}");
        } else {
            library = self.parse_name_path();
        }
        let mut for_type = None;
        if self.eat_word("for") {
            if self.is_symbol("*") {
                self.advance();
            } else {
                for_type = Some(self.parse_type_name());
            }
        }
        let is_global = self.eat_word("global");
        self.expect_symbol(";");
        UsingDirective { library, functions, for_type, is_global, span: self.span_from(start) }
    }

    pub fn parse_name_path(&mut self) -> Vec<crate::ast::Name> {
        let mut path = vec![self.expect_name()];
        while self.is_symbol(".") && self.token_at(1).kind == TokenKind::Word {
            self.advance();
            path.push(self.take_name());
        }
        path
    }

    pub fn parse_variable(&mut self) -> Variable {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        let type_name = self.parse_type_name();
        let mut visibility = None;
        let mut is_constant = false;
        let mut is_immutable = false;
        while self.is_any_word() {
            let word = self.current_text();
            match word {
                "public" | "private" | "internal" => visibility = Some(word.to_string()),
                "constant" => is_constant = true,
                "immutable" => is_immutable = true,
                "transient" => {}
                "override" => {
                    self.advance();
                    if self.is_symbol("(") {
                        self.skip_balanced("(", ")");
                    }
                    continue;
                }
                _ => break,
            }
            self.advance();
        }
        let name = self.expect_name();
        let value = if self.eat_symbol("=") { Some(self.parse_expression()) } else { None };
        self.expect_symbol(";");
        Variable {
            type_name,
            name,
            visibility,
            is_constant,
            is_immutable,
            value,
            span: self.span_from(start),
            doc,
        }
    }

    pub fn parse_member_or_item(&mut self) -> Option<Item> {
        if self.current().kind != TokenKind::Word {
            return None;
        }
        let word = self.current_text();
        let next_is_name = self.token_at(1).kind == TokenKind::Word;
        Some(match word {
            "pragma" => Item::Pragma(self.parse_pragma()),
            "import" => Item::Import(self.parse_import()),
            "abstract" | "contract" | "interface" | "library" => Item::Contract(self.parse_contract()),
            "function" | "modifier" | "constructor" => Item::Function(self.parse_function()),
            "fallback" | "receive" if self.is_symbol_at(1, "(") => Item::Function(self.parse_function()),
            "struct" if next_is_name => Item::Struct(self.parse_struct()),
            "enum" if next_is_name => Item::Enum(self.parse_enum()),
            "event" if next_is_name => Item::Event(self.parse_event()),
            "error" if next_is_name => Item::Error(self.parse_error()),
            "type" if next_is_name && self.is_word_at(2, "is") => Item::UserType(self.parse_user_type()),
            "using" => Item::Using(self.parse_using()),
            _ => Item::Variable(self.parse_variable()),
        })
    }
}
