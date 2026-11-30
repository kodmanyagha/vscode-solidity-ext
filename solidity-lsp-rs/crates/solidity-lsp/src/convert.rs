use lsp_types::{Location as LspLocation, Position, Range, Uri};
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use sol_index::file_data::FileData;
use sol_index::queries::Location;
use sol_syntax::{Position as SyntaxPosition, Span};
use std::path::{Path, PathBuf};
use std::str::FromStr;

const PATH_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'[')
    .add(b']')
    .add(b'^')
    .add(b'|')
    .add(b'\\')
    .add(b'@')
    .add(b'+')
    .add(b'!')
    .add(b'$')
    .add(b'&')
    .add(b'\'')
    .add(b'(')
    .add(b')')
    .add(b'*')
    .add(b',')
    .add(b';')
    .add(b'=')
    .add(b':');

pub fn path_to_uri(path: &Path) -> Option<Uri> {
    let text = path.to_string_lossy();
    let encoded = utf8_percent_encode(&text, PATH_SET).to_string();
    Uri::from_str(&format!("file://{}", encoded)).ok()
}

pub fn uri_to_path(uri: &Uri) -> Option<PathBuf> {
    let rest = uri.as_str().strip_prefix("file://")?;
    let decoded = percent_decode_str(rest).decode_utf8_lossy().into_owned();
    Some(PathBuf::from(decoded))
}

pub fn to_range(file: &FileData, span: Span) -> Range {
    let start = file.line_index.position(&file.text, span.start as usize);
    let end = file.line_index.position(&file.text, span.end as usize);
    Range {
        start: Position { line: start.line, character: start.column },
        end: Position { line: end.line, character: end.column },
    }
}

pub fn to_offset(file: &FileData, position: Position) -> usize {
    file.line_index.offset(&file.text, SyntaxPosition { line: position.line, column: position.character })
}

pub fn to_lsp_location(index: &sol_index::Index, location: &Location) -> Option<LspLocation> {
    let file = index.get(&location.path)?;
    Some(LspLocation { uri: path_to_uri(&location.path)?, range: to_range(&file, location.span) })
}
