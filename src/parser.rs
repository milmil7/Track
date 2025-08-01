use crate::interptreter::NativeFn;

use crate::lexer::{Lexer, Token};
use crate::type_::TypeAnnotation;
use chumsky::prelude::*;
use logos::Span;
use std::fmt;
use std::ops::Range;
use chumsky::text::ident;

pub static BUILTIN_COMMANDS: &[&str] = &[ ]; 
pub static BUILTIN_FUNCTIONS_: &[&str] = &[];      
#[derive(Debug, Clone, PartialEq)]
pub enum PatternParser {
    Wildcard,                    
    Ident(String),               
    Number(f64),
    Str(String),
    Array(Vec<PatternParser>),         
    Object(Vec<(String, PatternParser)>), 
    
}

#[derive(Debug, Clone)]
pub enum RedirectTarget {
    Stdout,
    Stderr,
    Stdin,
    Fd(u8),
}

#[derive(Debug, Clone,PartialEq)]
pub enum RedirectKind {
    Output,        
    OutputAppend,  
    Input,         
    
}

#[derive(Debug, Clone,PartialEq)]
pub struct Redirect {
    pub fd: Option<u8>,         
    pub kind: RedirectKind,
    pub target: Expr,           
}

#[derive(Clone)]
pub struct Function {
    pub name: String,                           
    pub params: Vec<(String, Option<TypeAnnotation>)>, 
    pub ret_type: Option<TypeAnnotation>,       
    pub body: Vec<Stmt>,                
    pub is_async: bool,                         
    pub builtin: Option<NativeFn>, 
    pub span: Range<usize>,                     
}

impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.params == other.params
            && self.ret_type == other.ret_type
            && self.body == other.body
            && self.is_async == other.is_async
            && self.span == other.span
        
    }
}

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Function")
            .field("name", &self.name)
            .field("params", &self.params)
            .field("ret_type", &self.ret_type)
            .field("body", &self.body)
            .field("is_async", &self.is_async)
            .field("builtin", &self.builtin.is_some()) 
            .field("span", &self.span)
            .finish()
    }
}


#[derive(Debug,Clone,PartialEq)]
pub struct ArgDef {
    pub name: String,
    pub flag: String,
    pub default: Option<String>,
    pub required: bool,
}

#[derive(Debug,Clone,PartialEq)]
pub enum Stmt {
    Ignore {
        span: Range<usize>,
    },
    TryCatch {
        try_block: Vec<Stmt>,
        catch_param: Expr,
        catch_block: Vec<Stmt>,
        span: Range<usize>,
    },
    Pipeline {
        pipeline: Pipeline,
        span: Range<usize>,
    },
    If {
        cond: Expr,
        body: Vec<Stmt>,
        else_body: Option<Vec<Stmt>>,
        span: Range<usize>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Range<usize>,
    },
    For {
        var: String,
        iterable: Expr,
        body: Vec<Stmt>,
        span: Range<usize>,
    },
    Let {
        name: String,
        ty: Option<TypeAnnotation>, 
        init: Option<Expr>,
        is_const: bool,
        span: Range<usize>,
    },Set {
        name: String,
        ty: Option<TypeAnnotation>, 
        init: Option<Expr>,
        is_const: bool,
        span: Range<usize>,
    },
    Return {
        value: Option<Expr>,
        span: Range<usize>,
    },
    Break {
        span: Range<usize>,
    },
    Continue {
        span: Range<usize>,
    },
    Block {
        stmts: Vec<Stmt>,
        span: Range<usize>,
    },
    Expr {
        expr: Expr,
        span: Range<usize>,
    },
    Function{
        _fn:Function
    },
    Command_Def {
        name: String,     
        body: Vec<Stmt>,
        span: Range<usize>,       
    },
    Switch {
        expr: Expr,
        cases: Vec<(PatternParser, Vec<Stmt>)>,  
        default: Option<Vec<Stmt>>,
        span: Range<usize>,
    },
    Select {
        expr: Expr,
        cases: Vec<(PatternParser, Vec<Stmt>)>,
        default: Option<Vec<Stmt>>,
        span: Range<usize>,
    },
    Until {
        cond: Expr,
        body: Vec<Stmt>,
        span: Range<usize>,
    },
    Command {
        name: String,
        args: Vec<String>,
        redirects: Vec<Redirect>,
        span: Range<usize>,
    },
    
    
    
    
    
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
        span: Range<usize>,
    },
    Import {
        spec: ImportSpec,
        path: String,
        span: Range<usize>,
    },
    Export {
        spec: ExportSpec,
        span: Range<usize>,
    },
    BuiltinCommand {
        name: String,
        args: Vec<String>,
        span: Range<usize>,
    },
    BuiltinFunction {
        name: String,
        args: Vec<Expr>,
        span: Range<usize>,
    },
}

fn try_catch_parser(
    stmt_p: impl Parser<Token, Stmt, Error = Simple<Token>> + Clone + 'static
) -> impl Parser<Token, Stmt, Error = Simple<Token>> {

    let block = stmt_p
        .clone()
        .repeated()
        .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)));

    skip_ws(just(Token::Try))
        .ignore_then(skip_ws(block.clone()))
        .then_ignore(just(Token::Catch))
        .then(
            ident_parser()
                .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
        )
        .then(skip_ws(block.clone()))
        .map_with_span(|((try_block, catch_param), catch_block), span| {
            Stmt::TryCatch {
                try_block,
                catch_param,
                catch_block,
                span
            }
        })
}


