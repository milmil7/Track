use std::collections::HashMap;
use std::path::{Path, PathBuf};
use rayon::iter::MinLen;
use serde::de;
use serde_json::Map;
use std::ops::Range;
use std::sync::{Arc, Mutex};
use crate::interptreter::{FunctionValue, NativeFn, RuntimeError, Value};

pub type ValueMap = HashMap<String, Value>;

#[derive(Clone)]
pub struct Environment {
    pub values: Arc<Mutex<ValueMap>>,
    pub parent: Option<Arc<Mutex<Environment>>>,
}

impl Environment {
    pub fn with_iter<F, R>(&self, f: F) -> R
    where
        F: FnOnce(std::collections::hash_map::Iter<String, Value>) -> R,
    {
        let guard = self.values.lock().unwrap();
        f(guard.iter())
    }
    pub fn new_enclosed(parent: Arc<Mutex<Environment>>) -> Self {
        Environment {
            values: Arc::new(Mutex::new(HashMap::new())),
            parent: Some(parent),
        }
    }
    pub fn define(&mut self, name: String, value: Value) -> Result<(), RuntimeError> {
        let x =value.to_string_value(Default::default()).unwrap();
        if x == "--name" {
            println!("Warning: Defining a variable with the name '--name' is discouraged, as it may conflict with command-line arguments.");
        }
        let mut values = self.values.lock().unwrap();

        match values.get(&name) {
            Some(Value::Function((x))) => {
                if let FunctionValue::Native { .. } = &**x {
                    return Err(RuntimeError::ExecutionFailed(
                        format!("Cannot redefine native function '{}'", name),Default::default()
                    ))
                }
                Ok(())
            }
            _ => {
                values.insert(name, value);
                Ok(())
            }
        }
    }


    pub fn assign(&self, name: &str, value: Value,span:Range<usize>) -> Result<(), RuntimeError> {
        let x =value.to_string_value(Default::default()).unwrap();
        if x == "--name" {
            println!("2Warning: Defining a variable with the name '--name' is discouraged, as it may conflict with command-line arguments.");
        }
        if self.values.lock().unwrap().contains_key(name) {
            self.values.lock().unwrap().insert(name.to_string(), value);
            Ok(())
        } else if let Some(ref parent) = self.parent {
            parent.lock().unwrap().assign(name, value,span.clone())
        } else {
            Err(RuntimeError::VariableNotFound(format!("Variable '{}' not defined", name),span.clone()))
        }
    }

    pub fn get(&self, name: &str,span:Range<usize>) -> Result<Value, RuntimeError> {
        if let Some(val) = self.values.lock().unwrap().get(name) {
            Ok(val.clone())
        } else if let Some(ref parent) = self.parent {
            parent.lock().unwrap().get(name,span.clone())
        } else {
            Err(RuntimeError::VariableNotFound(format!("Variable '{}' not defined", name),span.clone()))
        }
    }
    
    
    pub fn drop_(&self, name: &str,span:Range<usize>) -> Result<Value, RuntimeError> {
        match self.values.lock().unwrap().remove(name){
            Some(val) => Ok(val),
            None => Err(RuntimeError::VariableNotFound(format!("Variable '{}' not defined", name),span.clone())),
        }
    }
    
    pub fn values(&self) -> HashMap<String, Value> {
        self.values.lock().unwrap().clone()
    }

