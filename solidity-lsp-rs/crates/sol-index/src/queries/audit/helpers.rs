use sol_syntax::ast::Expression;

pub fn is_member_of(expression: &Expression, object: &str, member: &str) -> bool {
    match expression {
        Expression::Member { object: inner, member: name, .. } => {
            name.text == member && matches!(&**inner, Expression::Name(base) if base.text == object)
        }
        _ => false,
    }
}

pub fn root_name(expression: &Expression) -> Option<&sol_syntax::ast::Name> {
    match expression {
        Expression::Name(name) => Some(name),
        Expression::Index { object, .. } => root_name(object),
        Expression::Member { object, .. } => root_name(object),
        _ => None,
    }
}

pub fn low_level_call_name(expression: &Expression) -> Option<&str> {
    let Expression::Call { callee, .. } = expression else { return None };
    let Expression::Member { member, .. } = &**callee else { return None };
    match member.text.as_str() {
        "call" | "delegatecall" | "staticcall" | "send" | "transfer" => Some(member.text.as_str()),
        _ => None,
    }
}

pub fn callee_name(expression: &Expression) -> Option<&str> {
    let Expression::Call { callee, .. } = expression else { return None };
    match &**callee {
        Expression::Name(name) => Some(name.text.as_str()),
        Expression::Member { member, .. } => Some(member.text.as_str()),
        _ => None,
    }
}