impl Stmt {
    pub fn span_is(&self) -> Range<usize> {
        match self {
            Stmt::Ignore { span , .. } => {span.clone()}
            Stmt::Pipeline { span , .. } => {span.clone()}
            Stmt::If { span , .. } => {span.clone()}
            Stmt::While { span , .. } => {span.clone()}
            Stmt::For { span , .. } => {span.clone()}
            Stmt::Let { span , .. } => {span.clone()}
            Stmt::Set { span , .. } => {span.clone()}
            Stmt::Return { span , .. } => {span.clone()}
            Stmt::Break { span , .. } => {span.clone()}
            Stmt::Continue { span , .. } => {span.clone()}
            Stmt::Block { span , .. } => {span.clone()}
            Stmt::Expr { span , .. } => {span.clone()}
            Stmt::Function { _fn } => {_fn.span.clone()}
            Stmt::Switch { span , .. } => {span.clone()}
            Stmt::Select { span , .. } => {span.clone()}
            Stmt::Until { span , .. } => {span.clone()}
            Stmt::Command { span , .. } => {span.clone()}
            Stmt::Call { span , .. } => {span.clone()}
            Stmt::Import { span , .. } => {span.clone()}
            Stmt::Export { span , .. } => {span.clone()}
            Stmt::BuiltinCommand {span, ..} => {span.clone()}
            Stmt::BuiltinFunction {span, ..} => {span.clone()}
            Stmt::TryCatch {span, ..} => {span.clone()}
            Stmt::Command_Def { name, body, span } => {span.clone()},
        }
    }
}
#[derive(Debug,Clone,PartialEq)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub redirects: Vec<Redirect>,
}
#[derive(Debug,Clone,PartialEq)]
pub enum ImportSpec {
    Specific(Vec<(String, Option<String>)>), 
    AllExcept(Vec<String>),                  
    All,                                    
    Default,                                
    Namespace(String),                      
}

#[derive(Debug,Clone,PartialEq)]
pub enum ExportSpec {
    Specific(Vec<(String, Option<String>)>), 
    All,
    Default(String),                         
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64, Range<usize>),
    Bool(bool, Range<usize>),
    Ident(String, Range<usize>),
    Str(String, Range<usize>),
    Array(Vec<Expr>, Range<usize>),
    Object(Vec<(String, Expr)>, Range<usize>),
    Binary(Box<Expr>, BinOp, Box<Expr>, Range<usize>),
    Paren(Box<Expr>, Range<usize>),
    Unary(UnOp, Box<Expr>, Range<usize>),
    Member {
        object: Box<Expr>,
        property: String,
        call: Option<Vec<Expr>>, 
        span: Range<usize>,
    },
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
        span: Range<usize>,
    },
    CommandSubstitution(String, Range<usize>),
    Variable(String, Range<usize>),
    CommandWithRedirect {
        command: Box<Expr>,
        args: Vec<Expr>,
        redirects: Vec<Redirect>,
        span: Range<usize>,
    },
    Lambda {
        params: Vec<String>,
        body: Vec<Stmt>,
        span: Range<usize>,
    },
}

impl Expr {
    pub fn span(&self) -> Range<usize> {
        match self {
            Expr::Number(_, span) => {span.clone()}
            Expr::Bool(_, span) => {span.clone()}
            Expr::Ident(_, span) => {span.clone()}
            Expr::Str(_, span) => {span.clone()}
            Expr::Array(_, span) => {span.clone()}
            Expr::Object(_, span) => {span.clone()}
            Expr::Binary(_, _, _, span) => {span.clone()}
            Expr::Paren(_, span) => {span.clone()}
            Expr::Unary(_, _, span) => {span.clone()}
            
            Expr::Call { span , .. } => {span.clone()}
            Expr::CommandSubstitution(_, span) => {span.clone()}
            Expr::Variable(_, span) => {span.clone()}
            Expr::CommandWithRedirect { span, .. } => {span.clone()}
            Expr::Lambda { span, .. } => {span.clone()}
            Expr::Member { span, .. } => {span.clone()}
        }
    }
    pub fn as_str(&self) -> String {
        match self {
            Expr::Number(x,..) => {x.to_string()}
            Expr::Ident(x,..) => {x.to_string()}
            Expr::Bool(x,..) => {x.to_string()}
            Expr::Str(x,..) => {x.to_string()}
            Expr::Array(..) => {"".to_string()}
            Expr::Object(..) => {"".to_string()}
            Expr::Binary(_, _, _,..) => {"".to_string()}
            Expr::Paren(..) => {"".to_string()}
            Expr::Unary(_, _,..) => {"".to_string()}
            Expr::Member { .. } => {"".to_string()}
            Expr::Call { .. } => {"".to_string()}
            Expr::CommandSubstitution(x,..) => {x.to_string()}
            Expr::Variable(x,..) => {x.to_string()}
            Expr::CommandWithRedirect { .. } => {"".to_string()}
            
            
            Expr::Lambda { .. } => {"".to_string()}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    LogicalAnd,
    LogicalOr,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    LeftShift,
    DoubleChevron,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    LogicalNot,
    BitwiseNot,
    Negate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pipeline(pub Vec<Command>);


fn alias_name() -> impl Parser<Token, Option<String>, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::As))
        .ignore_then(skip_ws(select! { Token::Identifier(name) => name.clone() }))
        .or_not()
}