    pub fn new() -> Environment {
        let mut env = Environment {
            values: Arc::new(Mutex::new(HashMap::new())),
            parent: None,
        };

        env.define("true".to_string(), Value::Bool(true));
        env.define("false".to_string(), Value::Bool(false));

        env.define(
            "print".to_string(), Value::Function(Arc::new(FunctionValue::Native{
            name: "print".to_string(),
            params: vec!["message".to_string()],
            func: NativeFn::from(|args,env| {
                let args_string: Result<Vec<_>, _> = args.iter().map(|x| {
                    x.to_string_value(Default::default()).map(|value_| {
                        if x.clone().type_name().to_string() == "string" {
                            value_.trim_matches('"').to_string()
                        } else {
                            value_
                        }
                    })
                }).collect();

                match args_string {
                    Ok(strings) => {
                        println!("");
                        print!("{}", strings.join(" "));
                        Ok(Value::Null)
                    },
                    Err(e) => Err(e),
                }
            }),
        })));
        env.define(
            "println".to_string(), Value::Function(Arc::new(FunctionValue::Native{
            name: "println".to_string(),
            params: vec!["message".to_string()],
            func: NativeFn::from(|args,env| {
                let args_string: Result<Vec<_>, _> = args.iter().map(|x| {
                    x.to_string_value(Default::default()).map(|value_| {
                        if x.clone().type_name().to_string() == "string" {
                            value_.trim_matches('"').to_string()
                        } else {
                            value_
                        }
                    })
                }).collect();

                match args_string {
                    Ok(strings) => {
                        println!("{}", strings.join(" "));
                        Ok(Value::Null)
                    },
                    Err(e) => Err(e),
                }
            }),
        })));

        env.define(
            "flush".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "flush".to_string(),
                params: vec![], 
                func: NativeFn::from(|_args, _env| {
                    use std::io::{self, Write};
                    io::stdout().flush().unwrap();
                    Ok(Value::Null) 
                }),
            })),
        );
        env.define(
            "len".to_string(), Value::Function(Arc::new( FunctionValue::Native{
            name: "len".to_string(),
            params: vec!["array".to_string()],
            func:
            NativeFn::from(|args,env| {

                if let Some(Value::Array(arr)) = args.get(0) {
                    Ok(Value::Number(arr.lock().unwrap().clone().len() as f64))
                } else if let Some(Value::Str(s)) = args.get(0) {
                    let mut str = s.clone();
                    str.pop();
                    str.remove(0);
                    Ok(Value::Number(str.chars().count() as f64))
                } else {
                    Err(RuntimeError::InvalidArgument(
                        "Argument must be a string or an array".to_string(),
                        Default::default(),
                    ))
                }
            })
            ,
        })));


        env.define(
            "input".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "input".to_string(),
                params: vec!["prompt".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(prompt)) = args.get(0) {
                        print!("{}", prompt);
                        use std::io::{self, Write};
                        io::stdout().flush().unwrap();
                        let mut input = String::new();
                        io::stdin().read_line(&mut input).unwrap();
                        Ok(Value::Str(input.trim().to_string()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "open".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "open".to_string(),
                params: vec!["path".to_string(), "mode".to_string()],
                func: NativeFn::from(|args,env| {
                    use std::fs::{File, OpenOptions};
                    if let Some(Value::Str(path)) = args.get(0) {
                        if let Some(Value::Str(mode)) = args.get(1) {
                            let mut path_ = path.clone();
                            path_.pop();
                            path_.remove(0);
                            let file = match mode.as_str().replace("\"", "").as_str() {
                                "r" => File::open(path_),
                                "w" => OpenOptions::new().write(true).create(true).open(path_),
                                "a" => OpenOptions::new().append(true).open(path_),
                                _ => Err(std::io::Error::new(
                                    std::io::ErrorKind::InvalidInput,
                                    "Invalid mode",
                                )),
                            };
                            match file {
                                Ok(f) => Ok(Value::File(Arc::new(Mutex::new(f)))),
                                Err(e) => Err(RuntimeError::IOError(e, Default::default())),
                            }
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Second argument must be a string".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "close".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "close".to_string(),
                params: vec!["file".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::File(file)) = args.get(0) {
                        drop(file.lock().unwrap());
                        Ok(Value::Null)
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a file".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "write".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "write".to_string(),
                params: vec!["file".to_string(), "data".to_string()],
                func: NativeFn::from(|args,env| {
                    use std::io::Write;
                    if let Some(Value::File(file)) = args.get(0) {
                        if let Some(Value::Str(data)) = args.get(1) {
                            let mut file = file.lock().unwrap();
                            match file.write_all(data.as_bytes()) {
                                Ok(_) => Ok(Value::Null),
                                Err(e) => Err(RuntimeError::IOError(e, Default::default())),
                            }
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Second argument must be a string".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be a file".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "read".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "read".to_string(),
                params: vec!["file".to_string()],
                func: NativeFn::from(|args,env| {
                    use std::io::Read;
                    if let Some(Value::File(file)) = args.get(0) {
                        let mut file = file.lock().unwrap();
                        let mut content = String::new();
                        match file.read_to_string(&mut content) {
                            Ok(_) => Ok(Value::Str(content)),
                            Err(e) => Err(RuntimeError::IOError(e, Default::default())),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a file".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "toNumber".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "toNumber".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(value) = args.get(0) {
                        let mut value_ = value.to_string();
                        if value.clone().type_name().to_string() != "bool" && value.clone().type_name().to_string() != "number" {
                            value_.pop();
                            value_.remove(0);
                        }
                        match value_.parse::<f64>() {
                            Ok(n) => Ok(Value::Number(n)),
                            Err(_) => Err(RuntimeError::InvalidArgument(
                                "Cannot convert string to number".to_string(),
                                Default::default(),
                            )),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Missing argument".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "toString".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "toString".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(value) = args.get(0) {
                        let mut value_ = value.clone().to_string();
                        if value.clone().type_name().to_string() != "bool" && value.clone().type_name().to_string() != "number" {
                            value_.pop();
                            value_.remove(0);
                        }
                        Ok(Value::Str(value_.to_string()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Missing argument".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );



        env.define(
            "abs".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "abs".to_string(),
                params: vec!["number".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.abs()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "round".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "round".to_string(),
                params: vec!["number".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.round()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "min".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "min".to_string(),
                params: vec!["values".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let arr = arr.lock().unwrap();
                        let min_val = arr.iter().filter_map(|x| {
                            if let Value::Number(n) = x {
                                Some(*n)
                            } else {
                                None
                            }
                        }).min_by(|a, b| a.partial_cmp(b).unwrap());
                        match min_val {
                            Some(val) => Ok(Value::Number(val)),
                            None => Err(RuntimeError::InvalidArgument(
                                "Array must contain numbers".to_string(),
                                Default::default(),
                            )),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "max".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "max".to_string(),
                params: vec!["values".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let arr = arr.lock().unwrap();
                        let max_val = arr.iter().filter_map(|x| {
                            if let Value::Number(n) = x {
                                Some(*n)
                            } else {
                                None
                            }
                        }).max_by(|a, b| a.partial_cmp(b).unwrap());
                        match max_val {
                            Some(val) => Ok(Value::Number(val)),
                            None => Err(RuntimeError::InvalidArgument(
                                "Array must contain numbers".to_string(),
                                Default::default(),
                            )),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "sum".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "sum".to_string(),
                params: vec!["values".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let arr = arr.lock().unwrap();
                        let sum_val: f64 = arr.iter().filter_map(|x| {
                            if let Value::Number(n) = x {
                                Some(*n)
                            } else {
                                None
                            }
                        }).sum();
                        Ok(Value::Number(sum_val))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "sqrt".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "sqrt".to_string(),
                params: vec!["number".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.sqrt()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "pow".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "pow".to_string(),
                params: vec!["base".to_string(), "exponent".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Number(base)), Some(Value::Number(exp))) = (args.get(0), args.get(1)) {
                        Ok(Value::Number(base.powf(*exp)))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Both arguments must be numbers".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "sin".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "sin".to_string(),
                params: vec!["angle".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.sin()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "cos".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "cos".to_string(),
                params: vec!["angle".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.cos()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "tan".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "tan".to_string(),
                params: vec!["angle".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.tan()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "log".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "log".to_string(),
                params: vec!["number".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(n)) = args.get(0) {
                        Ok(Value::Number(n.ln()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a number".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "lower".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "lower".to_string(),
                params: vec!["string".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(s)) = args.get(0) {
                        Ok(Value::Str(s.to_lowercase()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "lower".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "lower".to_string(),
                params: vec!["string".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(s)) = args.get(0) {
                        Ok(Value::Str(s.to_lowercase()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "upper".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "upper".to_string(),
                params: vec!["string".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(s)) = args.get(0) {
                        Ok(Value::Str(s.to_uppercase()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "strip".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "strip".to_string(),
                params: vec!["string".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(s)) = args.get(0) {
                        let mut str = s.clone();
                        str.pop();
                        str.remove(0);
                        Ok(Value::Str(str.trim().to_string()))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "split".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "split".to_string(),
                params: vec!["string".to_string(), "delimiter".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Str(s)), Some(Value::Str(delimiter))) = (args.get(0), args.get(1)) {
                        let mut str = s.clone();
                        str.pop();
                        str.remove(0);
                        let mut delimiter_ = delimiter.clone();
                        delimiter_.pop();
                        delimiter_.remove(0);
                        let split_values: Vec<Value> = str.split(&*delimiter_).map(|x| Value::Str(x.to_string())).collect();
                        Ok(Value::Array(Arc::new(Mutex::new(split_values))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Both arguments must be strings".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "join".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "join".to_string(),
                params: vec!["array".to_string(), "delimiter".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(Value::Str(delimiter))) = (args.get(0), args.get(1)) {
                        let arr = arr.lock().unwrap();
                        let joined_str = arr.iter().filter_map(|x| {
                            if let Value::Str(s) = x {
                                Some(s.clone())
                            } else {
                                None
                            }
                        }).collect::<Vec<String>>().join(&delimiter);
                        Ok(Value::Str(joined_str))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second must be a string".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "replace".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "replace".to_string(),
                params: vec!["string".to_string(), "old".to_string(), "new".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Str(s)), Some(Value::Str(old)), Some(Value::Str(new))) = (args.get(0), args.get(1), args.get(2)) {
                        let mut str = s.clone();
                        str.pop();
                        str.remove(0);
                        let mut old_ = old.clone();
                        old_.pop();
                        old_.remove(0);
                        let mut new_ = new.clone();
                        new_.pop();
                        new_.remove(0);
                        Ok(Value::Str(str.replace(&*old_, &new_)))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "All arguments must be strings".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "substr".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "substr".to_string(),
                params: vec!["string".to_string(), "start".to_string(), "length".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Str(s)), Some(Value::Number(start)), Some(Value::Number(length))) = (args.get(0), args.get(1), args.get(2)) {
                        let start = *start as usize;
                        let length = *length as usize;
                        let end = start + length;
                        if start < s.len() && end <= s.len() {
                            let mut str = s.clone();
                            str.pop();
                            str.remove(0);
                            Ok(Value::Str(str[start..end].to_string()))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Invalid range for substring".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Arguments must be a string, start index, and length".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
        env.define(
            "charAt".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "charAt".to_string(),
                params: vec!["string".to_string(), "index".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Str(s)), Some(Value::Number(index))) = (args.get(0), args.get(1)) {
                        let index = *index as usize;
                        let mut str = s.clone();
                        str.pop();
                        str.remove(0);
                        if index < str.len() {
                            Ok(Value::Str(str[index..=index].to_string()))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Index out of bounds".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Arguments must be a string and an index".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "append".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "append".to_string(),
                params: vec!["array".to_string(), "element".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(element)) = (args.get(0), args.get(1)) {
                        let mut arr = arr.lock().unwrap();
                        arr.push(element.clone());
                        Ok(Value::Array(Arc::new(Mutex::new(arr.clone()))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second can be any value".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "pop".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "pop".to_string(),
                params: vec!["array".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let mut arr = arr.lock().unwrap();
                        match arr.pop() {
                            Some(value) => Ok(value),
                            None => Err(RuntimeError::InvalidArgument(
                                "Array is empty".to_string(),
                                Default::default(),
                            )),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "insert".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "insert".to_string(),
                params: vec!["array".to_string(), "index".to_string(), "element".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(Value::Number(index)), Some(element)) = (args.get(0), args.get(1), args.get(2)) {
                        let mut arr = arr.lock().unwrap();
                        let index = *index as usize;
                        if index <= arr.len() {
                            arr.insert(index, element.clone());
                            Ok(Value::Array(Arc::new(Mutex::new(arr.clone()))))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Index out of bounds".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array, second must be a number, and third can be any value".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "remove".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "remove".to_string(),
                params: vec!["array".to_string(), "value".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(value)) = (args.get(0), args.get(1)) {
                        let mut arr = arr.lock().unwrap();
                        if let Some(pos) = arr.iter().position(|x| x == value) {
                            arr.remove(pos);
                            Ok(Value::Array(Arc::new(Mutex::new(arr.clone()))))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Value not found in array".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second can be any value".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "sort".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "sort".to_string(),
                params: vec!["array".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let mut arr = arr.lock().unwrap();
                        arr.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        Ok(Value::Array(Arc::new(Mutex::new(arr.clone()))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "reverse".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "reverse".to_string(),
                params: vec!["array".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let mut arr = arr.lock().unwrap();
                        arr.reverse();
                        Ok(Value::Array(Arc::new(Mutex::new(arr.clone()))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Argument must be an array".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "index".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "index".to_string(),
                params: vec!["array".to_string(), "value".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(value)) = (args.get(0), args.get(1)) {
                        let arr = arr.lock().unwrap();
                        match arr.iter().position(|x| x == value) {
                            Some(index) => Ok(Value::Number(index as f64)),
                            None => Err(RuntimeError::InvalidArgument(
                                "Value not found in array".to_string(),
                                Default::default(),
                            )),
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second can be any value".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "slice".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "slice".to_string(),
                params: vec!["array".to_string(), "start".to_string(), "end".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(Value::Number(start)), Some(Value::Number(end))) = (args.get(0), args.get(1), args.get(2)) {
                        let arr = arr.lock().unwrap();
                        let start = *start as usize;
                        let end = *end as usize;
                        if start < arr.len() && end <= arr.len() && start <= end {
                            Ok(Value::Array(Arc::new(Mutex::new(arr[start..end].to_vec()))))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Invalid range for slice".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second and third must be numbers".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "map".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "map".to_string(),
                params: vec!["array".to_string(), "function".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(array)), Some(Value::Function(func))) = (args.get(0), args.get(1)) {
                        let arr = array.lock().unwrap();
                        let mut mapped_values = Vec::new();

                        for value in arr.iter() {
                            let result = func.call(vec![value.clone()],env.clone(),Default::default())?;
                            mapped_values.push(result);
                        }

                        Ok(Value::Array(Arc::new(Mutex::new(mapped_values))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second must be a function".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "filter".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "filter".to_string(),
                params: vec!["array".to_string(), "function".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(array)), Some(Value::Function(func))) = (args.get(0), args.get(1)) {
                        let arr = array.lock().unwrap();
                        let mut filtered_values = Vec::new();

                        for value in arr.iter() {
                            let result = func.call(vec![value.clone()],env.clone(),Default::default())?;
                            if let Value::Bool(true) = result {
                                filtered_values.push(value.clone());
                            }
                        }
                        Ok(Value::Array(Arc::new(Mutex::new(filtered_values))))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array and second must be a function".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "reduce".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "reduce".to_string(),
                params: vec!["array".to_string(), "function".to_string(), "initial".to_string()],
                func: NativeFn::from(|args,env| {
                    if let (Some(Value::Array(arr)), Some(Value::Function(func)), Some(initial)) = (args.get(0), args.get(1), args.get(2)) {
                        let arr = arr.lock().unwrap();
                        let result = arr.iter().try_fold(initial.clone(), |acc, x| {
                            func.call(vec![acc.clone(), x.clone()],env.clone(),Default::default())
                        })?;
                        Ok(result)
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "First argument must be an array, second must be a function, and third can be any value".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "drop".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "drop".to_string(),
                params: vec!["identifier".to_string()],
                func: NativeFn::from(|args,env| drop_builtin(args,env.clone())),
            })),
        );
        
        env.define(
            "exit".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "exit".to_string(),
                params: vec!["code".to_string()],
                func: NativeFn::from(|args,env| {
                    let code = args
                        .get(0)
                        .and_then(|x| match x {
                            Value::Number(n) => Some(*n as i32),
                            _ => None,
                        })
                        .unwrap_or(0);
                    std::process::exit(code);
                }),
            })),
        );


        env.define(
            "getenv".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "getenv".to_string(),
                params: vec!["variable".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Str(variable)) = args.get(0) {
                        let mut str = variable.clone();
                        str.remove(0);str.pop();
                        if let Ok(value) = std::env::var(str) {
                            Ok(Value::Str(value))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                format!("Environment variable '{}' not found", variable),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Expected a variable name".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );

        env.define(
            "time".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "time".to_string(),
                params: vec![],
                func: NativeFn::from(|_args,env| {
                    use std::time::{SystemTime, UNIX_EPOCH};
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), Default::default()))?;
                    Ok(Value::Number(now.as_secs_f64()))
                }),
            })),
        );

        env.define(
            "sleep".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "sleep".to_string(),
                params: vec!["seconds".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Number(seconds)) = args.get(0) {
                        let duration = std::time::Duration::from_secs_f64(*seconds);
                        std::thread::sleep(duration);
                        Ok(Value::Null)
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Expected a number of seconds".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );


        env.define(
            "get".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "get".to_string(),
                params: vec!["object".to_string(),"key".to_string()],
                func: NativeFn::from(|args,env| {
                    if let Some(Value::Object(hashmap)) = args.get(0) {
                        if let Some(Value::Str(key)) = args.get(1) {
                            let cloned_hashmap = hashmap.lock().unwrap().clone();
                            let mut key = key.clone();
                            key.remove(0);key.pop();
                            let key = cloned_hashmap.get(&key);
                            match key {
                                None => {Ok(Value::Null)}
                                Some(k) => {Ok(k.clone())}
                            }
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Expected a String as key".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "Expected an Object".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );


        env.define(
            "json".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "json".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args,env| {
                    if !args.is_empty() {
                        let json_value = convert_to_json_value(args.get(0).unwrap().clone()).to_string();
                        Ok(Value::Str(
                            json_value
                        ))
                    } else {
                        Err(RuntimeError::InvalidArgument(
                                "No argument was given to 'json' function call.".to_string(),
                                Default::default(),
                            ))
                    }
                }),
            })),
        );
        
        env.define(
            "nosj".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "nosj".to_string(),
                params: vec!["json_string".to_string()],
                func: NativeFn::from(|args,env| {
                    if !args.is_empty() {
                        let arg_as_string = args.get(0).unwrap().clone().to_string_value(Default::default())?;
                        if let Ok(x) = serde_json::from_str(&*arg_as_string) {
                            let internal_value = convert_to_internal_value(x).to_string_value(Default::default())?;
                            Ok(Value::Str(
                                internal_value
                            ))
                        } else {
                            Err(RuntimeError::InvalidArgument(
                                "Invalid typer of argument. It must be a Stringified Json.".to_string(),
                                Default::default(),
                            ))
                        }
                    } else {
                        Err(RuntimeError::InvalidArgument(
                            "No argument was given to 'json' function call.".to_string(),
                            Default::default(),
                        ))
                    }
                }),
            })),
        );
       


        env.define(
            "http".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "http".to_string(),
                params: vec!["method".to_string(), "url".to_string(), "options".to_string()],
                func: NativeFn::from(|args,env| {
                    use reqwest::blocking::Client;
                    use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
                    use reqwest::Error;
                    use std::time::Duration;

                    let method = if let Some(Value::Str(method)) = args.get(0) {
                        method.to_uppercase()
                    } else {
                        return Err(RuntimeError::InvalidArgument(
                            "First argument (HTTP method) must be a string".to_string(),
                            Default::default(),
                        ));
                    };

                    let url = if let Some(Value::Str(url)) = args.get(1) {
                        let mut url = url.clone();
                        url.pop();
                        url.remove(0);
                        url
                    } else {
                        return Err(RuntimeError::InvalidArgument(
                            "Second argument (URL) must be a string".to_string(),
                            Default::default(),
                        ));
                    };

                    let options = if let Some(Value::Object(options)) = args.get(2) {
                        options.clone()
                    } else {
                        return Err(RuntimeError::InvalidArgument(
                            "Third argument (options) must be a map".to_string(),
                            Default::default(),
                        ));
                    };

                    let client = Client::new();

                    let mut request = match method.as_str() {
                        "\"GET\"" => client.get(&url),
                        "\"POST\"" => client.post(&url),
                        "\"PUT\"" => client.put(&url),
                        "\"DELETE\"" => client.delete(&url),
                        _ => {
                            return Err(RuntimeError::InvalidArgument(
                                "Unsupported HTTP method".to_string(),
                                Default::default(),
                            ));
                        }
                    };

                    if let Some(Value::Object(headers)) = options.lock().unwrap().get("headers") {
                        let mut header_map = HeaderMap::new();
                        for (mut key, mut value) in headers.lock().unwrap().clone() {
                            if key.starts_with("\"") && key.ends_with("\"") {
                                key.remove(0);
                                key.pop();
                            }
                            if let Value::Str(mut val) = value {
                                if val.starts_with("\"") && val.ends_with("\"") {
                                    val.remove(0);
                                    val.pop();
                                }
                                println!("{} {}",val,key);
                                let header_name = HeaderName::from_bytes(key.as_bytes()).map_err(|_| {
                                    RuntimeError::InvalidArgument(
                                        format!("Invalid header name: {}", key),
                                        Default::default(),
                                    )
                                })?;
                                let header_value = HeaderValue::from_str(&val).map_err(|_| {
                                    RuntimeError::InvalidArgument(
                                        format!("Invalid header value for {}: {}", key, val),
                                        Default::default(),
                                    )
                                })?;
                                header_map.insert(header_name, header_value);
                            } else {
                                return Err(RuntimeError::InvalidArgument(
                                    "Header values must be strings".to_string(),
                                    Default::default(),
                                ));
                            }
                        }
                        request = request.headers(header_map);
                    }

                    if let Some(Value::Str(body)) = options.lock().unwrap().clone().get("body") {
                        let mut body = body.clone();
                        body.pop();
                        body.remove(0);
                        println!("{}", body);
                        request = request.body(body.clone());
                    }

                    if let Some(Value::Number(timeout)) = options.lock().unwrap().clone().get("timeout") {
                        let duration = Duration::from_secs_f64(*timeout);
                        request = request.timeout(duration);
                    }

                    match request.send() {
                        Ok(response) => {
                            if response.status().is_success() {
                                match response.text() {
                                    Ok(body) => Ok(Value::Str(body)),
                                    Err(err) => Err(RuntimeError::ExecutionFailed(
                                        format!("Failed to read response body: {}", err),
                                        Default::default(),
                                    )),
                                }
                            } else {
                                Err(RuntimeError::ExecutionFailed(
                                    format!("HTTP request failed with status: {}", response.status()),
                                    Default::default(),
                                ))
                            }
                        }
                        Err(err) => Err(RuntimeError::ExecutionFailed(
                            format!("Failed to perform HTTP request: {}", err),
                            Default::default(),
                        )),
                    }
                }),
            })),
        );

        env.define("assert".to_string(),
                   Value::Function(Arc::new(FunctionValue::Native {
                       name: "assert".to_string(),
                       params: vec!["condition".to_string(), "message".to_string()],
                       func: NativeFn::from(|args, _env| {
                           let v1 = args.get(0).cloned().unwrap_or(Value::Str("assert: missing arg".into()));
                           let v2 = args.get(1).cloned().unwrap_or(Value::Str("assert: missing arg".into()));
                           if v1 != v2 {
                               return Err(RuntimeError::ExecutionFailed("Assertion Failed.".to_string(), Default::default()));
                           }
                           Ok(Value::Null)
                       }),
                   })),
        );

        env.define("typeof".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "typeof".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args, _env| {
                    let val = args.get(0).ok_or(RuntimeError::InvalidArgument("typeof: missing value".to_string(),Default::default()))?;
                    let type_ = val.type_name();
                    Ok(Value::Str(type_.to_string()))
                }),
            })),
        );

        env.define("isEmpty".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "isEmpty".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args, _env| {
                    let val = args.get(0).ok_or(RuntimeError::InvalidArgument("isEmpty: missing value".to_string(),Default::default()))?;
                    let result = match val {
                        Value::Null => true,
                        Value::Str(s) => s.is_empty(),
                        Value::Array(l) => l.lock().unwrap().is_empty(),
                        Value::Object(m) => m.lock().unwrap().is_empty(),
                        _ => false,
                    };
                    Ok(Value::Bool(result))
                }),
            })),
        );

        env.define("isNull".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "isNull".to_string(),
                params: vec!["value".to_string()],
                func: NativeFn::from(|args, _env| {
                    let val = args.get(0).ok_or(RuntimeError::InvalidArgument("isNull: missing value".to_string(),Default::default()))?;
                    Ok(Value::Bool(matches!(val, Value::Null)))
                }),
            })),
        );

        env.define("keys".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "keys".to_string(),
                params: vec!["map".to_string()],
                func: NativeFn::from(|args, _env| {
                    match args.get(0) {
                        Some(Value::Object(m)) => {
                            let keys = m.lock().unwrap().keys().cloned().map(Value::Str).collect::<Vec<Value>>();
                            Ok(Value::Array(Arc::new(Mutex::new(keys))))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("keys: expected a map".into(), Default::default())),
                    }
                }),
            })),
        );

        env.define("values".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "values".to_string(),
                params: vec!["map".to_string()],
                func: NativeFn::from(|args, _env| {
                    match args.get(0) {
                        Some(Value::Object(m)) => {
                            let values = m.lock().unwrap().values().cloned().collect::<Vec<Value>>();
                            Ok(Value::Array(Arc::new(Mutex::new(values))))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("values: expected a map".into(),Default::default())),
                    }
                }),
            })),
        );

        env.define("has".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "has".to_string(),
                params: vec!["map".to_string(), "key".to_string()],
                func: NativeFn::from(|args, _env| {
                    match (args.get(0), args.get(1)) {
                        (Some(Value::Object(m)), Some(Value::Str(k))) => {
                            Ok(Value::Bool(m.lock().unwrap().contains_key(k)))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("has: expected a map and string key".into(), Default::default())),
                    }
                }),
            })),
        );

        env.define("delete".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "delete".to_string(),
                params: vec!["map".to_string(), "key".to_string()],
                func: NativeFn::from(|args, _env| {
                    match (args.get(0), args.get(1)) {
                        (Some(Value::Object(m)), Some(Value::Str(k))) => {
                            let mut cloned = m.clone();
                            cloned.lock().unwrap().remove(k);
                            Ok(Value::Object(cloned))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("delete: expected a map and string key".into(), Default::default())),
                    }
                }),
            })),
        );

        env.define("merge".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "merge".to_string(),
                params: vec!["a".to_string(), "b".to_string()],
                func: NativeFn::from(|args, _env| {
                    match (args.get(0), args.get(1)) {
                        (Some(Value::Object(a)), Some(Value::Object(b))) => {
                            let mut merged = a.clone();
                            for (k, v) in b.lock().unwrap().iter() {
                                merged.lock().unwrap().insert(k.clone(), v.deep_clone());
                            }
                            Ok(Value::Object(merged))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("merge: expected two maps".into(), Default::default())),
                    }
                }),
            })),
        );

        env.define("entries".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "entries".to_string(),
                params: vec!["map".to_string()],
                func: NativeFn::from(|args, _env| {
                    match args.get(0) {
                        Some(Value::Object(m)) => {
                            let entries = m.lock().unwrap().iter().map(|(k, v)| {
                                Value::Array(Arc::new(Mutex::new(vec![Value::Str(k.clone()), v.deep_clone()])))
                            }).collect::<Vec<Value>>();
                            Ok(Value::Array(Arc::new(Mutex::new(entries))))
                        },
                        _ => Err(RuntimeError::ExecutionFailed("entries: expected a map".into(), Default::default())),
                    }
                }),
            })),
        );

        env.define("exists".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "exists".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("exists: expected a string path".to_string(), Default::default()))?;
                    Ok(Value::Bool(std::path::Path::new(&path).exists()))
                }),
            })),
        );

        env.define("isFile".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "isFile".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("isFile: expected a string path".to_string(), Default::default()))?;
                    Ok(Value::Bool(std::path::Path::new(&path).is_file()))
                }),
            })),
        );

        env.define("isDir".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "isDir".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("isFile: expected a string path".to_string(), Default::default()))?;
                    Ok(Value::Bool(std::path::Path::new(&path).is_dir()))
                }),
            })),
        );


        env.define("mkdir".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "mkdir".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("mkdir: expected a string path".to_string(), Default::default()))?;
                    std::fs::create_dir_all(path).map_err(|e| RuntimeError::ExecutionFailed(format!("mkdir: {}", e), Default::default()))?;
                    Ok(Value::Null)
                }),
            })),
        );

        env.define("rmdir".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "rmdir".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("rmdir: expected a string path".to_string(), Default::default()))?;
                    std::fs::remove_dir_all(path).map_err(|e| RuntimeError::ExecutionFailed(format!("rmdir: {}", e),Default::default()))?;
                    Ok(Value::Null)
                }),
            })),
        );

        env.define("rm".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "rm".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("rm: expected a string path".to_string(), Default::default()))?;
                    std::fs::remove_file(path).map_err(|e| RuntimeError::ExecutionFailed(format!("rm: {}", e),Default::default()))?;
                    Ok(Value::Null)
                }),
            })),
        );

        env.define("rename".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "rename".to_string(),
                params: vec!["old".to_string(), "new".to_string()],
                func: NativeFn::from(|args, _env| {
                    let old = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("rename: missing old path".to_string(), Default::default()))?;
                    let new = args.get(1).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("rename: missing new path".to_string(), Default::default()))?;
                    std::fs::rename(old, new).map_err(|e| RuntimeError::ExecutionFailed(format!("rename: {}", e),Default::default()))?;
                    Ok(Value::Null)
                }),
            })),
        );

        env.define("listdir".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "listdir".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("listdir: expected a string path".to_string(), Default::default()))?;
                    let entries = std::fs::read_dir(path)
                        .map_err(|e| RuntimeError::ExecutionFailed(format!("listdir: {}", e),Default::default()))?
                        .filter_map(|entry| entry.ok())
                        .filter_map(|entry| entry.path().file_name().map(|n| Value::Str(n.to_string_lossy().to_string())))
                        .collect();
                    Ok(Value::Array(Arc::new(Mutex::new(entries))))
                }),
            })),
        );

        env.define("stat".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "stat".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    use std::time::{UNIX_EPOCH, SystemTime};
                    let path = args.get(0).and_then(|v| Some(v.to_string_value(Default::default()).unwrap())).ok_or(RuntimeError::ExecutionFailed("stat: expected a string path".to_string(), Default::default()))?;
                    let metadata = std::fs::metadata(path).map_err(|e| RuntimeError::ExecutionFailed(format!("stat: {}", e),Default::default()))?;

                    let mut map = HashMap::new();
                    map.insert("is_file".to_string(), Value::Bool(metadata.is_file()));
                    map.insert("is_dir".to_string(), Value::Bool(metadata.is_dir()));
                    map.insert("size".to_string(), Value::Number(metadata.len() as f64));

                    if let Ok(modified) = metadata.modified() {
                        if let Ok(duration) = modified.duration_since(UNIX_EPOCH) {
                            map.insert("modified".to_string(), Value::Number(duration.as_secs_f64()));
                        }
                    }

                    Ok(Value::Object(Arc::new(Mutex::new(map))))
                }),
            })),
        );

        env.define("basename".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "basename".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    if let Some(Value::Str(path)) = args.get(0) {
                        Ok(Value::Str(Path::new(path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
                    } else {
                        Err(RuntimeError::ExecutionFailed("basename: expected a string".into(),Default::default()))
                    }
                }),
            })),
        );

        env.define("dirname".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "dirname".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    if let Some(Value::Str(path)) = args.get(0) {
                        Ok(Value::Str(Path::new(path).parent().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
                    } else {
                        Err(RuntimeError::ExecutionFailed("dirname: expected a string".into(),Default::default()))
                    }
                }),
            })),
        );

        env.define("extname".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "extname".to_string(),
                params: vec!["path".to_string()],
                func: NativeFn::from(|args, _env| {
                    if let Some(Value::Str(path)) = args.get(0) {
                        Ok(Value::Str(Path::new(path).extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
                    } else {
                        Err(RuntimeError::ExecutionFailed("extname: expected a string".into(),Default::default()))
                    }
                }),
            })),
        );

        env.define("joinpath".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "joinpath".to_string(),
                params: vec!["parts".to_string()],
                func: NativeFn::from(|args, _env| {
                    if let Some(Value::Array(arr)) = args.get(0) {
                        let arr = arr.lock().unwrap();
                        let mut joined = PathBuf::new();
                        for val in arr.iter() {
                            if let Value::Str(s) = val {
                                joined.push(s);
                            } else {
                                return Err(RuntimeError::ExecutionFailed("joinpath: all elements must be strings".into(),Default::default()));
                            }
                        }
                        Ok(Value::Str(joined.to_string_lossy().to_string()))
                    } else {
                        Err(RuntimeError::ExecutionFailed("joinpath: expected an array of strings".into(),Default::default()))
                    }
                }),
            })),
        );

        env.define("cwd".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "cwd".to_string(),
                params: vec![],
                func: NativeFn::from(|_args, _env| {
                    let cwd = std::env::current_dir()
                        .map_err(|e| RuntimeError::ExecutionFailed(format!("cwd error: {}", e),Default::default()))?
                        .to_string_lossy()
                        .to_string();
                    Ok(Value::Str(cwd))
                }),
            })),
        );

        env.define("platform".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "platform".to_string(),
                params: vec![],
                func: NativeFn::from(|_args, _env| {
                    #[cfg(target_os = "windows")]
                    let platform = "windows";
                    #[cfg(target_os = "linux")]
                    let platform = "linux";
                    #[cfg(target_os = "macos")]
                    let platform = "macos";
                    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
                    let platform = "unknown";
                    
                    Ok(Value::Str(platform.to_string()))
                }),
            })),
        );

        env.define("now".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "now".to_string(),
                params: vec![],
                func: NativeFn::from(|_, _| {
                    let timestamp = chrono::Utc::now().timestamp_millis() as f64;
                    Ok(Value::Number(timestamp))
                }),
            })),
        );

        env.define("format_time".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "format_time".to_string(),
                params: vec!["timestamp".to_string(), "format".to_string()],
                func: NativeFn::from(|args, _| {
                    let ts = match &args[0] {
                        Value::Number(n) => *n as i64,
                        _ => return Err(RuntimeError::ExecutionFailed("timestamp must be a number".to_string(),Default::default())),
                    };
                    let fmt = match &args[1] {
                        Value::Str(s) => s,
                        _ => return Err(RuntimeError::ExecutionFailed("format must be a string".to_string(),Default::default())),
                    };
                    let datetime = chrono::NaiveDateTime::from_timestamp_millis(ts)
                        .ok_or_else(|| RuntimeError::ExecutionFailed("invalid timestamp".to_string(),Default::default()))?;
                    let formatted = datetime.format(fmt).to_string();
                    Ok(Value::Str(formatted))
                }),
            })),
        );

        env.define("parse_time".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "parse_time".to_string(),
                params: vec!["time_str".to_string(), "format".to_string()],
                func: NativeFn::from(|args, _| {
                    let input = match &args[0] {
                        Value::Str(s) => s,
                        _ => return Err(RuntimeError::ExecutionFailed("time_str must be a string".to_string(),Default::default())),
                    };
                    let fmt = match &args[1] {
                        Value::Str(s) => s,
                        _ => return Err(RuntimeError::ExecutionFailed("format must be a string".to_string(),Default::default())),
                    };
                    let parsed = chrono::NaiveDateTime::parse_from_str(input, fmt)
                        .map_err(|e| RuntimeError::ExecutionFailed(format!("parse error: {e}"),Default::default()))?;
                    Ok(Value::Number(parsed.timestamp_millis() as f64))
                }),
            })),
        );

        env.define("uptime".to_string(),
            Value::Function(Arc::new(FunctionValue::Native {
                name: "uptime".to_string(),
                params: vec![],
                func: NativeFn::from(|_, _| {
                    #[cfg(unix)]
                    {
                        let uptime_secs = uptime_lib::get()
                            .map(|d| d.as_secs_f64())
                            .unwrap_or(0.0);
                        Ok(Value::Number(uptime_secs))
                    }
                    #[cfg(windows)]
                    {
                        use std::time::{SystemTime, UNIX_EPOCH};
                        let uptime_ms = unsafe {windows_sys::Win32::System::SystemInformation::GetTickCount64()};
                        Ok(Value::Number((uptime_ms as f64) / 1000.0))
                    }
                }),
            })),
        );

        env.define("async".to_string(), Value::Function(Arc::new(FunctionValue::Native {
            name: "async".to_string(),
            params: vec!["fn".to_string()],
            func: NativeFn::from(|args, env| {
                let func = args.get(0).cloned().ok_or(RuntimeError::ExecutionFailed("Missing function argument".to_string(),Default::default()))?;
                let env = env.clone();

                let fut = Box::pin(async move {
                    match func {
                        Value::Function(f) => {
                            f.call(vec![], env.clone(), 0..0)
                        }
                        _ => Err(RuntimeError::ExecutionFailed("Expected a function".to_string(),Default::default())),
                    }
                });

                Ok(Value::Future(Arc::new(Mutex::new(fut))))
            }),
        })));


        env.define("await".to_string(), Value::Function(Arc::new(FunctionValue::Native {
            name: "await".to_string(),
            params: vec!["promise".to_string()],
            func: NativeFn::from(|args, _env| {
                let fut_val = args.get(0).cloned().ok_or(RuntimeError::ExecutionFailed("Missing future argument".to_string(),Default::default()))?;

                if let Value::Future(fut) = fut_val {
                    let mut fut = fut.lock().unwrap();
                    let fut = std::mem::replace(&mut *fut, Box::pin(async { Ok(Value::Null) }));
                    Ok(futures::executor::block_on(fut)?)
                } else {
                    Err(RuntimeError::ExecutionFailed("Expected a future".to_string(),Default::default()))
                }
            }),
        })));


        env.define("spawn".to_string(), Value::Function(Arc::new(FunctionValue::Native {
            name: "spawn".to_string(),
            params: vec!["fn".to_string()],
            func: NativeFn::from(|args, env| {
                let func = args.get(0).cloned().ok_or(RuntimeError::ExecutionFailed("Missing function argument".to_string(),Default::default()))?;
                let env = env.clone();

                if let Value::Function(f) = func {
                    tokio::spawn(async move {
                        let _ = f.call(vec![], env, 0..0);
                    });
                    Ok(Value::Null)
                } else {
                    Err(RuntimeError::ExecutionFailed("Expected a function".to_string(),Default::default()))
                }
            }),
        })));


        env
    }
}

