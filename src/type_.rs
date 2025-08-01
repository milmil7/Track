// use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum TypeAnnotation {
    Int,
    Float,
    String,
    Bool,
    Void,
    Array(Box<TypeAnnotation>),
    GenericInstance {
        name: String,
        params: Vec<TypeAnnotation>,
    },
    Object(Vec<(String, TypeAnnotation)>),
    Function {
        params: Vec<TypeAnnotation>,
        ret: Box<TypeAnnotation>,
    },
    Generic(String),
    Unknown,
    // ...
}