fn named_import() -> impl Parser<Token, (String, Option<String>), Error = Simple<Token>> + Clone {
    skip_ws(select! { Token::Identifier(name) => name.clone() })
    .then(alias_name())
}

fn named_imports() -> impl Parser<Token, Vec<(String, Option<String>)>, Error = Simple<Token>> + Clone {
    named_import()
        .separated_by(skip_ws(just(Token::Comma)))
        .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
}

fn all_except() -> impl Parser<Token, Vec<String>, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::All))
        .ignore_then(skip_ws(just(Token::Except)))
        .ignore_then(
            skip_ws(select! { Token::Identifier(name) => name.clone() })
                .separated_by(skip_ws(just(Token::Comma)))
                .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
        )
}

fn namespace_import() -> impl Parser<Token, String, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::Star))
        .ignore_then(skip_ws(just(Token::As)))
        .ignore_then(skip_ws(select! { Token::Identifier(name) => name.clone() }))
}

fn import_spec() -> impl Parser<Token, ImportSpec, Error = Simple<Token>> + Clone {
    
    let default_import = skip_ws(just(Token::DefaultExport)).map(|_| ImportSpec::Default);

    let all_except_import = all_except().map(ImportSpec::AllExcept);

    let all_import = skip_ws(skip_ws(just(Token::All))).map(|_| ImportSpec::All);

    let namespace = namespace_import().map(ImportSpec::Namespace);

    let specific = named_imports().map(ImportSpec::Specific);

    default_import
        .or(all_except_import)
        .or(all_import)
        .or(namespace)
        .or(specific)
}

fn import_stmt() -> impl Parser<Token, Stmt, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::Import))
        .ignore_then(import_spec())
        .then_ignore(skip_ws(just(Token::From)))
        .then(skip_ws(select! { Token::String(path) => path.clone() }))
        .then_ignore(skip_ws(just(Token::SemiColon)))
        .map_with_span(|(spec, path),span| Stmt::Import { spec, path, span })
}

fn named_export() -> impl Parser<Token, (String, Option<String>), Error = Simple<Token>> + Clone {
    skip_ws(select! { Token::Identifier(name) => name.clone() })
    .then(alias_name())
}

fn named_exports() -> impl Parser<Token, Vec<(String, Option<String>)>, Error = Simple<Token>> + Clone {
    named_export()
        .separated_by(skip_ws(just(Token::Comma)))
        .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
}

fn export_spec() -> impl Parser<Token, ExportSpec, Error = Simple<Token>> + Clone {
    let default_export = skip_ws(just(Token::DefaultExport))
        .ignore_then(skip_ws(select! { Token::Identifier(name) => name.clone() }))
        .map(ExportSpec::Default);

    let all_export = skip_ws(just(Token::All)).map(|_| ExportSpec::All);

    let specific = named_exports().map(ExportSpec::Specific);

    default_export
        .or(all_export)
        .or(specific)
}

fn export_stmt() -> impl Parser<Token, Stmt, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::Export))
        .ignore_then(export_spec())
        .then_ignore(skip_ws(just(Token::SemiColon)))
        .map_with_span(|spec,span| Stmt::Export { spec, span })
}

fn pattern_parser() -> impl Parser<Token, PatternParser, Error = Simple<Token>> + Clone {
    recursive(|pattern| {
        let wildcard = skip_ws(just(Token::Star)).map(|_| PatternParser::Wildcard);

        let number = skip_ws(select! { Token::Number(n) => PatternParser::Number(n.parse().unwrap()) });
        let string = skip_ws(select! { Token::String(s) => PatternParser::Str(s) });
        let ident = skip_ws(select! { Token::Identifier(name) => PatternParser::Ident(name) });

        let array = pattern
            .clone()
            .separated_by(skip_ws(just(Token::Comma)))
            .delimited_by(skip_ws(just(Token::LeftBracket)), skip_ws(just(Token::RightBracket)))
            .map(PatternParser::Array)
            .boxed();

        let key_parser = select! {
            Token::Identifier(ident) => ident,
            Token::String(s) => s,
        };

        let object = skip_ws(key_parser)
            .then_ignore(skip_ws(just(Token::Colon)))
            .then(pattern.clone())
            .separated_by(skip_ws(just(Token::Comma)))
            .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)))
            .map(PatternParser::Object);

        object
            .or(array)
            .or(wildcard)
            .or(number)
            .or(string)
            .or(ident)
            .boxed()
    })
}
fn token_to_binop(token: &Token) -> Option<BinOp> {
    use BinOp::*;
    match token {
        Token::Plus => Some(Add),
        Token::Minus => Some(Sub),
        Token::Star => Some(Mul),
        Token::Slash => Some(Div),
        Token::Equal => Some(Equal),
        Token::NotEqual => Some(NotEqual),
        Token::Less => Some(Less),
        Token::Greater => Some(Greater),
        Token::LessEqual => Some(LessEqual),
        Token::GreaterEqual => Some(GreaterEqual),
        Token::Assign => Some(Assign),
        _ => None,
    }
}