fn convert_to_internal_value(value: serde_json::Value) -> Value {
    match value {
        serde_json::Value::String(s) => Value::Str(s),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_f64() {
                Value::Number(i)
            } else {
                Value::Null
            }
        },
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Object(map) => {
            let mut internal_map = HashMap::new();
            for (key, value) in map {
                internal_map.insert(key, convert_to_internal_value(value));
            }
            Value::Object(Arc::new(Mutex::new(internal_map)))
        },
        serde_json::Value::Array(a) => { 
            let mut internal_array = Vec::new();
            for item in a {
                internal_array.push(convert_to_internal_value(item));
            }
            Value::Array(Arc::new(Mutex::new(internal_array)))
        },
        serde_json::Value::Null => Value::Null,
        _ => unimplemented!(),
    }
}
fn convert_to_json_value(value: Value) -> serde_json::Value {
    match value {
        Value::Str(s) => serde_json::Value::String(s),
        Value::Number(n) => {
            serde_json::Value::from(serde_json::Number::from_f64(n).unwrap())
        },
        Value::Bool(b) => serde_json::Value::Bool(b),
        Value::Object(map) => {
            let mut json_map: serde_json::Map<String, serde_json::Value> = Map::new();
            for (key, value) in map.lock().unwrap().clone() {
                json_map.insert(key, convert_to_json_value(value));
            }
            serde_json::Value::Object(json_map)
        },
        Value::Array(a) => { 
            let mut json_array = Vec::new();
            for item in a.lock().unwrap().clone() {
                json_array.push(convert_to_json_value(item));
            }
            serde_json::Value::Array(json_array)
        },
        Value::Null => serde_json::Value::Null,
        _ => unimplemented!(),
    }
}


pub(crate) fn drop_builtin(args: Vec<Value>, env: Arc<Mutex<Environment>>) -> Result<Value, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError::InvalidArgument(
            "No argument given to 'drop'".to_string(), Default::default()
        ));
    }
    if let Value::Str( s) = &args[0] {
        let mut s = s.clone();
        s.remove(0);
        s.pop();
        env.lock().unwrap().drop_(&*s, Default::default());
        Ok(Value::Null)
    } else {
        Err(RuntimeError::InvalidArgument(
            "Wrong argument type for 'drop'".to_string(), Default::default()
        ))
    }
}