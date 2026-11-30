use sol_format::{format_text, Options};

#[test]
fn indents_blocks_and_continuations() {
    let input = "contract A {\nuint x;\nfunction f(uint a,\nuint b)\nexternal\nreturns (uint)\n{\nif (a > b) {\nreturn a;\n}\nreturn b;\n}\n}\n";
    let expected = "contract A {\n    uint x;\n    function f(uint a,\n        uint b)\n        external\n        returns (uint)\n    {\n        if (a > b) {\n            return a;\n        }\n        return b;\n    }\n}\n";
    assert_eq!(format_text(input, &Options::default()), expected);
}

#[test]
fn keeps_comments_and_collapses_blank_lines() {
    let input = "contract A {\n\n\n/**\n* doc\n*/\nuint x; // note { not a brace\n\n\n}\n";
    let expected = "contract A {\n\n    /**\n     * doc\n     */\n    uint x; // note { not a brace\n\n}\n";
    assert_eq!(format_text(input, &Options::default()), expected);
}

#[test]
fn braces_inside_strings_are_ignored() {
    let input = "contract A {\nstring s = \"{\";\nuint y;\n}\n";
    let expected = "contract A {\n    string s = \"{\";\n    uint y;\n}\n";
    assert_eq!(format_text(input, &Options::default()), expected);
}