fn redirect_fd() -> impl Parser<Token, Option<u8>, Error = Simple<Token>> + Clone {
    skip_ws(select! {
        Token::Number(s) => {
            s.parse::<u8>().unwrap_or(0)
        }
    })
    .or_not()
}

fn redirect_kind() -> impl Parser<Token, RedirectKind, Error = Simple<Token>> + Clone {
    skip_ws(just(Token::Greater)).map(|_| RedirectKind::Output)
        .or(skip_ws(just(Token::DoubleChevron)).map(|_| RedirectKind::OutputAppend))
        .or(skip_ws(just(Token::Less)).map(|_| RedirectKind::Input))
}

fn redirect(expr_p: impl Parser<Token, Expr, Error = Simple<Token>> + Clone) -> impl Parser<Token, Redirect, Error = Simple<Token>> + Clone {
    redirect_fd()
        .then(redirect_kind())
        .then(expr_p)
        .map(|((fd, kind), target)| Redirect { fd, kind, target })
}

fn redirects(expr_p: impl Parser<Token, Expr, Error = Simple<Token>> + Clone) -> impl Parser<Token, Vec<Redirect>, Error = Simple<Token>> + Clone {
    redirect(expr_p).repeated()
}

fn array_parser(expr_parser: impl Parser<Token, Expr, Error = Simple<Token>> + Clone) -> impl Parser<Token, Expr, Error = Simple<Token>> {
    expr_parser
        .clone()
        .separated_by(skip_ws(just(Token::Comma)))
        .delimited_by(skip_ws(just(Token::LeftBracket)), skip_ws(just(Token::RightBracket)))
        .map_with_span(Expr::Array)
}

fn object_parser(expr_parser: impl Parser<Token, Expr, Error = Simple<Token>> + Clone) -> impl Parser<Token, Expr, Error = Simple<Token>> {
    
    let key_parser = select! {
        Token::Identifier(ident) => ident,
        Token::String(s) => s,
    };

    skip_ws(key_parser)
        .then_ignore(skip_ws(just(Token::Colon)))
        .then(expr_parser.clone())
        .separated_by(skip_ws(just(Token::Comma)))
        .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)))
        .map_with_span(|pairs: Vec<(String, Expr)>,span| Expr::Object(pairs,span))
}

fn expr_parser_(stmt_parser: Recursive<Token, Stmt, Simple<Token>>) -> impl Parser<Token, Expr, Error = Simple<Token>> + Clone {
    recursive(|assign| {
        
        let lambda = lambda_parser(stmt_parser.clone());
        let number = skip_ws(select! { Token::Number(n) => n.parse::<f64>().unwrap() })
            .map_with_span(|value, span| Expr::Number(value, span));
        let identifier = skip_ws(select! { Token::Identifier(name) => name })
            .map_with_span(|name, span| Expr::Ident(name, span));
        let string = skip_ws(select! { Token::String(s) => s })
            .map_with_span(|s, span| Expr::Str(s, span));
        let variable = skip_ws(select! { Token::Variable(v) => v })
            .map_with_span(|v, span| Expr::Variable(v, span));
        let command_substitution = skip_ws(select! { Token::CommandSubstitution(cmd) => cmd })
            .map_with_span(|cmd, span| Expr::CommandSubstitution(cmd, span));
        let array = array_parser(assign.clone());
        let object = object_parser(assign.clone());

        let atom = number
            .or(identifier)
            .or(lambda)
            .or(string)
            .or(variable)
            .or(command_substitution)
            .or(array)
            .or(object)
            .or(assign.clone()
                .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
                .map_with_span(|e, span| Expr::Paren(Box::new(e), span)))
            .boxed();

        
        let memb = {
            let member_access = atom.clone().then(
                (just(Token::AtSign)
                    .ignore_then(select! {
                        Token::Identifier(name) => name,
                    }
                        .map_with_span(|name, span| (name, span))))
                    .repeated()
            ).foldl(|object, (property, span)| {
                Expr::Member {
                    object: Box::new(object),
                    property,
                    span,
                    call:None
                }
            });

            let args = assign.clone()
                .separated_by(just(Token::Comma))
                .allow_trailing()
                .delimited_by(just(Token::LeftParen), just(Token::RightParen));

            member_access
                .then(args.map_with_span(|args, span| (args, span)).or_not())
                .map(|(callee, maybe_call)| {
                    if let Some((arguments, span)) = maybe_call {
                        Expr::Call {
                            callee: Box::new(callee),
                            arguments,
                            span,
                        }
                    } else {
                        callee
                    }
                })
        };

        
        let unary = skip_ws(just(Token::Minus)).to(UnOp::Negate)
            .or(skip_ws(just(Token::LogicalNot)).to(UnOp::LogicalNot))
            .or(skip_ws(just(Token::BitwiseNot)).to(UnOp::BitwiseNot))
            .repeated()
            .then(memb)
            .map_with_span(|(ops, expr), span| {
                ops.into_iter().rev().fold(expr, |expr, op| Expr::Unary(op, Box::new(expr), span.clone()))
            });

        
        let product = unary.clone()
            .then(
                skip_ws(just(Token::Star)).or(skip_ws(just(Token::Slash)))
                    .then(unary.clone())
                    .repeated()
            )
            .foldl(|lhs, (op, rhs)| {
                let binop = match op {
                    Token::Star => BinOp::Mul,
                    Token::Slash => BinOp::Div,
                    _ => unreachable!(),
                };
                Expr::Binary(Box::new(lhs.clone()), binop, Box::new(rhs.clone()),
                             Range { start: lhs.span().start, end: rhs.span().end })
            }).boxed();

        let sum = product.clone()
            .then(
                skip_ws(just(Token::Plus)).or(skip_ws(just(Token::Minus)))
                    .then(product.clone())
                    .repeated()
            )
            .foldl(|lhs, (op, rhs)| {
                let binop = match op {
                    Token::Plus => BinOp::Add,
                    Token::Minus => BinOp::Sub,
                    _ => unreachable!(),
                };
                Expr::Binary(Box::new(lhs.clone()), binop, Box::new(rhs.clone()),
                             Range { start: lhs.span().start, end: rhs.span().end })
            }).boxed();

        let cmp = sum.clone()
            .then(
                skip_ws(just(Token::Equal))
                    .or(skip_ws(just(Token::NotEqual)))
                    .or(skip_ws(just(Token::Less)))
                    .or(skip_ws(just(Token::Greater)))
                    .or(skip_ws(just(Token::LessEqual)))
                    .or(skip_ws(just(Token::GreaterEqual)))
                    .then(sum)
                    .repeated()
            )
            .foldl(|lhs, (op, rhs)| {
                let binop = token_to_binop(&op).unwrap();
                Expr::Binary(Box::new(lhs.clone()), binop, Box::new(rhs.clone()),
                             Range { start: lhs.span().start, end: rhs.span().end })
            }).boxed();

        
        cmp.clone()
            .then(
                skip_ws(just(Token::Assign))
                    .ignore_then(assign.clone())
                    .repeated()
            )
            .foldl(|lhs, rhs| {
                Expr::Binary(Box::new(lhs.clone()), BinOp::Assign, Box::new(rhs.clone()),
                             Range { start: lhs.span().start, end: rhs.span().end })
            })
    })
}

