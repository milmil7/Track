use rustyline::completion::unescape;
use logos::Logos;
use std::collections::HashSet;
use std::sync::Mutex;

lazy_static::lazy_static! {
    static ref CUSTOM_KEYWORDS: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
}
fn add_keyword(keyword: &str) {
    let mut prefix = "c_".to_string();
    prefix.push_str(keyword);
    CUSTOM_KEYWORDS.lock().unwrap().insert(prefix);
}
#[derive(Logos, Debug, PartialEq, Eq, Hash, Clone)]
 pub enum Token {

    #[regex(r#""([^"\\]|\\.)*"|'([^'\\]|\\.)*'"#, |lex| {
    let s = lex.slice();
    Some(s[1..s.len() - 1].to_string())
}, priority = 10)]
    String(String),









    #[token(".", priority = 3)]
    Dot,

    #[token("..", priority = 3)]
    DotDot,

    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string(), priority = 2)]
    Identifier(String),

    #[regex(r"[a-zA-Z]:[\\/](?:[a-zA-Z0-9_\-\.]+[\\/]?)*", |lex| lex.slice().to_string(), priority = 2)]
    #[regex(r"(?:\./|\../|/)?(?:[a-zA-Z0-9_\-\.]+/)*[a-zA-Z0-9_\-\.]+/?", |lex| lex.slice().to_string(), priority = 1)]
    Path(String),


     
     #[token("if")] If,
     #[token("set")] Set,
     #[token("else")] Else,
     #[token("elif")] Elif,
     #[token("try")] Try,
     #[token("catch")] Catch,
     #[token("while")] While,
     #[token("for")] For,
     #[token("continue")] Continue,
     #[token("break")] Break,
     #[token("return")] Return,
     #[token("let")] Let,
     #[token("const")] Const,
     
     #[token("switch")] Switch,
     #[token("case")] Case,
     #[token("select")] Select,
     #[token("until")] Until,
     #[token("in")] In,
     
     #[token("impo")] Import,
     #[token("expo")] Export,
     #[token("all")] All,
     #[token("from")] From,
     #[token("as")] As,
     #[token("dflt")] DefaultExport,
     #[token("except")] Except,
     #[token("COMMAND")] Command,

     
     
     
     
     




     
     #[token("+")] Plus,
     
     #[token("*")] Star,
     #[token("/")] Slash,
     #[token("+=")] PlusAssign,
     #[token("-=")] MinusAssign,
     #[token("*=")] StarAssign,
     #[token("/=")] SlashAssign,
     #[token("=")] Assign,
     #[token("==")] Equal,
     #[token("!=")] NotEqual,
     #[token("<")] Less,
     #[token(">")] Greater,
     #[token("<=")] LessEqual,
     #[token(">=")] GreaterEqual,

     #[token("=>")] Arrow,


     #[token("@")] AtSign,
     #[token("#")] Hash,
     
     

     
     
     #[token("(")] LeftParen,
     #[token(")")] RightParen,
     #[token("{")]LeftBrace,
     #[token("}")] RightBrace,
     #[token("[")] LeftBracket,
     #[token("]")] RightBracket,
     

     
     #[token("-")] Minus,
    
    
     
     #[regex(r"[0-9]+(\.[0-9]+)?", |lex| Some(lex.slice().parse().unwrap()), priority = 2)]
     Number(String),
     

     
     #[regex(r"[ \t]+", |lex| Some(lex.slice().to_string()))]
     Whitespace(String),

    
    #[regex(r"\r?\n")]
    Newline,

     #[regex(";")]
     SemiColon,

     #[regex(",")]
     Comma,
     #[regex(":")]
     Colon,

     #[token("function")] Function,

     
     

     #[regex(r"//[^\n]*", |lex| Some(lex.slice().to_string()))] 
     CMT(String),
     #[regex(r"/\*[^*]*\*+([^/*][^*]*\*+)*/", |lex| Some(lex.slice().to_string()))] 
     CMT2(String),

     #[token("&&")]
     LogicalAnd,

     #[token("||")]
     LogicalOr,

     #[token("!")]
     LogicalNot,

     #[token("&")]
     BitwiseAnd,

     #[token("|")]
     BitwiseOr,

     #[token("^")]
     BitwiseXor,

     #[token("~")]
     BitwiseNot,

     #[token("<<")]
     LeftShift,

     #[token(">>")]
     DoubleChevron ,

     #[regex(r"\$\([^\)]*\)", |lex| Some(lex.slice().to_string()))]
     CommandSubstitution(String),
    
     #[regex(r"&>")]
     RedirectAll,

     #[regex(r"&>>")]
     RedirectAllAppend,

     #[regex(r"\$\{[^}]+\}", |lex| Some(lex.slice().to_string()))]
     Variable(String),

     #[token(r"_d")]
     Default,

     EOF,
    
     #[error]
     Error,
}
impl Token {
    pub fn to_string(&self) -> String {
        match self {
            Token::If => {"if".to_string()}
            Token::Else => {"else".to_string()}
            Token::Elif => {"elif".to_string()}
            Token::While => {"while".to_string()}
            Token::For => {"for".to_string()}
            Token::Continue => {"continue".to_string()}
            Token::Break => {"break".to_string()}
            Token::Return => {"return".to_string()}
            Token::Let => {"let".to_string()}
            Token::Const => {"const".to_string()}
            Token::Switch => {"switch".to_string()}
            Token::Case => {"case".to_string()}
            Token::Select => {"select".to_string()}
            Token::Until => {"Until".to_string()}
            Token::In => {"in".to_string()}
            Token::Import => {"impo".to_string()}
            Token::Export => {"expo".to_string()}
            Token::All => {"all".to_string()}
            Token::From => {"from".to_string()}
            Token::As => {"as".to_string()}
            Token::DefaultExport => {"dflt".to_string()}
            Token::Except => {"except".to_string()}
            Token::Plus => {"+".to_string()}
            Token::Star => {"*".to_string()}
            Token::Slash => {"/".to_string()}
            Token::PlusAssign => {"+=".to_string()}
            Token::MinusAssign => {"-=".to_string()}
            Token::StarAssign => {"*=".to_string()}
            Token::SlashAssign => {"/=".to_string()}
            Token::Assign => {"=".to_string()}
            Token::Equal => {"==".to_string()}
            Token::NotEqual => {"!=".to_string()}
            Token::Less => {"<".to_string()}
            Token::Greater => {">".to_string()}
            Token::LessEqual => {"<=".to_string()}
            Token::GreaterEqual => {">=".to_string()}
            Token::Arrow => {"->".to_string()}
            Token::AtSign => {"@".to_string()}
            Token::Dot => {".".to_string()}
            Token::LeftParen => {"(".to_string()}
            Token::RightParen => {")".to_string()}
            Token::LeftBrace => {"[".to_string()}
            Token::RightBrace => {"]".to_string()}
            Token::LeftBracket => {"{".to_string()}
            Token::RightBracket => {"}".to_string()}
            Token::Minus => {"-".to_string()}
            Token::Identifier(x) => {x.to_string()}
            Token::Number(x) => {x.to_string()}
            Token::String(x) => {format!("\"{}\"",x.to_string())}
            Token::Whitespace(x) => {x.to_string()}
            Token::Newline => {"\n".to_string()}
            Token::SemiColon => {";".to_string()}
            Token::Comma => {",".to_string()}
            Token::Colon => {":".to_string()}
            Token::Function => {"function".to_string()}
            Token::CMT(x) => {x.to_string()}
            Token::CMT2(x) => {x.to_string()}
            Token::LogicalAnd => {"&&".to_string()}
            Token::LogicalOr => {"||".to_string()}
            Token::LogicalNot => {"!".to_string()}
            Token::BitwiseAnd => {"&".to_string()}
            Token::BitwiseOr => {"|".to_string()}
            Token::BitwiseXor => {"^".to_string()}
            Token::BitwiseNot => {"~".to_string()}
            Token::LeftShift => {"<<".to_string()}
            Token::DoubleChevron => {">>".to_string()}
            Token::CommandSubstitution(x) => {x.to_string()}
            Token::RedirectAll => {"&>".to_string()}
            Token::RedirectAllAppend => {"&>>".to_string()}
            Token::Variable(x) => {x.to_string()}
            Token::Default => {"_".to_string()}
            Token::Error => {"".to_string()}
            Token::DotDot => {"..".to_string()}

            Token::Path(x) => x.to_string(),
            Token::Set => "set".to_string(),
            Token::Try => "try".to_string(),
            Token::Catch => "catch".to_string(),
            Token::Command => "command".to_string(),
            Token::Hash => "#".to_string(),
            Token::EOF => "".to_string(),
        }
    }
    pub fn get_len(&self) ->usize {
        match self {
            
            Token::If => {"if".len()}
            Token::Else => {"else".len()}
            Token::Elif => {"elif".len()}
            Token::While => {"while".len()}
            Token::For => {"for".len()}
            Token::Continue => {"continue".len()}
            Token::Break => {"break".len()}
            Token::Return => {"return".len()}
            Token::Let => {"let".len()}
            Token::Const => {"const".len()}
            Token::Switch => {"switch".len()}
            Token::Case => {"case".len()}
            Token::Select => {"select".len()}
            Token::Until => {"Until".len()}
            Token::In => {"in".len()}
            Token::Import => {"impo".len()}
            Token::Export => {"expo".len()}
            Token::All => {"all".len()}
            Token::From => {"from".len()}
            Token::As => {"as".len()}
            Token::DefaultExport => {"dflt".len()}
            Token::Except => {"except".len()}
            Token::Plus => {"+".len()}
            Token::Star => {"*".len()}
            Token::Slash => {"/".len()}
            Token::PlusAssign => {"+=".len()}
            Token::MinusAssign => {"-=".len()}
            Token::StarAssign => {"*=".len()}
            Token::SlashAssign => {"/=".len()}
            Token::Assign => {"=".len()}
            Token::Equal => {"==".len()}
            Token::NotEqual => {"!=".len()}
            Token::Less => {"<".len()}
            Token::Greater => {">".len()}
            Token::LessEqual => {"<=".len()}
            Token::GreaterEqual => {">=".len()}
            Token::Arrow => {"->".len()}
            Token::AtSign => {"_".len()}
            Token::Dot => {".".len()}
            Token::LeftParen => {"(".len()}
            Token::RightParen => {")".len()}
            Token::LeftBrace => {"[".len()}
            Token::RightBrace => {"]".len()}
            Token::LeftBracket => {"{".len()}
            Token::RightBracket => {"}".len()}
            Token::Minus => {"-".len()}
            Token::Identifier(x) => {x.len()}
            Token::Number(x) => {x.len()}
            Token::String(x) => {x.len()}
            Token::Whitespace(x) => {x.len()}
            Token::Newline => {"\n".len()}
            Token::SemiColon => {";".len()}
            Token::Comma => {",".len()}
            Token::Colon => {":".len()}
            Token::Function => {"function".len()}
            Token::CMT(x) => {x.len()}
            Token::CMT2(x) => {x.len()}
            Token::LogicalAnd => {"&&".len()}
            Token::LogicalOr => {"||".len()}
            Token::LogicalNot => {"!".len()}
            Token::BitwiseAnd => {"&".len()}
            Token::BitwiseOr => {"|".len()}
            Token::BitwiseXor => {"^".len()}
            Token::BitwiseNot => {"~".len()}
            Token::LeftShift => {"<<".len()}
            Token::DoubleChevron => {">>".len()}
            Token::CommandSubstitution(x) => {x.len()}
            Token::RedirectAll => {"&>".len()}
            Token::RedirectAllAppend => {"&>>".len()}
            Token::Variable(x) => {x.len()}
            Token::Default => {"_".len()}
            Token::Error => {"".len()}
            Token::DotDot => {"..".len()}

            
            Token::Path(x) => x.len(),
            Token::Set => 3,
            Token::Try => 3,
            Token::Catch => 5,
            Token::Command => 7,
            Token::Hash => 1,
            Token::EOF => 0,
        }
    }
}
pub struct Lexer<'a> {
    pub lexer: logos::Lexer<'a, Token>,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer {
            lexer: Token::lexer(input),
        }
    }
}

impl<'a> Iterator for Lexer<'a> {
    
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        self.lexer.next().map(|token| {
            
            
            token
        })
    }
}

pub fn test() {
    add_keyword("matching");
    println!("{:?}", CUSTOM_KEYWORDS.lock().unwrap());
    let input = r#"
    let x = 2;
         c_matching
    "#;
    
    let mut lexer:logos::Lexer<'_, Token> = Token::lexer(input);

    
    for _x in lexer.clone() {
        println!("{:?}",lexer.next().unwrap());
        
        
        
    }
}
