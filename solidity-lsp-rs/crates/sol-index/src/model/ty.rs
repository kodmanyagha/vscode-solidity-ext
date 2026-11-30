use super::target::Target;

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Basic(String),
    Contract(Target),
    Struct(Target),
    Enum(Target),
    UserType(Target),
    Mapping(Box<Ty>, Box<Ty>),
    Array(Box<Ty>),
    Function(Target),
    BasicType(String),
    Creator(Box<Ty>),
    TypeOf(Target),
    Namespace(Target),
    Magic(&'static str),
    Unknown,
}

impl Ty {
    pub fn basic(name: &str) -> Ty {
        Ty::Basic(name.to_string())
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Ty::Unknown)
    }
}