enum PostfixExpr {
    MemberAccess(String,Range<usize>),
    Call(Vec<Expr>,Range<usize>),
}

fn lambda_parser(stmt_parser: impl Parser<Token, Stmt, Error = Simple<Token>> + Clone) -> impl Parser<Token, Expr, Error = Simple<Token>> + Clone {
    let ident_parser = skip_ws(select! { Token::Identifier(name) => name.clone() });

    let params = ident_parser
        .separated_by(skip_ws(just(Token::Comma)))
        .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)));

    let body = stmt_parser
        .repeated()
        .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)));

    params
        .then_ignore(skip_ws(just(Token::Arrow)))
        .then(body)
        .map_with_span(|(params, body),span| Expr::Lambda { params, body , span})
}

fn ident_parser() -> impl Parser<Token, Expr, Error = Simple<Token>> {
    skip_ws(select! { Token::Identifier(ident) => Expr::Ident(ident,Range::default()) })
}

fn arguments_parser(expr_parser: impl Parser<Token, Expr, Error = Simple<Token>> + Clone) -> impl Parser<Token, Vec<Expr>, Error = Simple<Token>> {
    expr_parser.clone()
        .separated_by(skip_ws(just(Token::Comma)))
        .allow_trailing()
        .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)))
}

fn member_access_parser() -> impl Parser<Token, PostfixExpr, Error = Simple<Token>> {
    skip_ws(just(Token::Dot))
        .ignore_then(skip_ws(select! { Token::Identifier(ident) => ident.clone() }))
        .map_with_span(PostfixExpr::MemberAccess)
}






fn if_stmt(expr_p: impl Parser<Token, Expr, Error = Simple<Token>> + Clone + 'static, stmt_p: impl Parser<Token, Stmt, Error = Simple<Token>> + Clone + 'static) -> impl Parser<Token, Stmt, Error = Simple<Token>> + Clone {
    recursive(|if_parser| {
        let block = stmt_p.clone().repeated().delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)));

        let simple_if = skip_ws(just(Token::If))
            .ignore_then(expr_p.clone().delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen))))
            .then(block.clone());

        simple_if.then(
            skip_ws(just(Token::Else))
                .ignore_then(
                    
                    if_parser.clone()
                        .or(block.clone().map_with_span(|x,span| Stmt::Block { stmts:x,span}))
                )
                .or_not(),
        )
            .map_with_span(|((cond, body), else_body),span| {
                Stmt::If {
                    cond,
                    body,
                    else_body: else_body.map(|stmt,| match stmt {
                        Stmt::Block { stmts,.. } => Some(stmts),
                        Stmt::If { cond, body, else_body,span } => Some(vec![Stmt::If { cond, body, else_body,span }]),
                        other => Some(vec![other]),
                    }).flatten(),
                    span
                }
            })
    })
}




































