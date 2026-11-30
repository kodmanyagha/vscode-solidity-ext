use super::item::{CompletionItem, CompletionKind};

pub const TYPE_NAMES: [&str; 17] = [
    "address", "bool", "string", "bytes", "uint256", "uint8", "uint128", "uint64", "uint32", "uint16",
    "int256", "int128", "bytes32", "bytes4", "bytes20", "uint", "int",
];

const TOP_LEVEL: [&str; 11] = [
    "pragma", "import", "contract", "abstract", "interface", "library", "struct", "enum", "function", "error", "type",
];
const CONTRACT_LEVEL: [&str; 17] = [
    "function", "modifier", "constructor", "event", "error", "struct", "enum", "mapping", "using", "receive",
    "fallback", "constant", "immutable", "public", "private", "internal", "override",
];
const FUNCTION_LEVEL: [&str; 24] = [
    "if", "else", "for", "while", "do", "return", "emit", "revert", "unchecked", "try", "catch", "assembly",
    "break", "continue", "delete", "new", "memory", "storage", "calldata", "true", "false", "mapping", "payable",
    "type",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    TopLevel,
    ContractBody,
    FunctionBody,
}

pub fn keyword_items(level: Level) -> Vec<CompletionItem> {
    let words: &[&str] = match level {
        Level::TopLevel => &TOP_LEVEL,
        Level::ContractBody => &CONTRACT_LEVEL,
        Level::FunctionBody => &FUNCTION_LEVEL,
    };
    let mut items: Vec<CompletionItem> = words.iter().map(|word| keyword(word)).collect();
    if level != Level::TopLevel {
        items.extend(TYPE_NAMES.iter().map(|name| CompletionItem::simple(name, CompletionKind::TypeName)));
    }
    items
}

fn keyword(word: &str) -> CompletionItem {
    let mut item = CompletionItem::simple(word, CompletionKind::Keyword);
    item.sort_group = 6;
    item
}

pub fn snippet_items(level: Level) -> Vec<CompletionItem> {
    match level {
        Level::TopLevel => vec![
            CompletionItem::snippet("spdx", "// SPDX-License-Identifier: ${1:MIT}", "license header"),
            CompletionItem::snippet("pragma", "pragma solidity ^${1:0.8.28};", "pragma solidity"),
            CompletionItem::snippet("contract", "contract ${1:Name} {\n\t$0\n}", "contract"),
            CompletionItem::snippet("interface", "interface ${1:IName} {\n\t$0\n}", "interface"),
            CompletionItem::snippet("library", "library ${1:Name} {\n\t$0\n}", "library"),
            CompletionItem::snippet("import", "import {${2:Name}} from \"${1:path}\";", "import names"),
            CompletionItem::snippet("struct", "struct ${1:Name} {\n\t${2:uint256} ${3:value};\n}", "struct"),
            CompletionItem::snippet("enum", "enum ${1:Name} { ${2:First}, ${3:Second} }", "enum"),
            CompletionItem::snippet("error", "error ${1:Name}(${2});", "custom error"),
        ],
        Level::ContractBody => vec![
            CompletionItem::snippet("function", "function ${1:name}(${2}) ${3:external} ${4:returns (${5:uint256})} {\n\t$0\n}", "function"),
            CompletionItem::snippet("constructor", "constructor(${1}) {\n\t$0\n}", "constructor"),
            CompletionItem::snippet("modifier", "modifier ${1:name}() {\n\t$0\n\t_;\n}", "modifier"),
            CompletionItem::snippet("event", "event ${1:Name}(${2});", "event"),
            CompletionItem::snippet("error", "error ${1:Name}(${2});", "custom error"),
            CompletionItem::snippet("mapping", "mapping(${1:address} => ${2:uint256}) ${3:public} ${4:name};", "mapping"),
            CompletionItem::snippet("receive", "receive() external payable {\n\t$0\n}", "receive function"),
            CompletionItem::snippet("fallback", "fallback() external payable {\n\t$0\n}", "fallback function"),
            CompletionItem::snippet("using", "using ${1:Library} for ${2:uint256};", "using for"),
        ],
        Level::FunctionBody => vec![
            CompletionItem::snippet("if", "if (${1:condition}) {\n\t$0\n}", "if"),
            CompletionItem::snippet("ifelse", "if (${1:condition}) {\n\t$2\n} else {\n\t$0\n}", "if else"),
            CompletionItem::snippet("for", "for (uint256 ${1:i} = 0; ${1:i} < ${2:length}; ${1:i}++) {\n\t$0\n}", "for loop"),
            CompletionItem::snippet("while", "while (${1:condition}) {\n\t$0\n}", "while loop"),
            CompletionItem::snippet("require", "require(${1:condition}, \"${2:message}\");", "require"),
            CompletionItem::snippet("revert", "revert ${1:Error}(${2});", "revert with custom error"),
            CompletionItem::snippet("emit", "emit ${1:Event}(${2});", "emit event"),
            CompletionItem::snippet("unchecked", "unchecked {\n\t$0\n}", "unchecked block"),
            CompletionItem::snippet("try", "try ${1:target.call()} returns (${2:uint256 value}) {\n\t$3\n} catch {\n\t$0\n}", "try catch"),
        ],
    }
}

pub const NATSPEC_TAGS: [(&str, &str); 9] = [
    ("@notice", "Explain to an end user what this does"),
    ("@dev", "Explain to a developer"),
    ("@param", "Document a parameter"),
    ("@return", "Document a return value"),
    ("@title", "Title of the contract"),
    ("@author", "Author of the contract"),
    ("@inheritdoc", "Copy documentation from the base"),
    ("@custom:", "Custom tag"),
    ("@dev", "Developer note"),
];