fn skip_ws<'a, P, O>(p: P) -> impl Parser<Token, O, Error = Simple<Token>> + Clone
where
    P: Parser<Token, O, Error = Simple<Token>> + Clone,
{
    p.then_ignore(
        select! {
            Token::Whitespace(_) => (),
            Token::Newline => (),
            Token::CMT(_) => (),
            Token::CMT2(_) => (),
            Token::EOF => (),
        }
            .repeated()
    )
}

fn stmt() -> impl Parser<Token, Stmt, Error = Simple<Token>> + Clone {
    recursive(|stmt_parser| {
        let expr_p = skip_ws(expr_parser_(stmt_parser.clone()));

        let base_command = skip_ws(expr_p.clone());
        let dash = skip_ws(just(Token::Minus));
        let at_sign = skip_ws(just(Token::AtSign));

        let identifier = skip_ws( select! { Token::Identifier(ident) => ident.clone() });
        let string = skip_ws( select! { Token::String(s) => s.clone() });
        let number = skip_ws( select! { Token::Number(n) => n.clone() });
        let path = skip_ws(select! { Token::Path(p) => p });


        let dash_identifier = skip_ws(dash.clone())
            .ignore_then(identifier.clone())
            .map(|id| format!("-{}", id));

        let at_identifier = skip_ws(at_sign.clone())
            .ignore_then(identifier.clone().or(path.clone()))
            .map(|id| format!("@{}", id));


        let dash_number = dash
            .ignore_then(number.clone())
            .map(|num| format!("-{}", num));

        let call_stmt = expr_p
            .clone()
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|expr, span| {
                if let Expr::Call { callee, arguments, span } = expr {
                    Stmt::Call { callee, arguments, span }
                } else {
                    Stmt::Expr { expr, span }
                }
            });

        let dot = skip_ws(just(Token::Dot).to(".".to_string()));
        let dotdot = skip_ws(just(Token::DotDot).to("..".to_string()));
        let eq = skip_ws(just(Token::Assign))
            .then(dash_identifier.clone()
                .or(dash_number.clone())
                .or(identifier.clone())
                .or(string.clone())
                .or(number.clone())
                .or(dot.clone())
                .or(dotdot.clone())
                .or(path.clone()))
                        .map(|(_,y)| {
                            format!("={y}")
                        });

        let arg_parser = dash_identifier
            .or(at_identifier.clone())
            .or(dash_number)
            .or(identifier.clone())
            .or(string.clone())
            .or(number)
            .or(eq)
            .or(dot)
            .or(dotdot)
            .or(path);
        let args_parser = arg_parser.clone().repeated();

        let ws_stmt = select! { Token::Whitespace(_x) => "" }
            .map_with_span(|_e, span| {Stmt::Ignore {span}});
        let nl_stmt = select! { Token::Newline => "" }
            .map_with_span(|_e, span| {Stmt::Ignore {span}});

        let cm_stmt = select! { Token::CMT(x) => "" }
            .map_with_span(|_e, span| {Stmt::Ignore {span}});

        
        
        
        
        
        
        
        
        
        
        

        let command_stmt_optional_semi = identifier.clone()
            .then(args_parser.clone())
            .then(redirects(expr_p.clone()))
            .then_ignore(just(Token::SemiColon).or_not())
            .then_ignore(just(Token::EOF).or_not())
            .map_with_span(|((name, args), redirects), span| {
                if BUILTIN_COMMANDS.contains(&name.as_str()) {
                    Stmt::BuiltinCommand { name, args, span }
                } else {
                    Stmt::Command { name, args, redirects, span }
                }
            });

        let command_stmt = identifier.clone()
            .then(args_parser.clone())
            .then(redirects(expr_p.clone()))
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|((name, args), redirects), span| {
                if BUILTIN_COMMANDS.contains(&name.as_str()) {
                    Stmt::BuiltinCommand { name, args, span }
                } else {
                    Stmt::Command { name, args, redirects, span }
                }
            });

        let expr_stmt = base_command
            .clone()
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|expr, span| Stmt::Expr { expr, span });

        let block = stmt_parser.clone()
            .repeated()
            .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)));

        

        let required_marker = skip_ws(just(Token::Hash)).to(true)
        .or(skip_ws(just(Token::AtSign)).to(false));

        let arg_def = required_marker
    .then(skip_ws(select! { Token::Identifier(name) => name }))
    .then_ignore(skip_ws(just(Token::Colon)))
    .then(string.clone()) 
    .then(skip_ws(just(Token::Assign)).ignore_then(string.clone()).or_not()) 
    .map(|(((required, name), flag), default)| ArgDef {
        required,
        name,
        flag,
        default,
    });

        let arg_block = skip_ws(just(Token::Less))
            .ignore_then(arg_def.repeated())
            .then_ignore(skip_ws(just(Token::Greater)));

        let stmt_cmd = skip_ws(just(Token::Command))
        .ignore_then(skip_ws(select! { Token::Identifier(name) => name }))
        
        .then(block.clone())
        .map_with_span(|((name), body,),span| Stmt::Command_Def { name, body, span });



        let if_stmt = if_stmt(expr_p.clone(), stmt_parser.clone());
        let try_catch_stmt = try_catch_parser( stmt_parser.clone());
        let until_stmt = skip_ws(just(Token::Until))
            .ignore_then(expr_p.clone().delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen))))
            .then(block.clone())
            .map_with_span(|(cond, body), span| Stmt::Until { cond, body, span });
        let while_stmt = skip_ws(just(Token::While))
                    .ignore_then(expr_p.clone().delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen))))
                    .then(block.clone())
                    .map_with_span(|(cond, body), span| Stmt::While { cond, body, span });

        let for_stmt = skip_ws(just(Token::For))
            .ignore_then(skip_ws(select! { Token::Identifier(name) => name }))
            .then_ignore(skip_ws(just(Token::In)))
            .then(expr_p.clone())
            .then(block.clone())
            .map_with_span(|((var, iterable), body), span | Stmt::For { var, iterable, body, span });


        let type_annotation = skip_ws(just(Token::Colon))
            .ignore_then(type_parser())
            .or_not();

        let set_stmt = skip_ws(just(Token::Set))
            .ignore_then(skip_ws(select! { Token::Identifier(name) => name }))
            .then_ignore(skip_ws(just(Token::Assign)))
            .then(expr_p.clone())
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|(name, value), span| {
                Stmt::Set {
                    name,
                    ty: None, 
                    init: Some(value),
                    is_const: false, 
                    span,
                }
            });

        let let_stmt = skip_ws(just(Token::Let))
            .or(skip_ws(just(Token::Const)))
            .then(skip_ws(select! { Token::Identifier(name) => name }))
            .then(type_annotation)
            .then(skip_ws(just(Token::Assign)).ignore_then(expr_p.clone()).or_not())
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|(((const_or_let, name), ty), init), span| Stmt::Let { name, ty, init, is_const: const_or_let == Token::Const, span });

        let return_stmt = skip_ws(just(Token::Return))
            .ignore_then(expr_p.clone().or_not())
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|x, span| Stmt::Return{value:x, span});

        let break_stmt = skip_ws(just(Token::Break))
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|_,span| Stmt::Break{span});

        let continue_stmt = skip_ws(just(Token::Continue))
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|_,span| Stmt::Continue{span});

        
        
        let function_keyword = skip_ws(just(Token::Function));
        let CMD_keyword = skip_ws(just(Token::Command));
        let identifier_p = skip_ws(select! { Token::Identifier(name) => name });
        let param = skip_ws(select! { Token::Identifier(name) => name })
            .then(
                skip_ws(just(Token::Colon))
                    .ignore_then(type_parser())
                    .or_not()
            );

        let params_p = param
            .separated_by(skip_ws(just(Token::Comma)))
            .delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen)));
        let return_type = skip_ws(just(Token::Colon))
            .ignore_then(type_parser())
            .or_not();

        let function_stmt =
        
        
        
            function_keyword
            .then(identifier_p)
            .then(params_p)
            .then(return_type)
            .then(block.clone())
            .map_with_span(|((((_func_tok, name), params), ret_type), body),span| Stmt::Function {
                _fn: Function {
                    name,
                    params,
                    ret_type,
                    body,
                    is_async:false,
                    builtin: None,
                    span
                }
            });

        let block_stmt = block.clone()
            .map_with_span(|stmts,span| Stmt::Block { stmts,span });

        fn case_clause(pattern_parser: impl Parser<Token, PatternParser, Error = Simple<Token>> + Clone, stmt_parser: impl Parser<Token, Stmt, Error = Simple<Token>> + Clone) -> impl Parser<Token, (PatternParser, Vec<Stmt>), Error = Simple<Token>> {
            skip_ws(just(Token::Case))
                .ignore_then(pattern_parser)
                .then(stmt_parser.repeated().delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace))))
        }

        let cases_parser = case_clause(pattern_parser(), stmt_parser.clone())
            .repeated();

        let default_parser = skip_ws(just(Token::Default))
            .ignore_then(stmt_parser.clone().repeated().delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace))))
            .or_not();

        let switch_stmt = skip_ws(just(Token::Switch))
            .ignore_then(expr_p.clone().delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen))))
            .then(
                cases_parser
                    .then(default_parser)
                    .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)))
            )
            .map_with_span(|(expr, (cases, default)),span| Stmt::Switch {
                expr,
                cases,
                default,
                span
            });

        let select_stmt = skip_ws(just(Token::Select))
            .ignore_then(expr_p.clone().delimited_by(skip_ws(just(Token::LeftParen)), skip_ws(just(Token::RightParen))))
            .then(
                case_clause(pattern_parser(), stmt_parser.clone())
                    .repeated()
                    .then(
                        skip_ws(just(Token::Default))
                            .ignore_then(stmt_parser.clone().repeated().delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace))))
                            .or_not()
                    )
                    .delimited_by(skip_ws(just(Token::LeftBrace)), skip_ws(just(Token::RightBrace)))
            )
            .map_with_span(|(expr, (cases, default)),span| Stmt::Select {
                expr,
                cases,
                default,
                span
            });

        let command_no_semicolon = skip_ws(select! { Token::Identifier(name) => name.clone() })
            .then(
                skip_ws(args_parser)
            )
            .then(redirects(expr_p.clone()))
            .map(|((name, args), redirects)| Command { name, args, redirects });


        
        
        
        
        
        
        
        
        
        
        
        
        

        let pipeline_p = command_no_semicolon.clone()
            .then(
                skip_ws(just(Token::BitwiseOr))
                    .ignore_then(command_no_semicolon.clone())
                    .repeated()
            )
            .map(|(first_cmd, mut rest_cmds)| {
                let mut cmds = Vec::with_capacity(1 + rest_cmds.len());
                cmds.push(first_cmd);
                cmds.append(&mut rest_cmds);
                Pipeline(cmds)
            });

        let pipeline_stmt = pipeline_p
            .then_ignore(skip_ws(just(Token::SemiColon)))
            .map_with_span(|pipeline,span| {
                if pipeline.0.len() == 1 {
                    let cmd = pipeline.0.into_iter().next().unwrap();
                    Stmt::Command { name: cmd.name, args: cmd.args, redirects: cmd.redirects, span }
                } else {
                    Stmt::Pipeline { pipeline, span }
                }
            });


        import_stmt()
            .or(ws_stmt)
            .or(cm_stmt)
            .or(nl_stmt)
            .or(export_stmt())
            .or(if_stmt)
            .or(try_catch_stmt)
            .or(while_stmt)
            .or(until_stmt)
            .or(let_stmt)
            .or(set_stmt)
            .or(return_stmt)
            .or(break_stmt)
            .or(continue_stmt)
            .or(block_stmt)
            .or(function_stmt)
            .or(stmt_cmd)
            .or(for_stmt)
            .or(switch_stmt)
            .or(select_stmt)
            .or(command_stmt)   
            .or(call_stmt)
            .or(pipeline_stmt)
            .or(expr_stmt)
            .or(command_stmt_optional_semi)


    })
}

pub fn parser() -> impl Parser<Token, Vec<Stmt>, Error = Simple<Token>> + Clone {
    
    stmt()
        .repeated()
        .at_least(1)
        .then_ignore(end()).map_err_with_span(|x,_y| {
        
        x
        })
        

}


pub fn lex(input: &str) -> Result<Vec<Token>, Vec<(usize, String)>> {
    let lexer = Lexer::new(input);
    let lexer:logos::Lexer<'_, Token> = lexer.lexer;
    let mut tokens: Vec<Token> = vec![];
    for x in lexer {
        
        tokens.push(x)
    }
    
    Ok(tokens)
}














fn type_parser() -> impl Parser<Token, TypeAnnotation, Error = Simple<Token>> {
    recursive(|type_parser| {
        
        let generic_params = type_parser
            .clone()
            .separated_by(skip_ws(just(Token::Comma)))
            .delimited_by(skip_ws(just(Token::Less)), skip_ws(just(Token::Greater)));

        
        ident_parser()
            .then(generic_params.or_not())
            .map(|(name, params_opt)| {
                if let Some(params) = params_opt {
                    TypeAnnotation::GenericInstance { name:name.as_str(), params }
                } else {
                    match name.as_str().as_str() {
                        "int" => TypeAnnotation::Int,
                        "float" => TypeAnnotation::Float,
                        "bool" => TypeAnnotation::Bool,
                        "string" => TypeAnnotation::String,
                        "void" => TypeAnnotation::Void,
                        other => TypeAnnotation::Generic(other.to_string()),
                    }
                }
            })
    })
}

pub fn ptest() {
    let input = r#"


impo dflt from "module1";
impo * as ns from "module2";
impo all except (foo, bar) from "module3";
impo (a as a1, b) from "module4";

let x = 42;
const y = "hello";

function foo(a, b) {
    if (a > 0) {
        return a + b.length;
    } else if (a == 0) {
        return 0;
    } else {
        return -a;
    }
}
async function bar() {
    await doSomething();
}
while (!x < 10) {
    x = x + 1;
}
for i in [1, 2, 3] {
    print(i);
}

switch (x) {
    case 1 {
        print("one");
    }
    case 2 {
        print("two");
    }
    _ {
        print("other");
    }
}

select ( expr ) {
    case pattern1 {
        stmt1;
        stmt2;
    }
    case pattern2 {
        stmt3;
    }
}

let arr = [
1,2,3,4,5
];
let obj = { name: "test", value: 123 };

let lambda = (x, y) => {
    return x + y;
};

myFunc(10, "hello");

obj.prop;
obj.method(123);
ls -l; echo "Done";
ls -l | grep "txt";
cmd -arg1 -arg2 > output.txt 2>> error.log;

break;
continue;

return;

expo dflt myFunc;
expo all;
expo (x as y, z);

"#;
    
    
    
    
    

    match lex(input) {
        Ok(tokens) => {
            

            let res = parser().parse(tokens);
            match res {
                Ok(ast) => {
                    println!("parsed {:?}", ast);
                },
                Err(errs) => {
                    for e in errs {
                        dbg!(e);
                    }
                },
            }
        }
        Err(e) => {
            eprintln!("Lex error: {:?}", e);
        }
    }
}
