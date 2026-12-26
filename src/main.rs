// تبيان (Tibyan) — لغة برمجة عربية لتعليم الرياضيات والعرض ثلاثي الأبعاد
// امتداد الملفات: .tbn — الكتل بالمسافة البادئة — المتغيرات الافتراضية: س ص ع
// النموذج الأول: Lexer + Parser + مفسر + محرك رسم برمجي (SDF) يصدّر PNG.
// Rust std فقط، بلا مكتبات خارجية: نواة محمولة للينكس وويندوز والموبايل.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::process::exit;

// ============================== Lexer ==============================

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Str(String),
    Sym(String),
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
}

/// تطبيع الأسماء: تجاهل التشكيل والشدة، وتوحيد صور الهمزة والألف.
fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' => {}
            'إ' | 'أ' | 'آ' | 'ٱ' => out.push('ا'),
            'ى' => out.push('ي'),
            _ => out.push(c),
        }
    }
    out
}

fn digit_val(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '٠'..='٩' => Some(c as u32 - '٠' as u32),
        '۰'..='۹' => Some(c as u32 - '۰' as u32),
        _ => None,
    }
}

fn superscript_val(c: char) -> Option<i32> {
    match c {
        '⁰' => Some(0), '¹' => Some(1), '²' => Some(2), '³' => Some(3),
        '⁴' => Some(4), '⁵' => Some(5), '⁶' => Some(6), '⁷' => Some(7),
        '⁸' => Some(8), '⁹' => Some(9),
        _ => None,
    }
}

// قاعدة الضرب الضمني في الـLexer (قرار هندسي 2026-12-26):
// الاسم لا يبدأ برقم أبدًا، فأي رقم يتبعه حرف مباشرة يُفكَّك رقمًا ثم اسمًا
// (٢س = ٢ × س، و٢س١ = ٢ × س١)، بينما الرقم بعد الحرف جزء من الاسم
// (س١ متغير واحد). الـParser يدرج × بين الرقم والاسم المتجاورين.
fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}
fn is_ident_char(c: char) -> bool {
    // الأس العلوي (س²) ليس جزءًا من الاسم
    (c.is_alphanumeric() || c == '_') && superscript_val(c).is_none() && c != '⁻'
}

fn lex(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut toks: Vec<Token> = Vec::new();
    let mut indents: Vec<usize> = vec![0];
    let mut i = 0usize;
    let mut line = 1usize;
    let mut at_line_start = true;

    while i < chars.len() {
        if at_line_start {
            // قياس المسافة البادئة
            let mut indent = 0usize;
            let mut j = i;
            while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                indent += if chars[j] == '\t' { 4 } else { 1 };
                j += 1;
            }
            // سطر فارغ أو تعليق: لا يؤثر في المسافة البادئة
            if j >= chars.len() || chars[j] == '\n' || chars[j] == '#' {
                i = j;
                if i < chars.len() && chars[i] == '#' {
                    while i < chars.len() && chars[i] != '\n' { i += 1; }
                }
                if i < chars.len() && chars[i] == '\n' { i += 1; line += 1; }
                continue;
            }
            if indent > *indents.last().unwrap() {
                indents.push(indent);
                toks.push(Token { tok: Tok::Indent, line });
            } else {
                while indent < *indents.last().unwrap() {
                    indents.pop();
                    toks.push(Token { tok: Tok::Dedent, line });
                }
                if indent != *indents.last().unwrap() {
                    return Err(format!("خطأ في السطر {}: مسافة بادئة غير متسقة", line));
                }
            }
            i = j;
            at_line_start = false;
            continue;
        }

        let c = chars[i];
        match c {
            '\n' => {
                toks.push(Token { tok: Tok::Newline, line });
                line += 1;
                i += 1;
                at_line_start = true;
            }
            ' ' | '\t' | '\r' => { i += 1; }
            '#' => {
                while i < chars.len() && chars[i] != '\n' { i += 1; }
            }
            '/' if i + 1 < chars.len() && chars[i + 1] == '/' => {
                while i < chars.len() && chars[i] != '\n' { i += 1; }
            }
            '/' if i + 1 < chars.len() && chars[i + 1] == '*' => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    if chars[i] == '\n' { line += 1; }
                    i += 1;
                }
                i += 2;
            }
            '"' | '«' => {
                let close = if c == '"' { '"' } else { '»' };
                i += 1;
                let mut s = String::new();
                while i < chars.len() && chars[i] != close {
                    s.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(format!("خطأ في السطر {}: نص غير مغلق", line));
                }
                i += 1;
                toks.push(Token { tok: Tok::Str(s), line });
            }
            _ if digit_val(c).is_some() => {
                let mut val = 0.0f64;
                while i < chars.len() {
                    if let Some(d) = digit_val(chars[i]) {
                        val = val * 10.0 + d as f64;
                        i += 1;
                    } else { break; }
                }
                // فاصلة عشرية: ٫ أو . (لكن ليس .. للفترات)
                if i < chars.len() && (chars[i] == '٫'
                    || (chars[i] == '.' && !(i + 1 < chars.len() && chars[i + 1] == '.')
                        && i + 1 < chars.len() && digit_val(chars[i + 1]).is_some()))
                {
                    i += 1;
                    let mut frac = 0.1f64;
                    while i < chars.len() {
                        if let Some(d) = digit_val(chars[i]) {
                            val += d as f64 * frac;
                            frac /= 10.0;
                            i += 1;
                        } else { break; }
                    }
                }
                toks.push(Token { tok: Tok::Num(val), line });
            }
            _ if superscript_val(c).is_some() || c == '⁻' => {
                // أس علوي مباشر: س² ، س⁻¹
                let mut sign = 1.0f64;
                if c == '⁻' { sign = -1.0; i += 1; }
                let mut val = 0.0f64;
                while i < chars.len() {
                    if let Some(d) = superscript_val(chars[i]) {
                        val = val * 10.0 + d as f64;
                        i += 1;
                    } else { break; }
                }
                toks.push(Token { tok: Tok::Sym("^".into()), line });
                toks.push(Token { tok: Tok::Num(sign * val), line });
            }
            _ if is_ident_start(c) => {
                let mut s = String::new();
                while i < chars.len() && is_ident_char(chars[i]) {
                    s.push(chars[i]);
                    i += 1;
                }
                toks.push(Token { tok: Tok::Ident(normalize(&s)), line });
            }
            _ => {
                let two: String = chars[i..usize::min(i + 2, chars.len())].iter().collect();
                if ["..", "+=", "-=", "*=", "==", "≠", "≤", "≥"].contains(&two.as_str()) {
                    toks.push(Token { tok: Tok::Sym(two), line });
                    i += 2;
                } else if "+-×*÷/^=<>(),،:.[]{}".contains(c) {
                    toks.push(Token { tok: Tok::Sym(c.to_string()), line });
                    i += 1;
                } else {
                    return Err(format!("خطأ في السطر {}: رمز غير معروف «{}»", line, c));
                }
            }
        }
    }
    if !matches!(toks.last().map(|t| &t.tok), Some(Tok::Newline) | None) {
        toks.push(Token { tok: Tok::Newline, line });
    }
    while indents.len() > 1 {
        indents.pop();
        toks.push(Token { tok: Tok::Dedent, line });
    }
    toks.push(Token { tok: Tok::Eof, line });
    Ok(toks)
}

// ============================== AST ==============================

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Var(String),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Method(Box<Expr>, String, Vec<Expr>),
    Vector(Vec<Expr>),
    Range(Box<Expr>, Box<Expr>),
    /// معادلة قيمة قائمة بذاتها، ولا تُبنى إلا بعد «معادلة» أو «ارسم»:
    /// علامة = للإسناد فقط، فلا غموض في الـParser.
    Equation(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Assign(String, Expr),
    AugAssign(String, String, Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    For(String, Expr, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    FuncDef(String, Vec<String>, Vec<Stmt>),
    MathFuncDef(String, Vec<String>, Expr),
    Return(Expr),
    Print(Expr),
    Draw(DrawItem),
    /// منزلق أ في [-٥، ٥] = ١ خطوة ٠٫١ — متغير تفاعلي تولّد الويب شريط تمرير له
    Slider { name: String, min: Expr, max: Expr, step: Option<Expr>, init: Option<Expr> },
    ExprStmt(Expr),
}

#[derive(Clone, Debug)]
enum DrawItem {
    Equation { lhs: Expr, rhs: Expr, color: Option<Expr> },
    Value { expr: Expr, color: Option<Expr>, at: Option<Expr> },
}

fn vars_used(e: &Expr, out: &mut HashSet<String>) {
    match e {
        Expr::Var(n) => { out.insert(n.clone()); }
        Expr::Unary(_, a) => vars_used(a, out),
        Expr::Binary(_, a, b) => { vars_used(a, out); vars_used(b, out); }
        Expr::Call(_, args) => for a in args { vars_used(a, out); },
        Expr::Method(o, _, args) => {
            vars_used(o, out);
            for a in args { vars_used(a, out); }
        }
        Expr::Vector(items) => for a in items { vars_used(a, out); },
        Expr::Range(a, b) => { vars_used(a, out); vars_used(b, out); }
        Expr::Equation(a, b) => { vars_used(a, out); vars_used(b, out); }
        _ => {}
    }
}

// ============================== Parser ==============================

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Tok { &self.toks[self.pos].tok }
    fn peek2(&self) -> &Tok {
        &self.toks[usize::min(self.pos + 1, self.toks.len() - 1)].tok
    }
    fn line(&self) -> usize { self.toks[self.pos].line }
    fn bump(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos < self.toks.len() - 1 { self.pos += 1; }
        t
    }
    fn is_sym(&self, s: &str) -> bool { matches!(self.peek(), Tok::Sym(x) if x == s) }
    fn is_kw(&self, s: &str) -> bool { matches!(self.peek(), Tok::Ident(x) if x == s) }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) { self.bump(); true } else { false }
    }
    fn expect_sym(&mut self, s: &str) -> Result<(), String> {
        if self.eat_sym(s) { Ok(()) }
        else { Err(format!("خطأ في السطر {}: توقّعت «{}»", self.line(), s)) }
    }
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline) { self.bump(); }
    }

    fn parse_program(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_newlines();
        while !matches!(self.peek(), Tok::Eof) {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }
        Ok(stmts)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        if self.is_sym("=") {
            return Err(format!(
                "خطأ في السطر {}: «=» للإسناد فقط؛ للمقارنة بالمساواة استعمل «==» أو «يساوي»",
                self.line()));
        }
        self.expect_sym(":")?;
        if !matches!(self.peek(), Tok::Newline) {
            return Err(format!("خطأ في السطر {}: توقّعت سطرًا جديدًا بعد «:»", self.line()));
        }
        self.skip_newlines();
        if !matches!(self.peek(), Tok::Indent) {
            return Err(format!(
                "خطأ في السطر {}: توقّعت مسافة بادئة لبدء الكتلة", self.line()));
        }
        self.bump();
        let mut stmts = Vec::new();
        self.skip_newlines();
        while !matches!(self.peek(), Tok::Dedent | Tok::Eof) {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }
        if matches!(self.peek(), Tok::Dedent) { self.bump(); }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        let stmt = self.parse_stmt_inner()?;
        if self.is_sym("=") {
            return Err(format!(
                "خطأ في السطر {}: علامة «=» للإسناد فقط؛ المعادلة الرياضية تُسبق بـ«ارسم» أو «معادلة» (مثال: ارسم س² + ص² = ٢٥)، والمقارنة بالمساواة هي «==» أو «يساوي»",
                self.line()));
        }
        Ok(stmt)
    }

    fn parse_stmt_inner(&mut self) -> Result<Stmt, String> {
        // إذا
        if self.is_kw("اذا") {
            self.bump();
            let cond = self.parse_expr()?;
            let then = self.parse_block()?;
            self.skip_newlines();
            let mut els = Vec::new();
            if self.is_kw("والا") {
                self.bump();
                els = self.parse_block()?;
            }
            return Ok(Stmt::If(cond, then, els));
        }
        // لكل ن في ١..٨:
        if self.is_kw("لكل") {
            self.bump();
            let name = match self.bump() {
                Tok::Ident(n) => n,
                _ => return Err(format!("خطأ في السطر {}: توقّعت اسم متغير بعد «لكل»", self.line())),
            };
            if !self.is_kw("في") {
                return Err(format!("خطأ في السطر {}: توقّعت «في»", self.line()));
            }
            self.bump();
            let iter = self.parse_expr()?;
            let body = self.parse_block()?;
            return Ok(Stmt::For(name, iter, body));
        }
        // طالما
        if self.is_kw("طالما") {
            self.bump();
            let cond = self.parse_expr()?;
            let body = self.parse_block()?;
            return Ok(Stmt::While(cond, body));
        }
        // دالة
        if self.is_kw("دالة") {
            self.bump();
            let name = match self.bump() {
                Tok::Ident(n) => n,
                _ => return Err(format!("خطأ في السطر {}: توقّعت اسم دالة", self.line())),
            };
            let params = self.parse_params()?;
            let body = self.parse_block()?;
            return Ok(Stmt::FuncDef(name, params, body));
        }
        if self.is_kw("ارجع") {
            self.bump();
            let e = self.parse_expr()?;
            return Ok(Stmt::Return(e));
        }
        if self.is_kw("اطبع") {
            self.bump();
            let e = self.parse_expr()?;
            return Ok(Stmt::Print(e));
        }
        if self.is_kw("ارسم") {
            self.bump();
            return Ok(Stmt::Draw(self.parse_draw()?));
        }
        // معادلة س² + ص² = ٢٥ — جملة معادلة قائمة بذاتها تُرسم
        if self.is_kw("معادلة") {
            self.bump();
            return Ok(Stmt::Draw(self.parse_draw()?));
        }
        // منزلق أ في [-٥، ٥] = ١ خطوة ٠٫١
        if self.is_kw("منزلق") {
            self.bump();
            let name = match self.bump() {
                Tok::Ident(n) => n,
                _ => return Err(format!("خطأ في السطر {}: توقّعت اسم متغير بعد «منزلق»", self.line())),
            };
            if !self.is_kw("في") {
                return Err(format!("خطأ في السطر {}: توقّعت «في» بعد اسم المنزلق", self.line()));
            }
            self.bump();
            self.expect_sym("[")?;
            let min = self.parse_expr()?;
            if !(self.eat_sym("،") || self.eat_sym(",")) {
                return Err(format!("خطأ في السطر {}: توقّعت «،» بين حدّي المنزلق", self.line()));
            }
            let max = self.parse_expr()?;
            self.expect_sym("]")?;
            let init = if self.eat_sym("=") { Some(self.parse_expr()?) } else { None };
            let step = if self.is_kw("خطوة") {
                self.bump();
                Some(self.parse_expr()?)
            } else { None };
            return Ok(Stmt::Slider { name, min, max, step, init });
        }
        // إسناد / دالة رياضية / تعبير
        if let Tok::Ident(name) = self.peek().clone() {
            if matches!(self.peek2(), Tok::Sym(s) if s == "=" || s == "+=" || s == "-=" || s == "*=") {
                self.bump();
                let op = match self.bump() { Tok::Sym(s) => s, _ => unreachable!() };
                let e = self.parse_expr()?;
                return Ok(if op == "=" {
                    Stmt::Assign(name, e)
                } else {
                    Stmt::AugAssign(name, op, e)
                });
            }
            // د(س) = س²  — تعريف دالة رياضية بسطر واحد
            if matches!(self.peek2(), Tok::Sym(s) if s == "(") {
                let save = self.pos;
                self.bump();
                if let Ok(params) = self.parse_params() {
                    if self.is_sym("=") {
                        self.bump();
                        let body = self.parse_expr()?;
                        return Ok(Stmt::MathFuncDef(name, params, body));
                    }
                }
                self.pos = save;
            }
        }
        let e = self.parse_expr()?;
        Ok(Stmt::ExprStmt(e))
    }

    fn parse_params(&mut self) -> Result<Vec<String>, String> {
        self.expect_sym("(")?;
        let mut params = Vec::new();
        if !self.is_sym(")") {
            loop {
                match self.bump() {
                    Tok::Ident(n) => params.push(n),
                    _ => return Err(format!("خطأ في السطر {}: توقّعت اسم معامل", self.line())),
                }
                if self.eat_sym("،") || self.eat_sym(",") { continue; }
                break;
            }
        }
        self.expect_sym(")")?;
        Ok(params)
    }

    fn parse_draw(&mut self) -> Result<DrawItem, String> {
        // ارسم معادلة س² + ص² = ٢٥ مقبولة أيضًا
        if self.is_kw("معادلة") { self.bump(); }
        let lhs = self.parse_expr()?;
        let mut color = None;
        let mut at = None;
        let item = if self.is_sym("=") {
            self.bump();
            let rhs = self.parse_expr()?;
            DrawItem::Equation { lhs, rhs, color: None }
        } else {
            DrawItem::Value { expr: lhs, color: None, at: None }
        };
        // معدِّلات: بلون ... / عند (...)
        loop {
            if self.is_kw("بلون") {
                self.bump();
                color = Some(self.parse_expr()?);
            } else if self.is_kw("عند") {
                self.bump();
                at = Some(self.parse_expr()?);
            } else { break; }
        }
        Ok(match item {
            DrawItem::Equation { lhs, rhs, .. } => DrawItem::Equation { lhs, rhs, color },
            DrawItem::Value { expr, .. } => DrawItem::Value { expr, color, at },
        })
    }

    // أولويات: أو < و < مقارنة < بوليان مجسمات < جمع < ضرب/ضمني < أس < أحادي
    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }
    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_and()?;
        while self.is_kw("او") {
            self.bump();
            let rhs = self.parse_and()?;
            lhs = Expr::Binary("او".into(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_cmp()?;
        while self.is_kw("و") {
            self.bump();
            let rhs = self.parse_cmp()?;
            lhs = Expr::Binary("و".into(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
    fn parse_cmp(&mut self) -> Result<Expr, String> {
        // المساواة للمقارنة هي == أو «يساوي» فقط؛ = وحدها للإسناد،
        // والمعادلة الرياضية تُسبق بـ«ارسم» أو «معادلة» — لا غموض.
        let lhs = self.parse_bool_solid()?;
        let op = match self.peek() {
            Tok::Sym(s) if ["==", "≠", "<", ">", "≤", "≥"].contains(&s.as_str()) => Some(s.clone()),
            Tok::Ident(n) if n == "يساوي" => Some("==".to_string()),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let rhs = self.parse_bool_solid()?;
            return Ok(Expr::Binary(op, Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }
    fn parse_bool_solid(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = if self.is_kw("طرح") { "طرح" }
                else if self.is_kw("اتحاد") { "اتحاد" }
                else if self.is_kw("تقاطع") { "تقاطع" }
                else { break };
            self.bump();
            let rhs = self.parse_add()?;
            lhs = Expr::Binary(op.into(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            if self.eat_sym("+") {
                let rhs = self.parse_mul()?;
                lhs = Expr::Binary("+".into(), Box::new(lhs), Box::new(rhs));
            } else if self.is_sym("-") {
                self.bump();
                let rhs = self.parse_mul()?;
                lhs = Expr::Binary("-".into(), Box::new(lhs), Box::new(rhs));
            } else if self.is_sym("..") {
                self.bump();
                let rhs = self.parse_mul()?;
                lhs = Expr::Range(Box::new(lhs), Box::new(rhs));
            } else { break; }
        }
        Ok(lhs)
    }
    fn starts_primary(&self) -> bool {
        match self.peek() {
            Tok::Num(_) | Tok::Str(_) => true,
            Tok::Sym(s) => s == "(",
            Tok::Ident(n) => !["و", "او", "في", "عند", "بلون", "طرح", "اتحاد",
                               "تقاطع", "درجة", "اذا", "والا", "لكل", "طالما",
                               "يساوي", "معادلة", "ارسم", "اطبع", "ارجع", "دالة",
                               "حيث", "منزلق", "خطوة"].contains(&n.as_str()),
            _ => false,
        }
    }
    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_implicit()?;
        loop {
            if self.eat_sym("×") || self.eat_sym("*") {
                let rhs = self.parse_implicit()?;
                lhs = Expr::Binary("×".into(), Box::new(lhs), Box::new(rhs));
            } else if self.eat_sym("÷") || self.eat_sym("/") {
                let rhs = self.parse_implicit()?;
                lhs = Expr::Binary("÷".into(), Box::new(lhs), Box::new(rhs));
            } else { break; }
        }
        Ok(lhs)
    }
    /// ضرب ضمني بأولوية أعلى من × ÷ الصريحين: ٢س، ٣(س+١)، ١÷٢س = ١÷(٢س).
    fn parse_implicit(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_pow()?;
        while self.starts_primary() {
            let rhs = self.parse_pow()?;
            lhs = Expr::Binary("×".into(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
    fn parse_pow(&mut self) -> Result<Expr, String> {
        let lhs = self.parse_unary()?;
        if self.eat_sym("^") {
            let rhs = self.parse_pow()?;
            return Ok(Expr::Binary("^".into(), Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }
    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.is_sym("-") {
            self.bump();
            return Ok(Expr::Unary("-".into(), Box::new(self.parse_unary()?)));
        }
        if self.is_kw("ليس") {
            self.bump();
            return Ok(Expr::Unary("ليس".into(), Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }
    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut e = self.parse_primary()?;
        loop {
            if self.is_sym(".") {
                self.bump();
                let name = match self.bump() {
                    Tok::Ident(n) => n,
                    _ => return Err(format!("خطأ في السطر {}: توقّعت اسم طريقة بعد «.»", self.line())),
                };
                let args = if self.is_sym("(") { self.parse_args()? } else { Vec::new() };
                e = Expr::Method(Box::new(e), name, args);
            } else if self.is_kw("درجة") {
                self.bump();
                e = Expr::Binary("×".into(), Box::new(e),
                    Box::new(Expr::Num(std::f64::consts::PI / 180.0)));
            } else { break; }
        }
        Ok(e)
    }
    fn parse_args(&mut self) -> Result<Vec<Expr>, String> {
        self.expect_sym("(")?;
        let mut args = Vec::new();
        if !self.is_sym(")") {
            loop {
                // معامل مسمى: نصف_قطر: ٥ — نتجاهل الاسم في النموذج الأول
                if let Tok::Ident(_) = self.peek() {
                    if matches!(self.peek2(), Tok::Sym(s) if s == ":") {
                        self.bump();
                        self.bump();
                    }
                }
                args.push(self.parse_expr()?);
                if self.eat_sym("،") || self.eat_sym(",") { continue; }
                break;
            }
        }
        self.expect_sym(")")?;
        Ok(args)
    }
    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.bump() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(name) => {
                // دائرة = معادلة س² + ص² = ٢٥ — معادلة قيمة تُخزَّن ثم تُرسم
                if name == "معادلة" {
                    let lhs = self.parse_expr()?;
                    if !self.eat_sym("=") {
                        return Err(format!(
                            "خطأ في السطر {}: «معادلة» تحتاج علامة «=» بين طرفيها",
                            self.line()));
                    }
                    let rhs = self.parse_expr()?;
                    return Ok(Expr::Equation(Box::new(lhs), Box::new(rhs)));
                }
                if name == "صح" { return Ok(Expr::Bool(true)); }
                if name == "خطا" { return Ok(Expr::Bool(false)); }
                if self.is_sym("(") {
                    let args = self.parse_args()?;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Tok::Sym(s) if s == "(" => {
                let first = self.parse_expr()?;
                if self.eat_sym("،") || self.eat_sym(",") {
                    let mut items = vec![first];
                    loop {
                        items.push(self.parse_expr()?);
                        if self.eat_sym("،") || self.eat_sym(",") { continue; }
                        break;
                    }
                    self.expect_sym(")")?;
                    Ok(Expr::Vector(items))
                } else {
                    self.expect_sym(")")?;
                    Ok(first)
                }
            }
            Tok::Sym(s) if s == "[" => {
                let mut items = Vec::new();
                if !self.is_sym("]") {
                    loop {
                        items.push(self.parse_expr()?);
                        if self.eat_sym("،") || self.eat_sym(",") { continue; }
                        break;
                    }
                }
                self.expect_sym("]")?;
                Ok(Expr::Vector(items))
            }
            t => Err(format!("خطأ في السطر {}: تعبير غير متوقع {:?}", self.line(), t)),
        }
    }
}

// ============================== القيم والمجسمات ==============================

type Rgb = [u8; 3];

/// عدد قد يكون ثابتًا أو تعبيرًا حيًّا يعتمد على «زمن» أو منزلق:
/// كرة(٢ + جا(زمن)) و.دوّر(ع، زمن × ٣٠) يتحركان في الشيدر دون إعادة ترجمة،
/// وفي PNG يُقيَّمان عند زمن اللقطة وقيم المنزلقات الحالية.
#[derive(Clone, Debug)]
enum Dyn {
    Const(f64),
    Expr(Expr, HashMap<String, Value>),
}
impl Dyn {
    fn val(&self) -> f64 {
        match self {
            Dyn::Const(n) => *n,
            Dyn::Expr(e, env) => match eval_expr_xyz(e, env, None, None) {
                Ok(Value::Num(n)) if n.is_finite() => n,
                _ => 0.0,
            },
        }
    }
    fn uses_var(&self, name: &str) -> bool {
        match self {
            Dyn::Const(_) => false,
            Dyn::Expr(e, _) => {
                let mut used = HashSet::new();
                vars_used(e, &mut used);
                used.contains(name)
            }
        }
    }
}

impl Dyn {
    fn shader(&self, lang: ShaderLang, sliders: &[SliderDef]) -> Result<String, String> {
        match self {
            Dyn::Const(n) => Ok(glsl_num(*n)),
            Dyn::Expr(e, env) => Ok(format!("({})", expr_shader(e, env, lang, sliders)?)),
        }
    }
}

#[derive(Clone, Debug)]
enum Solid {
    Sphere(Dyn),
    Cube(Dyn, Dyn, Dyn),
    Cylinder(Dyn, Dyn),
    Cone(Dyn, Dyn),
    Torus(Dyn, Dyn),
    Translate(Box<Solid>, [Dyn; 3]),
    Rotate(Box<Solid>, usize, Dyn), // محور 0=س 1=ص 2=ع، زاوية بالراديان
    Scale(Box<Solid>, Dyn),
    Colored(Box<Solid>, Rgb),
    Boolean(String, Box<Solid>, Box<Solid>),
}

#[derive(Clone, Debug)]
enum Value {
    Num(f64),
    Bool(bool),
    Str(String),
    Vector(Vec<f64>),
    Color(Rgb),
    Solid(Box<Solid>),
    /// معادلة مخزَّنة مع بيئتها وقت تعريفها: دائرة = معادلة س² + ص² = ٢٥
    Equation(Expr, Expr, HashMap<String, Value>),
    Nil,
}

impl Value {
    fn as_num(&self) -> Result<f64, String> {
        match self {
            Value::Num(n) => Ok(*n),
            _ => Err("توقّعت عددًا".into()),
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0,
            Value::Nil => false,
            _ => true,
        }
    }
    fn display(&self) -> String {
        match self {
            Value::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    format!("{:.4}", n).trim_end_matches('0').trim_end_matches('.').to_string()
                }
            }
            Value::Bool(b) => if *b { "صح".into() } else { "خطأ".into() },
            Value::Str(s) => s.clone(),
            Value::Vector(v) => format!("({})",
                v.iter().map(|n| Value::Num(*n).display()).collect::<Vec<_>>().join("، ")),
            Value::Color(c) => format!("لون{:?}", c),
            Value::Solid(_) => "مجسّم".into(),
            Value::Equation(..) => "معادلة".into(),
            Value::Nil => "لا_شيء".into(),
        }
    }
}

fn named_color(name: &str) -> Option<Rgb> {
    Some(match name {
        "احمر" => [220, 50, 47],
        "ازرق" => [38, 110, 220],
        "اخضر" => [40, 180, 90],
        "ذهبي" => [212, 160, 32],
        "فضي" => [190, 195, 205],
        "ابيض" => [245, 245, 245],
        "اسود" => [30, 30, 30],
        "اصفر" => [240, 200, 40],
        "برتقالي" => [240, 130, 40],
        "بنفسجي" => [150, 80, 200],
        "سماوي" => [70, 190, 230],
        "وردي" => [240, 140, 180],
        "رملي" => [220, 200, 160],
        _ => return None,
    })
}

// ============================== المشهد ==============================

#[derive(Clone)]
enum Drawn {
    Curve2D { expr: Expr, env: HashMap<String, Value>, color: Rgb },          // ص = f(س)
    Implicit2D { expr: Expr, env: HashMap<String, Value>, color: Rgb },       // f(س,ص)=0
    Polar { expr: Expr, env: HashMap<String, Value>, color: Rgb },            // ر = f(θ)
    Surface { expr: Expr, env: HashMap<String, Value>, color: Rgb, gradient: bool }, // ع = f(س,ص)
    Implicit3D { expr: Expr, env: HashMap<String, Value>, color: Rgb },       // f(س,ص,ع)=0
    Solid(Solid, Rgb),
}

/// تعريف منزلق تفاعلي: تولّد واجهة الويب شريط تمرير له وتُمرّر قيمته Uniform.
#[derive(Clone, Debug)]
struct SliderDef {
    name: String,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
}

struct Scene {
    drawn: Vec<Drawn>,
    sliders: Vec<SliderDef>,
    show_axes: bool,
    /// منظور يدوي من الواجهة للقطة PNG: None تلقائي، Some(false)=2D، Some(true)=3D
    view_override: Option<bool>,
}
impl Default for Scene {
    fn default() -> Self {
        Scene { drawn: Vec::new(), sliders: Vec::new(), show_axes: true,
                view_override: None }
    }
}

/// المنظور التلقائي: أي مجسّم/سطح/ضمنية ثلاثية => 3D، وغير ذلك
/// (منحنيات صريحة/ضمنية/قطبية فقط، أو مشهد فارغ) => 2D مسطّح.
fn scene_is_3d(scene: &Scene) -> bool {
    scene.drawn.iter().any(|d| matches!(d,
        Drawn::Solid(..) | Drawn::Surface { .. } | Drawn::Implicit3D { .. }))
}
fn scene_view(scene: &Scene) -> &'static str {
    if scene_is_3d(scene) { "3d" } else { "2d" }
}
fn scene_effective_3d(scene: &Scene) -> bool {
    scene.view_override.unwrap_or_else(|| scene_is_3d(scene))
}

/// هل يستخدم المشهد متغير «زمن» في أي معادلة أو مجسّم؟
fn scene_uses_time(scene: &Scene) -> bool {
    fn expr_uses(e: &Expr) -> bool {
        let mut used = HashSet::new();
        vars_used(e, &mut used);
        used.contains("زمن")
    }
    fn solid_uses(s: &Solid) -> bool {
        match s {
            Solid::Sphere(r) => r.uses_var("زمن"),
            Solid::Cube(x, y, z) => x.uses_var("زمن") || y.uses_var("زمن") || z.uses_var("زمن"),
            Solid::Cylinder(a, b) | Solid::Cone(a, b) | Solid::Torus(a, b) =>
                a.uses_var("زمن") || b.uses_var("زمن"),
            Solid::Translate(c, t) => solid_uses(c) || t.iter().any(|d| d.uses_var("زمن")),
            Solid::Rotate(c, _, a) => solid_uses(c) || a.uses_var("زمن"),
            Solid::Scale(c, f) => solid_uses(c) || f.uses_var("زمن"),
            Solid::Colored(c, _) => solid_uses(c),
            Solid::Boolean(_, a, b) => solid_uses(a) || solid_uses(b),
        }
    }
    scene.drawn.iter().any(|d| match d {
        Drawn::Curve2D { expr, .. } | Drawn::Implicit2D { expr, .. }
        | Drawn::Polar { expr, .. } | Drawn::Surface { expr, .. }
        | Drawn::Implicit3D { expr, .. } => expr_uses(expr),
        Drawn::Solid(s, _) => solid_uses(s),
    })
}

/// معلومات المشهد للواجهة (JSON): المنزلقات وهل يستخدم «زمن».
fn scene_info_json(interp: &Interp) -> String {
    let sliders: Vec<String> = interp.scene.sliders.iter().map(|s| format!(
        "{{\"name\":\"{}\",\"min\":{},\"max\":{},\"step\":{},\"value\":{}}}",
        s.name, s.min, s.max, s.step, s.value)).collect();
    format!("{{\"sliders\":[{}],\"usesTime\":{},\"drawn\":{},\"view\":\"{}\"}}",
        sliders.join(","), scene_uses_time(&interp.scene),
        interp.scene.drawn.len(), scene_view(&interp.scene))
}

// ============================== المفسر ==============================

enum Flow {
    Normal,
    Return(Value),
}

struct Interp {
    vars: HashMap<String, Value>,
    funcs: HashMap<String, (Vec<String>, Vec<Stmt>)>,
    math_funcs: HashMap<String, (Vec<String>, Expr)>,
    scene: Scene,
    output: Vec<String>,
    /// قيم خارجية من الواجهة (منزلقات/زمن اللقطة) تتغلب على القيم الابتدائية
    overrides: HashMap<String, f64>,
}

impl Interp {
    fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert("ط".to_string(), Value::Num(std::f64::consts::PI));
        // «زمن»: ثوانٍ منذ بدء التشغيل؛ في الشيدر uTime/u.time، وفي PNG زمن اللقطة
        vars.insert("زمن".to_string(), Value::Num(0.0));
        vars.insert("هـ".to_string(), Value::Num(std::f64::consts::E));
        for name in ["احمر","ازرق","اخضر","ذهبي","فضي","ابيض","اسود","اصفر",
                     "برتقالي","بنفسجي","سماوي","وردي","رملي"] {
            vars.insert(name.to_string(), Value::Color(named_color(name).unwrap()));
        }
        Interp { vars, funcs: HashMap::new(), math_funcs: HashMap::new(),
                 scene: Scene::default(), output: Vec::new(),
                 overrides: HashMap::new() }
    }

    fn run(&mut self, stmts: &[Stmt]) -> Result<(), String> {
        for s in stmts {
            if let Flow::Return(_) = self.exec(s)? { break; }
        }
        Ok(())
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, String> {
        for s in stmts {
            if let f @ Flow::Return(_) = self.exec(s)? { return Ok(f); }
        }
        Ok(Flow::Normal)
    }

    fn exec(&mut self, stmt: &Stmt) -> Result<Flow, String> {
        match stmt {
            Stmt::Assign(name, e) => {
                let v = self.eval(e)?;
                self.vars.insert(name.clone(), v);
            }
            Stmt::AugAssign(name, op, e) => {
                let cur = self.vars.get(name).cloned()
                    .ok_or_else(|| format!("الاسم «{}» غير معرّف", name))?.as_num()?;
                let rhs = self.eval(e)?.as_num()?;
                let v = match op.as_str() {
                    "+=" => cur + rhs, "-=" => cur - rhs, "*=" => cur * rhs,
                    _ => cur,
                };
                self.vars.insert(name.clone(), Value::Num(v));
            }
            Stmt::If(cond, then, els) => {
                if self.eval(cond)?.truthy() {
                    return self.exec_block(then);
                } else {
                    return self.exec_block(els);
                }
            }
            Stmt::For(name, iter, body) => {
                let values: Vec<f64> = match iter {
                    Expr::Range(a, b) => {
                        let (a, b) = (self.eval(a)?.as_num()?, self.eval(b)?.as_num()?);
                        let mut v = Vec::new();
                        let mut x = a;
                        while x <= b + 1e-9 { v.push(x); x += 1.0; }
                        v
                    }
                    _ => match self.eval(iter)? {
                        Value::Vector(v) => v,
                        _ => return Err("«لكل» تحتاج فترة مثل ١..٨".into()),
                    },
                };
                for x in values {
                    self.vars.insert(name.clone(), Value::Num(x));
                    if let f @ Flow::Return(_) = self.exec_block(body)? { return Ok(f); }
                }
            }
            Stmt::While(cond, body) => {
                let mut guard = 0;
                while self.eval(cond)?.truthy() {
                    guard += 1;
                    if guard > 100_000 { return Err("حلقة «طالما» تجاوزت الحد الآمن".into()); }
                    if let f @ Flow::Return(_) = self.exec_block(body)? { return Ok(f); }
                }
            }
            Stmt::FuncDef(name, params, body) => {
                self.funcs.insert(name.clone(), (params.clone(), body.clone()));
            }
            Stmt::MathFuncDef(name, params, body) => {
                self.math_funcs.insert(name.clone(), (params.clone(), body.clone()));
            }
            Stmt::Return(e) => return Ok(Flow::Return(self.eval(e)?)),
            Stmt::Print(e) => {
                let v = self.eval(e)?;
                self.output.push(v.display());
            }
            Stmt::Slider { name, min, max, step, init } => {
                let (min, max) = (self.eval(min)?.as_num()?, self.eval(max)?.as_num()?);
                if !(min < max) {
                    return Err(format!(
                        "المنزلق «{}»: الحد الأدنى يجب أن يكون أصغر من الأقصى", name));
                }
                let step = match step {
                    Some(e) => self.eval(e)?.as_num()?,
                    None => (max - min) / 100.0,
                };
                if step <= 0.0 {
                    return Err(format!("المنزلق «{}»: الخطوة يجب أن تكون موجبة", name));
                }
                let init = match init {
                    Some(e) => self.eval(e)?.as_num()?,
                    None => (min + max) / 2.0,
                };
                let value = self.overrides.get(name).copied().unwrap_or(init)
                    .clamp(min, max);
                if let Some(old) = self.scene.sliders.iter_mut().find(|s| &s.name == name) {
                    *old = SliderDef { name: name.clone(), min, max, step, value };
                } else {
                    if self.scene.sliders.len() >= 8 {
                        return Err("الحد الأقصى ٨ منزلقات في المشهد الواحد".into());
                    }
                    self.scene.sliders.push(SliderDef {
                        name: name.clone(), min, max, step, value });
                }
                self.vars.insert(name.clone(), Value::Num(value));
            }
            Stmt::Draw(item) => self.exec_draw(item)?,
            Stmt::ExprStmt(e) => { self.eval(e)?; }
        }
        Ok(Flow::Normal)
    }

    fn color_of(&mut self, c: &Option<Expr>, default: Rgb) -> Result<Rgb, String> {
        match c {
            None => Ok(default),
            Some(e) => match self.eval(e)? {
                Value::Color(rgb) => Ok(rgb),
                _ => Err("توقّعت لونًا بعد «بلون»".into()),
            },
        }
    }

    fn push_equation(&mut self, lhs: &Expr, rhs: &Expr,
                     env: HashMap<String, Value>, color: Rgb, gradient: bool) {
        let mut used = HashSet::new();
        vars_used(lhs, &mut used);
        vars_used(rhs, &mut used);
        let diff = Expr::Binary("-".into(), Box::new(lhs.clone()), Box::new(rhs.clone()));
        let drawn = match lhs {
            Expr::Var(n) if n == "ص" && !used.contains("ع") => {
                Drawn::Curve2D { expr: rhs.clone(), env, color }
            }
            Expr::Var(n) if n == "ع" => {
                Drawn::Surface { expr: rhs.clone(), env, color, gradient }
            }
            Expr::Var(n) if n == "ر" => {
                Drawn::Polar { expr: rhs.clone(), env, color }
            }
            _ if used.contains("ع") => Drawn::Implicit3D { expr: diff, env, color },
            _ => Drawn::Implicit2D { expr: diff, env, color },
        };
        self.scene.drawn.push(drawn);
    }

    fn exec_draw(&mut self, item: &DrawItem) -> Result<(), String> {
        match item {
            DrawItem::Equation { lhs, rhs, color } => {
                // سطح بلا لون محدد: تدرج لوني حسب الارتفاع
                let gradient = color.is_none();
                let color = self.color_of(color, [38, 110, 220])?;
                let env = self.vars.clone();
                self.push_equation(lhs, rhs, env, color, gradient);
            }
            DrawItem::Value { expr, color, at } => {
                let color_expr_none = color.is_none();
                let color = self.color_of(color, [212, 160, 32])?;
                let v = self.eval(expr)?;
                match v {
                    Value::Solid(s) => {
                        let mut solid = *s;
                        if let Some(at_expr) = at {
                            if let Value::Vector(p) = self.eval(at_expr)? {
                                let mut t = [Dyn::Const(0.0), Dyn::Const(0.0), Dyn::Const(0.0)];
                                if let Expr::Vector(items) = at_expr {
                                    for (i, item) in items.iter().take(3).enumerate() {
                                        t[i] = dyn_of(item, &self.vars);
                                    }
                                } else {
                                    for (i, x) in p.iter().take(3).enumerate() {
                                        t[i] = Dyn::Const(*x);
                                    }
                                }
                                solid = Solid::Translate(Box::new(solid), t);
                            }
                        }
                        self.scene.drawn.push(Drawn::Solid(solid, color));
                    }
                    Value::Equation(lhs, rhs, env) => {
                        self.push_equation(&lhs, &rhs, env, color, color_expr_none);
                    }
                    other => self.output.push(other.display()),
                }
            }
        }
        Ok(())
    }

    fn eval(&mut self, e: &Expr) -> Result<Value, String> {
        let vars = self.vars.clone();
        eval_expr(e, &vars, Some(self))
    }

    fn call_user(&mut self, name: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
        if let Some((params, body)) = self.math_funcs.get(name).cloned() {
            let mut local = self.vars.clone();
            for (p, a) in params.iter().zip(args) { local.insert(p.clone(), a); }
            return Ok(Some(eval_expr(&body, &local, Some(self))?));
        }
        if let Some((params, body)) = self.funcs.get(name).cloned() {
            let saved: Vec<(String, Option<Value>)> = params.iter()
                .map(|p| (p.clone(), self.vars.get(p).cloned())).collect();
            for (p, a) in params.iter().zip(args) { self.vars.insert(p.clone(), a); }
            let flow = self.exec_block(&body)?;
            for (p, old) in saved {
                match old {
                    Some(v) => { self.vars.insert(p, v); }
                    None => { self.vars.remove(&p); }
                }
            }
            return Ok(Some(match flow {
                Flow::Return(v) => v,
                Flow::Normal => Value::Nil,
            }));
        }
        Ok(None)
    }
}

/// تحويل تعبير معامل مجسّم إلى Dyn: الرقم الصريح ثابت، وغيره تعبير حي
/// ببيئته وقت الإنشاء (فيتحرك مع «زمن» والمنزلقات في الشيدر).
fn dyn_of(e: &Expr, vars: &HashMap<String, Value>) -> Dyn {
    match e {
        Expr::Num(n) => Dyn::Const(*n),
        _ => Dyn::Expr(e.clone(), vars.clone()),
    }
}

/// تقييم تعبير. `interp` اختياري لاستدعاء دوال المستخدم؛ عند الرسم نمرر None
/// مع بيئة فيها س/ص/ع مربوطة بقيم النقطة الحالية.
fn eval_expr(e: &Expr, vars: &HashMap<String, Value>,
             interp: Option<&mut Interp>) -> Result<Value, String> {
    eval_expr_xyz(e, vars, interp, None)
}

/// xyz: قيم (س، ص، ع) الحالية عند رسم معادلة، دون نسخ البيئة كل مرة.
fn eval_expr_xyz(e: &Expr, vars: &HashMap<String, Value>,
             mut interp: Option<&mut Interp>,
             xyz: Option<(f64, f64, f64)>) -> Result<Value, String> {
    match e {
        Expr::Num(n) => Ok(Value::Num(*n)),
        Expr::Str(s) => Ok(Value::Str(s.clone())),
        Expr::Bool(b) => Ok(Value::Bool(*b)),
        Expr::Var(name) => {
            if let Some((s, p, a)) = xyz {
                match name.as_str() {
                    "س" | "θ" => return Ok(Value::Num(s)),
                    "ص" => return Ok(Value::Num(p)),
                    "ع" => return Ok(Value::Num(a)),
                    _ => {}
                }
            }
            vars.get(name).cloned()
                .ok_or_else(|| format!("الاسم «{}» غير معرّف", name))
        }
        Expr::Vector(items) => {
            let mut v = Vec::new();
            for it in items { v.push(eval_expr_xyz(it, vars, interp.as_deref_mut(), xyz)?.as_num()?); }
            Ok(Value::Vector(v))
        }
        Expr::Range(_, _) => Err("الفترة تُستخدم مع «لكل»".into()),
        Expr::Equation(lhs, rhs) => Ok(Value::Equation(
            (**lhs).clone(), (**rhs).clone(), vars.clone())),
        Expr::Unary(op, a) => {
            let v = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?;
            match op.as_str() {
                "-" => Ok(Value::Num(-v.as_num()?)),
                "ليس" => Ok(Value::Bool(!v.truthy())),
                _ => Err(format!("عامل أحادي غير معروف {}", op)),
            }
        }
        Expr::Binary(op, a, b) => {
            match op.as_str() {
                "و" => {
                    let l = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.truthy();
                    if !l { return Ok(Value::Bool(false)); }
                    return Ok(Value::Bool(eval_expr_xyz(b, vars, interp.as_deref_mut(), xyz)?.truthy()));
                }
                "او" => {
                    let l = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.truthy();
                    if l { return Ok(Value::Bool(true)); }
                    return Ok(Value::Bool(eval_expr_xyz(b, vars, interp.as_deref_mut(), xyz)?.truthy()));
                }
                "طرح" | "اتحاد" | "تقاطع" => {
                    let l = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?;
                    let r = eval_expr_xyz(b, vars, interp.as_deref_mut(), xyz)?;
                    match (l, r) {
                        (Value::Solid(x), Value::Solid(y)) => Ok(Value::Solid(Box::new(
                            Solid::Boolean(op.clone(), x, y)))),
                        _ => Err(format!("«{}» تعمل على مجسمات فقط", op)),
                    }
                }
                _ => {
                    let l = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?;
                    let r = eval_expr_xyz(b, vars, interp.as_deref_mut(), xyz)?;
                    let (x, y) = (l.as_num()?, r.as_num()?);
                    Ok(match op.as_str() {
                        "+" => Value::Num(x + y),
                        "-" => Value::Num(x - y),
                        "×" => Value::Num(x * y),
                        "÷" => {
                            if y == 0.0 { return Err("القسمة على صفر".into()); }
                            Value::Num(x / y)
                        }
                        "^" => Value::Num(x.powf(y)),
                        "==" => Value::Bool((x - y).abs() < 1e-9),
                        "≠" => Value::Bool((x - y).abs() >= 1e-9),
                        "<" => Value::Bool(x < y),
                        ">" => Value::Bool(x > y),
                        "≤" => Value::Bool(x <= y),
                        "≥" => Value::Bool(x >= y),
                        _ => return Err(format!("عامل غير معروف {}", op)),
                    })
                }
            }
        }
        Expr::Call(name, args) => {
            let mut vals = Vec::new();
            for a in args { vals.push(eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?); }
            let nums: Vec<f64> = vals.iter().map(|v| v.as_num()).collect::<Result<_, _>>()
                .unwrap_or_default();
            let need = |n: usize| -> Result<(), String> {
                if nums.len() >= n { Ok(()) }
                else { Err(format!("«{}» تحتاج {} معاملًا على الأقل", name, n)) }
            };
            match name.as_str() {
                // دوال رياضية بأسمائها المدرسية
                "جا" | "sin" => { need(1)?; Ok(Value::Num(nums[0].sin())) }
                "جتا" | "cos" => { need(1)?; Ok(Value::Num(nums[0].cos())) }
                "ظا" | "tan" => { need(1)?; Ok(Value::Num(nums[0].tan())) }
                "قوس_جا" => { need(1)?; Ok(Value::Num(nums[0].asin())) }
                "قوس_جتا" => { need(1)?; Ok(Value::Num(nums[0].acos())) }
                "قوس_ظا" => { need(1)?; Ok(Value::Num(nums[0].atan())) }
                "جذر" | "sqrt" => { need(1)?; Ok(Value::Num(nums[0].sqrt())) }
                "لو" | "log" => { need(1)?; Ok(Value::Num(nums[0].ln())) }
                "مطلق" | "abs" => { need(1)?; Ok(Value::Num(nums[0].abs())) }
                "اس" | "exp" => { need(1)?; Ok(Value::Num(nums[0].exp())) }
                // مجسمات بدائية
                "كرة" => {
                    need(1)?;
                    if nums[0] <= 0.0 { return Err("الكرة تحتاج نصف قطر موجبًا".into()); }
                    Ok(Value::Solid(Box::new(Solid::Sphere(dyn_of(&args[0], vars)))))
                }
                "مكعب" => {
                    need(1)?;
                    let (x, y, z) = if args.len() >= 3 {
                        (dyn_of(&args[0], vars), dyn_of(&args[1], vars), dyn_of(&args[2], vars))
                    } else {
                        let d = dyn_of(&args[0], vars);
                        (d.clone(), d.clone(), d)
                    };
                    Ok(Value::Solid(Box::new(Solid::Cube(x, y, z))))
                }
                "اسطوانة" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Cylinder(
                        dyn_of(&args[0], vars), dyn_of(&args[1], vars)))))
                }
                "مخروط" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Cone(
                        dyn_of(&args[0], vars), dyn_of(&args[1], vars)))))
                }
                "طورس" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Torus(
                        dyn_of(&args[0], vars), dyn_of(&args[1], vars)))))
                }
                _ => {
                    if let Some(it) = interp.as_deref_mut() {
                        if let Some(v) = it.call_user(name, vals)? {
                            return Ok(v);
                        }
                    }
                    Err(format!("الدالة «{}» غير معرّفة", name))
                }
            }
        }
        Expr::Method(obj, name, args) => {
            let base = eval_expr_xyz(obj, vars, interp.as_deref_mut(), xyz)?;
            let solid = match base {
                Value::Solid(s) => *s,
                _ => return Err(format!("الطريقة «{}» تعمل على مجسّم", name)),
            };
            match name.as_str() {
                "حرك" => {
                    let mut t = [Dyn::Const(0.0), Dyn::Const(0.0), Dyn::Const(0.0)];
                    for (i, a) in args.iter().take(3).enumerate() {
                        eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                        t[i] = dyn_of(a, vars);
                    }
                    Ok(Value::Solid(Box::new(Solid::Translate(Box::new(solid), t))))
                }
                "دور" => {
                    // دوّر(ع، ٤٥ درجة) — المحور اسم متغير س/ص/ع
                    let axis = match args.first() {
                        Some(Expr::Var(n)) if n == "س" => 0,
                        Some(Expr::Var(n)) if n == "ص" => 1,
                        Some(Expr::Var(n)) if n == "ع" => 2,
                        _ => return Err("«دوّر» تحتاج محورًا: س أو ص أو ع".into()),
                    };
                    let angle = match args.get(1) {
                        Some(a) => {
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                            dyn_of(a, vars)
                        }
                        None => return Err("«دوّر» تحتاج زاوية".into()),
                    };
                    Ok(Value::Solid(Box::new(Solid::Rotate(Box::new(solid), axis, angle))))
                }
                "كبر" => {
                    let f = match args.first() {
                        Some(a) => {
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                            dyn_of(a, vars)
                        }
                        None => return Err("«كبّر» تحتاج معاملًا".into()),
                    };
                    Ok(Value::Solid(Box::new(Solid::Scale(Box::new(solid), f))))
                }
                "لون" => {
                    let c = match args.first() {
                        Some(a) => eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?,
                        None => return Err("«لوّن» تحتاج لونًا".into()),
                    };
                    match c {
                        Value::Color(rgb) => Ok(Value::Solid(Box::new(
                            Solid::Colored(Box::new(solid), rgb)))),
                        _ => Err("«لوّن» تحتاج لونًا".into()),
                    }
                }
                _ => Err(format!("الطريقة «{}» غير معروفة", name)),
            }
        }
    }
}

// ============================== محرك الرسم ==============================

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<Rgb>,
}
impl Canvas {
    fn new(w: usize, h: usize, bg: Rgb) -> Self {
        Canvas { w, h, px: vec![bg; w * h] }
    }
    fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    fn disc(&mut self, cx: f64, cy: f64, r: f64, c: Rgb) {
        let r_i = r.ceil() as i32;
        for dy in -r_i..=r_i {
            for dx in -r_i..=r_i {
                if (dx * dx + dy * dy) as f64 <= r * r {
                    self.set(cx as i32 + dx, cy as i32 + dy, c);
                }
            }
        }
    }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: Rgb, thick: f64) {
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil() as i32;
        if steps <= 0 { self.disc(x0, y0, thick, c); return; }
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            self.disc(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, thick, c);
        }
    }
    fn rect(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, c: Rgb) {
        for y in y0..y1.min(self.h) {
            for x in x0..x1.min(self.w) {
                self.px[y * self.w + x] = c;
            }
        }
    }
}

fn eval_at(expr: &Expr, env: &HashMap<String, Value>, s: f64, p: f64, a: f64) -> f64 {
    match eval_expr_xyz(expr, env, None, Some((s, p, a))) {
        Ok(Value::Num(n)) if n.is_finite() => n,
        _ => f64::NAN,
    }
}

/// لوحة ثنائية الأبعاد: محاور س/ص، منحنيات صريحة وقطبية وضمنية (Marching Squares).
fn render_2d(cv: &mut Canvas, scene: &Scene, ox: usize, oy: usize, w: usize, h: usize) {
    cv.rect(ox, oy, ox + w, oy + h, [250, 250, 247]);
    let range = 6.5f64;
    // مقياس موحّد للمحورين حتى تبقى الدائرة دائرة
    let scale = (w.min(h) as f64) / (2.0 * range);
    let cx = ox as f64 + w as f64 / 2.0;
    let cy = oy as f64 + h as f64 / 2.0;
    let to_px = |s: f64, p: f64| -> (f64, f64) {
        (cx + s * scale, cy - p * scale)
    };
    // شبكة ومحاور
    for g in -6..=6 {
        let (x, _) = to_px(g as f64, 0.0);
        let (_, y) = to_px(0.0, g as f64);
        let c = if g == 0 { [90, 90, 90] } else { [225, 228, 232] };
        cv.line(x, oy as f64, x, (oy + h) as f64, c, if g == 0 { 1.2 } else { 0.6 });
        cv.line(ox as f64, y, (ox + w) as f64, y, c, if g == 0 { 1.2 } else { 0.6 });
    }
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Curve2D { expr, env, color } => {
                let mut prev: Option<(f64, f64)> = None;
                for i in 0..=800 {
                    let s = -range + 2.0 * range * i as f64 / 800.0;
                    let p = eval_at(expr, env, s, 0.0, 0.0);
                    if p.is_nan() || p.abs() > range * 1.2 { prev = None; continue; }
                    let pt = to_px(s, p);
                    if let Some(q) = prev { cv.line(q.0, q.1, pt.0, pt.1, *color, 2.0); }
                    prev = Some(pt);
                }
            }
            Drawn::Polar { expr, env, color } => {
                let mut prev: Option<(f64, f64)> = None;
                for i in 0..=720 {
                    let th = 2.0 * std::f64::consts::PI * i as f64 / 720.0;
                    let r = eval_at(expr, env, th, 0.0, 0.0);
                    if r.is_nan() { prev = None; continue; }
                    let pt = to_px(r * th.cos(), r * th.sin());
                    if let Some(q) = prev { cv.line(q.0, q.1, pt.0, pt.1, *color, 2.0); }
                    prev = Some(pt);
                }
            }
            Drawn::Implicit2D { expr, env, color } => {
                let n = 160usize;
                let mut grid = vec![0.0f64; (n + 1) * (n + 1)];
                for j in 0..=n {
                    for i in 0..=n {
                        let s = -range + 2.0 * range * i as f64 / n as f64;
                        let p = range - 2.0 * range * j as f64 / n as f64;
                        grid[j * (n + 1) + i] = eval_at(expr, env, s, p, 0.0);
                    }
                }
                let pt = |i: usize, j: usize| -> (f64, f64) {
                    let s = -range + 2.0 * range * i as f64 / n as f64;
                    let p = range - 2.0 * range * j as f64 / n as f64;
                    to_px(s, p)
                };
                for j in 0..n {
                    for i in 0..n {
                        let corners = [
                            (i, j, grid[j * (n + 1) + i]),
                            (i + 1, j, grid[j * (n + 1) + i + 1]),
                            (i + 1, j + 1, grid[(j + 1) * (n + 1) + i + 1]),
                            (i, j + 1, grid[(j + 1) * (n + 1) + i]),
                        ];
                        let mut crossings = Vec::new();
                        for k in 0..4 {
                            let (x0, y0, v0) = corners[k];
                            let (x1, y1, v1) = corners[(k + 1) % 4];
                            if v0.is_nan() || v1.is_nan() { continue; }
                            if (v0 < 0.0) != (v1 < 0.0) {
                                let t = v0 / (v0 - v1);
                                let a = pt(x0, y0);
                                let b = pt(x1, y1);
                                crossings.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
                            }
                        }
                        if crossings.len() >= 2 {
                            cv.line(crossings[0].0, crossings[0].1,
                                    crossings[1].0, crossings[1].1, *color, 2.0);
                        }
                        if crossings.len() == 4 {
                            cv.line(crossings[2].0, crossings[2].1,
                                    crossings[3].0, crossings[3].1, *color, 2.0);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------- SDF ثلاثي الأبعاد ----------
fn sdf_solid(solid: &Solid, p: [f64; 3], base_color: Rgb) -> (f64, Rgb) {
    match solid {
        Solid::Sphere(r) => ((p[0]*p[0] + p[1]*p[1] + p[2]*p[2]).sqrt() - r.val(), base_color),
        Solid::Cube(x, y, z) => {
            let d = [p[0].abs() - x.val() / 2.0, p[1].abs() - y.val() / 2.0, p[2].abs() - z.val() / 2.0];
            let outside = (d[0].max(0.0).powi(2) + d[1].max(0.0).powi(2)
                + d[2].max(0.0).powi(2)).sqrt();
            (outside + d[0].max(d[1]).max(d[2]).min(0.0), base_color)
        }
        Solid::Cylinder(r, h) => {
            let dx = (p[0]*p[0] + p[1]*p[1]).sqrt() - r.val();
            let dz = p[2].abs() - h.val() / 2.0;
            let d = [dx, dz];
            ((d[0].max(0.0).powi(2) + d[1].max(0.0).powi(2)).sqrt()
                + d[0].max(d[1]).min(0.0), base_color)
        }
        Solid::Cone(r, h) => {
            // مخروط قمته لأعلى على محور ع
            let (r, h) = (r.val(), h.val());
            let q = (p[0]*p[0] + p[1]*p[1]).sqrt();
            let t = ((p[2] + h / 2.0) / h).clamp(0.0, 1.0);
            let radius_at = r * (1.0 - t);
            let side = (q - radius_at) * (h / (h*h + r*r).sqrt());
            let cap = (p[2].abs() - h / 2.0).max(-(p[2] + h / 2.0));
            (side.max(cap.min(side + 1.0)).max(p[2] - h / 2.0).max(-h / 2.0 - p[2]), base_color)
        }
        Solid::Torus(big_r, small_r) => {
            let qx = (p[0]*p[0] + p[1]*p[1]).sqrt() - big_r.val();
            ((qx*qx + p[2]*p[2]).sqrt() - small_r.val(), base_color)
        }
        Solid::Translate(child, t) => {
            sdf_solid(child, [p[0] - t[0].val(), p[1] - t[1].val(), p[2] - t[2].val()], base_color)
        }
        Solid::Rotate(child, axis, angle) => {
            let angle = angle.val();
            let (c, s) = (angle.cos(), angle.sin());
            let q = match axis {
                0 => [p[0], c * p[1] + s * p[2], -s * p[1] + c * p[2]],
                1 => [c * p[0] - s * p[2], p[1], s * p[0] + c * p[2]],
                _ => [c * p[0] + s * p[1], -s * p[0] + c * p[1], p[2]],
            };
            sdf_solid(child, q, base_color)
        }
        Solid::Scale(child, f) => {
            let f = f.val();
            let (d, c) = sdf_solid(child, [p[0] / f, p[1] / f, p[2] / f], base_color);
            (d * f.abs(), c)
        }
        Solid::Colored(child, rgb) => sdf_solid(child, p, *rgb),
        Solid::Boolean(op, a, b) => {
            let (da, ca) = sdf_solid(a, p, base_color);
            let (db, cb) = sdf_solid(b, p, base_color);
            match op.as_str() {
                "اتحاد" => if da < db { (da, ca) } else { (db, cb) },
                "تقاطع" => if da > db { (da, ca) } else { (db, cb) },
                _ => { // طرح: a - b
                    let d = da.max(-db);
                    if -db > da { (d, cb) } else { (d, ca) }
                }
            }
        }
    }
}

/// تدرج لوني حسب الارتفاع للأسطح بلا لون محدد: أزرق منخفض إلى أحمر مرتفع.
fn height_rgb(f: f64) -> Rgb {
    let t = ((f + 2.0) / 4.0).clamp(0.0, 1.0);
    let stops: [(f64, [f64; 3]); 5] = [
        (0.0, [26.0, 51.0, 204.0]), (0.35, [0.0, 204.0, 230.0]),
        (0.6, [26.0, 204.0, 77.0]), (0.85, [255.0, 217.0, 26.0]),
        (1.0, [230.0, 38.0, 26.0]),
    ];
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let k = (t - w[0].0) / (w[1].0 - w[0].0);
            return [0, 1, 2].map(|i| (w[0].1[i] + (w[1].1[i] - w[0].1[i]) * k) as u8);
        }
    }
    [230, 38, 26]
}

fn scene_sdf(scene: &Scene, p: [f64; 3]) -> (f64, Rgb) {
    let mut best = (f64::INFINITY, [200, 200, 200]);
    for drawn in &scene.drawn {
        let (d, c) = match drawn {
            Drawn::Solid(solid, color) => sdf_solid(solid, p, *color),
            Drawn::Surface { expr, env, color, gradient } => {
                if p[0].abs() > 4.2 || p[1].abs() > 4.2 {
                    (f64::INFINITY, *color)
                } else {
                    let f = eval_at(expr, env, p[0], p[1], 0.0);
                    if f.is_nan() {
                        (f64::INFINITY, *color)
                    } else {
                        // مسافة تقريبية محافظة للسطح ع = f(س,ص)
                        // قصّ السطح عند حدود مربعة نظيفة
                        let edge = (p[0].abs() - 3.2).max(p[1].abs() - 3.2);
                        let d = ((p[2] - f).abs() * 0.65 - 0.035).max(edge);
                        (d, if *gradient { height_rgb(f) } else { *color })
                    }
                }
            }
            Drawn::Implicit3D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], p[1], p[2]);
                if f.is_nan() { (f64::INFINITY, *color) }
                else { (f.abs() * 0.15 - 0.02, *color) }
            }
            Drawn::Curve2D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], 0.0, 0.0);
                if f.is_nan() { (f64::INFINITY, *color) }
                else {
                    let dy = p[1] - f;
                    ((dy * dy + p[2] * p[2]).sqrt() - 0.045, *color)
                }
            }
            Drawn::Implicit2D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], p[1], 0.0);
                if f.is_nan() { (f64::INFINITY, *color) }
                else { ((f * f + p[2] * p[2]).sqrt() - 0.045, *color) }
            }
            Drawn::Polar { expr, env, color } => {
                let th = p[1].atan2(p[0]);
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let f = eval_at(expr, env, th, 0.0, 0.0);
                let f2 = eval_at(expr, env, th + 2.0 * std::f64::consts::PI, 0.0, 0.0);
                let d = (r - f).abs().min((r - f2).abs());
                if d.is_nan() { (f64::INFINITY, *color) }
                else { ((d * d + p[2] * p[2]).sqrt() - 0.045, *color) }
            }
        };
        if d < best.0 { best = (d, c); }
    }
    if scene.show_axes {
        // محاور س أحمر، ص أخضر، ع أزرق من الأصل، وشبكة أرضية عند ع = -٣٫٤
        let axes: [([f64; 3], Rgb); 3] = [
            ([p[0].clamp(0.0, 5.0), 0.0, 0.0], [230, 51, 51]),
            ([0.0, p[1].clamp(0.0, 5.0), 0.0], [51, 204, 77]),
            ([0.0, 0.0, p[2].clamp(0.0, 5.0)], [51, 102, 255]),
        ];
        for (q, c) in axes {
            let d = ((p[0]-q[0]).powi(2) + (p[1]-q[1]).powi(2) + (p[2]-q[2]).powi(2))
                .sqrt() - 0.035;
            if d < best.0 { best = (d, c); }
        }
        let gd = (p[2] + 3.4).abs() - 0.02;
        let gd = gd.max(p[0].abs() - 5.0).max(p[1].abs() - 5.0);
        let fx = (p[0] - p[0].round()).abs();
        let fy = (p[1] - p[1].round()).abs();
        let line = fx.min(fy) < 0.03;
        let gc: Rgb = if line { [89, 115, 166] } else { [26, 33, 56] };
        if gd < best.0 { best = (gd, gc); }
    }
    best
}

fn normalize3(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0]*v[0] + v[1]*v[1] + v[2]*v[2]).sqrt();
    if l == 0.0 { v } else { [v[0] / l, v[1] / l, v[2] / l] }
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]]
}

/// لوحة ثلاثية الأبعاد: تتبع أشعة على حقول مسافة موقعة (SDF) مع إضاءة.
fn render_3d(cv: &mut Canvas, scene: &Scene, ox: usize, oy: usize, w: usize, h: usize) {
    let eye = [7.0, -8.6, 5.6];
    let target = [0.0, 0.0, 0.3];
    let fwd = normalize3([target[0]-eye[0], target[1]-eye[1], target[2]-eye[2]]);
    let right = normalize3(cross(fwd, [0.0, 0.0, 1.0]));
    let up = cross(right, fwd);
    let light = normalize3([0.6, -0.4, 0.9]);
    let aspect = w as f64 / h as f64;
    for py in 0..h {
        for px in 0..w {
            let u = (2.0 * (px as f64 + 0.5) / w as f64 - 1.0) * aspect * 0.62;
            let v = (1.0 - 2.0 * (py as f64 + 0.5) / h as f64) * 0.62;
            let dir = normalize3([
                fwd[0] + right[0] * u + up[0] * v,
                fwd[1] + right[1] * u + up[1] * v,
                fwd[2] + right[2] * u + up[2] * v,
            ]);
            // خلفية متدرجة
            let t_bg = py as f64 / h as f64;
            let mut col: Rgb = [
                (18.0 + 26.0 * t_bg) as u8,
                (24.0 + 30.0 * t_bg) as u8,
                (44.0 + 40.0 * t_bg) as u8,
            ];
            // قصّ بكرة محيطة لتسريع الأشعة التي لا تصيب شيئًا
            let oc = eye;
            let b = oc[0]*dir[0] + oc[1]*dir[1] + oc[2]*dir[2];
            let c0 = oc[0]*oc[0] + oc[1]*oc[1] + oc[2]*oc[2] - 8.5 * 8.5;
            let disc = b * b - c0;
            if disc >= 0.0 {
                let mut t = (-b - disc.sqrt()).max(0.0);
                let mut hit: Option<([f64; 3], Rgb)> = None;
                for _ in 0..110 {
                    let p = [eye[0] + dir[0]*t, eye[1] + dir[1]*t, eye[2] + dir[2]*t];
                    let (d, c) = scene_sdf(scene, p);
                    if d < 0.003 {
                        hit = Some((p, c));
                        break;
                    }
                    t += (d * 0.8).max(0.004);
                    if t > 40.0 { break; }
                }
                if let Some((p, base)) = hit {
                    let e = 0.01;
                    let grad = [
                        scene_sdf(scene, [p[0]+e, p[1], p[2]]).0
                            - scene_sdf(scene, [p[0]-e, p[1], p[2]]).0,
                        scene_sdf(scene, [p[0], p[1]+e, p[2]]).0
                            - scene_sdf(scene, [p[0], p[1]-e, p[2]]).0,
                        scene_sdf(scene, [p[0], p[1], p[2]+e]).0
                            - scene_sdf(scene, [p[0], p[1], p[2]-e]).0,
                    ];
                    let n = normalize3(grad);
                    let diffuse = (n[0]*light[0] + n[1]*light[1] + n[2]*light[2]).max(0.0);
                    let view = normalize3([eye[0]-p[0], eye[1]-p[1], eye[2]-p[2]]);
                    let half = normalize3([light[0]+view[0], light[1]+view[1], light[2]+view[2]]);
                    let spec = (n[0]*half[0] + n[1]*half[1] + n[2]*half[2])
                        .max(0.0).powf(48.0) * 0.55;
                    let shade = 0.28 + 0.85 * diffuse;
                    col = [
                        (base[0] as f64 * shade + 255.0 * spec).min(255.0) as u8,
                        (base[1] as f64 * shade + 255.0 * spec).min(255.0) as u8,
                        (base[2] as f64 * shade + 255.0 * spec).min(255.0) as u8,
                    ];
                }
            }
            cv.px[(oy + py) * cv.w + (ox + px)] = col;
        }
    }
}

fn render_scene(scene: &Scene) -> Canvas {
    // لوحة واحدة كاملة بالمنظور الفعّال (تلقائي أو يدوي من الواجهة)
    let mut cv = Canvas::new(1280, 760, [16, 20, 34]);
    if scene_effective_3d(scene) {
        render_3d(&mut cv, scene, 0, 0, 1280, 760);
    } else {
        render_2d(&mut cv, scene, 0, 0, 1280, 760);
    }
    cv
}

// ---------- توليد شيدر GPU من المشهد: WebGPU (WGSL) وWebGL2 (GLSL) ----------
// نفس المشهد الذي يرسمه محرك SDF البرمجي PNG، لكن يُترجم إلى شيدر فيعمل في
// المتصفح لحظيًا على GPU (Raymarching للمجسمات والأسطح، ومسافة بكسل
// للمنحنيات الضمنية/الصريحة) مع تدوير/تقريب تفاعلي وإعادة رسم عند تعديل الكود.
// الصفحة تختار تلقائيًا: WebGPU إن دعمه الجهاز، وإلا WebGL2، وإلا PNG احتياطي.
// المولّد واحد للغتين حتى لا يتباعد المشهد بين المحركين.

#[derive(Clone, Copy, PartialEq)]
enum ShaderLang { Glsl, Wgsl }

impl ShaderLang {
    /// منشئ متجه: vec3(...) في GLSL وvec3<f32>(...) في WGSL
    fn vec(self, n: usize, args: &str) -> String {
        match self {
            ShaderLang::Glsl => format!("vec{}({})", n, args),
            ShaderLang::Wgsl => format!("vec{}<f32>({})", n, args),
        }
    }
    /// إعلان متغير محلي: النوع نفسه في GLSL وlet/var في WGSL
    fn decl(self, ty: &str, mutable: bool) -> &'static str {
        match self {
            ShaderLang::Glsl => match ty {
                "float" => "float", "vec2" => "vec2", "vec3" => "vec3", _ => "vec4",
            },
            ShaderLang::Wgsl => if mutable { "var" } else { "let" },
        }
    }
    /// شرط ? قيمة_صح : قيمة_خطأ — select في WGSL ترتيبها معكوس
    fn pick(self, cond: &str, yes: &str, no: &str) -> String {
        match self {
            ShaderLang::Glsl => format!("{} ? {} : {}", cond, yes, no),
            ShaderLang::Wgsl => format!("select({}, {}, {})", no, yes, cond),
        }
    }
}

fn glsl_num(n: f64) -> String {
    if !n.is_finite() { return "0.0".into(); }
    let s = format!("{:.10}", n);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.contains('.') { s } else { format!("{}.0", s) }
}
fn shader_color(c: Rgb, lang: ShaderLang) -> String {
    lang.vec(3, &format!("{:.4},{:.4},{:.4}",
        c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0))
}

/// تعبير تبيان -> شيدر، حيث P = (س، ص، ع)؛ الثوابت من البيئة تُضمَّن قيمًا.
/// أسماء الدوال الرياضية واحدة في GLSL وWGSL، فالتعبير مشترك بينهما.
fn expr_shader(e: &Expr, env: &HashMap<String, Value>, lang: ShaderLang,
               sliders: &[SliderDef]) -> Result<String, String> {
    Ok(match e {
        Expr::Num(n) => glsl_num(*n),
        Expr::Bool(b) => if *b { "1.0".into() } else { "0.0".into() },
        Expr::Var(name) => match name.as_str() {
            "س" | "θ" => "P.x".into(),
            "ص" => "P.y".into(),
            "ع" => "P.z".into(),
            // «زمن» والمنزلقات قيم حية Uniform لا ثوابت مضمّنة
            "زمن" => match lang {
                ShaderLang::Glsl => "uTime".into(),
                ShaderLang::Wgsl => "u.time".into(),
            },
            _ => match sliders.iter().position(|sl| &sl.name == name) {
                Some(i) => match lang {
                    ShaderLang::Glsl => format!("uSliders[{}]", i),
                    ShaderLang::Wgsl => format!("u.sliders[{}][{}]", i / 4, i % 4),
                },
                None => match env.get(name) {
                Some(Value::Num(n)) => glsl_num(*n),
                _ => return Err(format!(
                    "لا يمكن رسم «{}» على GPU: ليس س/ص/ع ولا ثابتًا عدديًا", name)),
                },
            },
        },
        Expr::Unary(op, a) => match op.as_str() {
            "-" => format!("(-{})", expr_shader(a, env, lang, sliders)?),
            "ليس" => format!("(1.0 - step(0.5, {}))", expr_shader(a, env, lang, sliders)?),
            _ => return Err(format!("عامل أحادي لا يُرسم على GPU: {}", op)),
        },
        Expr::Binary(op, a, b) => {
            let (x, y) = (expr_shader(a, env, lang, sliders)?, expr_shader(b, env, lang, sliders)?);
            match op.as_str() {
                "+" => format!("({} + {})", x, y),
                "-" => format!("({} - {})", x, y),
                "×" => format!("({} * {})", x, y),
                "÷" => format!("({} / {})", x, y),
                "^" => format!("tpow({}, {})", x, y),
                "==" => format!("(1.0 - step(1e-6, abs({} - {})))", x, y),
                "≠" => format!("step(1e-6, abs({} - {}))", x, y),
                "<" => format!("step({}, {})", y, x),
                ">" => format!("step({}, {})", x, y),
                "≤" => format!("(1.0 - step({}, {}))", y, x),
                "≥" => format!("(1.0 - step({}, {}))", x, y),
                "و" => format!("min({}, {})", x, y),
                "او" => format!("max({}, {})", x, y),
                _ => return Err(format!("عامل لا يُرسم على GPU: {}", op)),
            }
        }
        Expr::Call(name, args) => {
            let f = match name.as_str() {
                "جا" | "sin" => "sin", "جتا" | "cos" => "cos", "ظا" | "tan" => "tan",
                "قوس_جا" => "asin", "قوس_جتا" => "acos", "قوس_ظا" => "atan",
                "جذر" | "sqrt" => "sqrt", "لو" | "log" => "log",
                "مطلق" | "abs" => "abs", "اس" | "exp" => "exp",
                _ => return Err(format!(
                    "الدالة «{}» لا تُرسم على GPU بعد (المدمجة فقط)", name)),
            };
            if args.len() != 1 {
                return Err(format!("«{}» تحتاج معاملًا واحدًا للرسم", name));
            }
            // حماية مجال التعريف من NaN الذي يفسد الشيدر كله
            let a = expr_shader(&args[0], env, lang, sliders)?;
            match f {
                "sqrt" => format!("sqrt(max({}, 0.0))", a),
                "log" => format!("log(max({}, 1e-12))", a),
                "asin" | "acos" => format!("{}(clamp({}, -1.0, 1.0))", f, a),
                _ => format!("{}({})", f, a),
            }
        }
        _ => return Err("تعبير لا يُرسم على GPU".into()),
    })
}

struct ShaderGen { funcs: Vec<String>, next: usize, lang: ShaderLang }
impl ShaderGen {
    fn solid(&mut self, s: &Solid, base: Rgb, sliders: &[SliderDef]) -> Result<String, String> {
        let lang = self.lang;
        let (v2, v3, v4) = (|a: &str| lang.vec(2, a), |a: &str| lang.vec(3, a), |a: &str| lang.vec(4, a));
        let (df, d2, d3, d4) = (lang.decl("float", false), lang.decl("vec2", false),
                                lang.decl("vec3", false), lang.decl("vec4", false));
        let col = shader_color(base, lang);
        let id = self.next; self.next += 1;
        let name = format!("sdf{}", id);
        // احجز المكان أولًا حتى تسبق دوال الأبناء في الترتيب النهائي
        self.funcs.push(String::new());
        let body = match s {
            Solid::Sphere(r) => format!(
                "return {};", v4(&format!("length(p) - {}, {}", r.shader(lang, sliders)?, col))),
            Solid::Cube(x, y, z) => format!(
                "{d3} d = abs(p) - {half}; \
                 return {ret};",
                half = v3(&format!("{}/2.0,{}/2.0,{}/2.0",
                    x.shader(lang, sliders)?, y.shader(lang, sliders)?, z.shader(lang, sliders)?)),
                ret = v4(&format!(
                    "length(max(d, {z3})) + min(max(d.x, max(d.y, d.z)), 0.0), {col}",
                    z3 = v3("0.0")))),
            Solid::Cylinder(r, h) => format!(
                "{d2} d = {dd}; \
                 return {ret};",
                dd = v2(&format!("length(p.xy) - {}, abs(p.z) - {}/2.0",
                    r.shader(lang, sliders)?, h.shader(lang, sliders)?)),
                ret = v4(&format!(
                    "length(max(d, {z2})) + min(max(d.x, d.y), 0.0), {col}", z2 = v2("0.0")))),
            Solid::Cone(r, h) => {
                let (rs, hs) = (r.shader(lang, sliders)?, h.shader(lang, sliders)?);
                format!(
                "{df} q = length(p.xy); {df} t = clamp((p.z + {hs}/2.0) / {hs}, 0.0, 1.0); \
                 {df} side = (q - {rs} * (1.0 - t)) * ({hs} / sqrt({hs}*{hs} + {rs}*{rs})); \
                 {df} d = max(side, max(p.z - {hs}/2.0, -{hs}/2.0 - p.z)); \
                 return {ret};",
                ret = v4(&format!("d, {}", col)))
            }
            Solid::Torus(big, small) => format!(
                "{d2} q = {qq}; \
                 return {ret};",
                qq = v2(&format!("length(p.xy) - {}, p.z", big.shader(lang, sliders)?)),
                ret = v4(&format!("length(q) - {}, {}", small.shader(lang, sliders)?, col))),
            Solid::Translate(child, t) => {
                let c = self.solid(child, base, sliders)?;
                format!("return {}(p - {});", c,
                    v3(&format!("{},{},{}", t[0].shader(lang, sliders)?,
                        t[1].shader(lang, sliders)?, t[2].shader(lang, sliders)?)))
            }
            Solid::Rotate(child, axis, angle) => {
                let c = self.solid(child, base, sliders)?;
                let a = angle.shader(lang, sliders)?;
                let (co, si) = (format!("cos({})", a), format!("sin({})", a));
                let q = match axis {
                    0 => format!("p.x, {co}*p.y + {si}*p.z, -{si}*p.y + {co}*p.z"),
                    1 => format!("{co}*p.x - {si}*p.z, p.y, {si}*p.x + {co}*p.z"),
                    _ => format!("{co}*p.x + {si}*p.y, -{si}*p.x + {co}*p.y, p.z"),
                };
                format!("return {}({});", c, v3(&q))
            }
            Solid::Scale(child, f) => {
                let c = self.solid(child, base, sliders)?;
                let fs = f.shader(lang, sliders)?;
                format!("{d4} r = {}(p / {}); return {};",
                    c, fs, v4(&format!("r.x * abs({}), r.yzw", fs)))
            }
            Solid::Colored(child, rgb) => {
                let c = self.solid(child, *rgb, sliders)?;
                format!("{d4} r = {}(p); return {};",
                    c, v4(&format!("r.x, {}", shader_color(*rgb, lang))))
            }
            Solid::Boolean(op, a, b) => {
                let (ca, cb) = (self.solid(a, base, sliders)?, self.solid(b, base, sliders)?);
                let head = format!("{d4} A = {ca}(p); {d4} B = {cb}(p); return ");
                match op.as_str() {
                    "اتحاد" => format!("{}{};", head, lang.pick("A.x < B.x", "A", "B")),
                    "تقاطع" => format!("{}{};", head, lang.pick("A.x > B.x", "A", "B")),
                    _ => format!("{}{};", head, lang.pick("-B.x > A.x",
                        &v4("-B.x, B.yzw"), &v4("A.x, A.yzw"))),
                }
            }
        };
        self.funcs[id] = match lang {
            ShaderLang::Glsl => format!("vec4 {}(vec3 p) {{ {} }}", name, body),
            ShaderLang::Wgsl => format!("fn {}(p: vec3<f32>) -> vec4<f32> {{ {} }}", name, body),
        };
        Ok(name)
    }
}

/// شيدر كامل للمشهد بلغة المحرك المطلوب. لوحة واحدة كاملة: uView/u.view
/// يختار منظور 2D المسطّح (تحريك/تقريب) أو 3D المداري، والواجهة تحدده
/// تلقائيًا من scene_view أو يدويًا من زر [تلقائي|2D|3D].
fn scene_shader(scene: &Scene, lang: ShaderLang) -> Result<String, String> {
    scene_shader_view(scene, lang, scene_is_3d(scene))
}

/// شيدر لمنظور واحد فعّال: الدالة غير المستعملة تُستبدل بجسم فارغ، فلا يدفع
/// جهاز ضعيف (أو SwiftShader) كلفة Raymarching في منظور 2D ولا العكس.
fn scene_shader_view(scene: &Scene, lang: ShaderLang, view3d: bool)
    -> Result<String, String> {
    let mut gen = ShaderGen { funcs: Vec::new(), next: 0, lang };
    let (v3, v4) = (|a: &str| lang.vec(3, a), |a: &str| lang.vec(4, a));
    let df = lang.decl("float", false);
    let mut sdf_terms: Vec<String> = Vec::new();
    let mut curve_lines: Vec<String> = Vec::new();
    let mut curve_funcs: Vec<String> = Vec::new();
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Solid(solid, color) => {
                let f = gen.solid(solid, *color, &scene.sliders)?;
                sdf_terms.push(format!("best = nearer(best, {}(P));", f));
            }
            Drawn::Surface { expr, env, color, gradient } => {
                let e = expr_shader(expr, env, lang, &scene.sliders)?;
                let col = if *gradient {
                    "heightColor(f)".to_string()
                } else {
                    shader_color(*color, lang)
                };
                sdf_terms.push(format!(
                    "{{ {df} f = {e}; {df} edge = max(abs(P.x) - 3.2, abs(P.y) - 3.2); \
                     {df} d = max(abs(P.z - f) * 0.65 - 0.035, edge); \
                     if (abs(P.x) < 4.2 && abs(P.y) < 4.2) {{ \
                     best = nearer(best, {ret}); }} }}",
                    ret = v4(&format!("d, {}", col))));
            }
            Drawn::Implicit3D { expr, env, color } => {
                let e = expr_shader(expr, env, lang, &scene.sliders)?;
                sdf_terms.push(format!(
                    "{{ {df} f = {e}; best = nearer(best, {ret}); }}",
                    ret = v4(&format!("abs(f) * 0.15 - 0.02, {}", shader_color(*color, lang)))));
            }
            Drawn::Curve2D { .. } | Drawn::Implicit2D { .. } | Drawn::Polar { .. } => {
                // جسم دالة المنحنى f(q): صفرها هو المنحنى نفسه
                let (body, color) = match drawn {
                    Drawn::Curve2D { expr, env, color } => (format!(
                        "{d3} P = {p}; return q.y - ({e});",
                        d3 = lang.decl("vec3", false), p = v3("q, 0.0"),
                        e = expr_shader(expr, env, lang, &scene.sliders)?), *color),
                    Drawn::Implicit2D { expr, env, color } => (format!(
                        "{d3} P = {p}; return {e};",
                        d3 = lang.decl("vec3", false), p = v3("q, 0.0"),
                        e = expr_shader(expr, env, lang, &scene.sliders)?), *color),
                    Drawn::Polar { expr, env, color } => {
                        let e = expr_shader(expr, env, lang, &scene.sliders)?;
                        let atan = match lang {
                            ShaderLang::Glsl => "atan", ShaderLang::Wgsl => "atan2" };
                        (format!(
                            "{df} th = {atan}(q.y, q.x); {df} rr = length(q); \
                             {d3m} P = {p1}; {df} f1 = rr - ({e}); \
                             P = {p2}; {df} f2 = rr - ({e}); \
                             return {pick};",
                            d3m = lang.decl("vec3", true),
                            p1 = v3("th, 0.0, 0.0"), p2 = v3("th + 6.28318530718, 0.0, 0.0"),
                            pick = lang.pick("abs(f1) < abs(f2)", "f1", "f2")), *color)
                    }
                    _ => unreachable!(),
                };
                let c = shader_color(color, lang);
                // دالة منحنى واحدة للغتين: تُستعمل في لوحة 2D، وكأنبوب
                // على مستوي ع=0 في 3D حتى لا تختفي المنحنيات في مشهد مختلط
                let name = format!("curve{}", curve_funcs.len());
                curve_funcs.push(match lang {
                    ShaderLang::Glsl => format!("float {}(vec2 q) {{ {} }}", name, body),
                    ShaderLang::Wgsl => format!("fn {}(q: vec2<f32>) -> f32 {{ {} }}", name, body),
                });
                match lang {
                    ShaderLang::Glsl => {
                        curve_lines.push(format!(
                            "{{ float f = {name}(q); col = blendCurve(col, f, {c}); }}"));
                        sdf_terms.push(format!(
                            "{{ vec2 q2 = P.xy; float f = {name}(q2); \
                             float e = 0.01; \
                             vec2 g = vec2({name}(q2 + vec2(e, 0.0)) - f, \
                                            {name}(q2 + vec2(0.0, e)) - f) / e; \
                             float d2 = abs(f) / max(length(g), 0.001); \
                             float d = sqrt(d2 * d2 + P.z * P.z) - 0.045; \
                             best = nearer(best, vec4(d, {c})); }}"));
                    }
                    ShaderLang::Wgsl => {
                        curve_lines.push(format!(
                            "{{ let f = {name}(q); \
                             let g = vec2<f32>({name}(q + vec2<f32>(dq, 0.0)) - f, \
                                                {name}(q + vec2<f32>(0.0, dq)) - f); \
                             col = blendCurve(col, f, length(g), {c}); }}"));
                        sdf_terms.push(format!(
                            "{{ let q2 = P.xy; let f = {name}(q2); \
                             let e = 0.01; \
                             let g = vec2<f32>({name}(q2 + vec2<f32>(e, 0.0)) - f, \
                                                {name}(q2 + vec2<f32>(0.0, e)) - f) / e; \
                             let d2 = abs(f) / max(length(g), 0.001); \
                             let d = sqrt(d2 * d2 + P.z * P.z) - 0.045; \
                             best = nearer(best, vec4<f32>(d, {c})); }}"));
                    }
                }
            }
        }
    }
    // الأبناء أرقامهم أعلى من الآباء، والعكس يضمن تعريفهم قبل الاستعمال في GLSL
    let funcs = gen.funcs.iter().rev().cloned().collect::<Vec<_>>().join("\n");
    let sdf_terms = sdf_terms.join("\n    ");
    let curve_lines = curve_lines.join("\n    ");
    let curve_funcs = curve_funcs.join("\n");
    // محاور س/ص/ع وشبكة أرضية داخل SDF نفسه (تُحجب بالمجسمات طبيعيًا)،
    // تُطفأ بـ uAxes/u.axes من زر الواجهة
    let axes_glsl = r#"
    if (uAxes > 0.5) {
        best = nearer(best, vec4(length(P - vec3(clamp(P.x, 0.0, 5.0), 0.0, 0.0)) - 0.035, vec3(0.90, 0.20, 0.20)));
        best = nearer(best, vec4(length(P - vec3(0.0, clamp(P.y, 0.0, 5.0), 0.0)) - 0.035, vec3(0.20, 0.80, 0.30)));
        best = nearer(best, vec4(length(P - vec3(0.0, 0.0, clamp(P.z, 0.0, 5.0))) - 0.035, vec3(0.20, 0.40, 1.00)));
        float gd = max(abs(P.z + 3.4) - 0.02, max(abs(P.x) - 5.0, abs(P.y) - 5.0));
        vec2 gf = abs(fract(P.xy + 0.5) - 0.5);
        float gline = 1.0 - smoothstep(0.0, 0.035, min(gf.x, gf.y));
        vec3 gcol = mix(vec3(0.10, 0.13, 0.22), vec3(0.35, 0.45, 0.65), gline * 0.85);
        best = nearer(best, vec4(gd, gcol));
    }"#;
    let axes_wgsl = r#"
    if (u.axes > 0.5) {
        best = nearer(best, vec4<f32>(length(P - vec3<f32>(clamp(P.x, 0.0, 5.0), 0.0, 0.0)) - 0.035, vec3<f32>(0.90, 0.20, 0.20)));
        best = nearer(best, vec4<f32>(length(P - vec3<f32>(0.0, clamp(P.y, 0.0, 5.0), 0.0)) - 0.035, vec3<f32>(0.20, 0.80, 0.30)));
        best = nearer(best, vec4<f32>(length(P - vec3<f32>(0.0, 0.0, clamp(P.z, 0.0, 5.0))) - 0.035, vec3<f32>(0.20, 0.40, 1.00)));
        let gd = max(abs(P.z + 3.4) - 0.02, max(abs(P.x) - 5.0, abs(P.y) - 5.0));
        let gf = abs(fract(P.xy + vec2<f32>(0.5)) - vec2<f32>(0.5));
        let gline = 1.0 - smoothstep(0.0, 0.035, min(gf.x, gf.y));
        let gcol = mix(vec3<f32>(0.10, 0.13, 0.22), vec3<f32>(0.35, 0.45, 0.65), gline * 0.85);
        best = nearer(best, vec4<f32>(gd, gcol));
    }"#;
    let shader = match lang {
        ShaderLang::Glsl => format!(r#"#version 300 es
precision highp float;
out vec4 fragColor;
uniform vec2 uRes;
uniform float uTime;
uniform float uYaw;
uniform float uPitch;
uniform float uDist;
uniform float uView;
uniform float uAxes;
uniform vec2 uPan;
uniform float uScale;
uniform float uLight;
uniform float uSliders[8];

float tpow(float a, float b) {{
    if (a < 0.0 && abs(b - round(b)) < 0.001)
        return (mod(round(b), 2.0) == 1.0 ? -1.0 : 1.0) * pow(-a, b);
    return pow(max(a, 0.0), b);
}}
vec4 nearer(vec4 a, vec4 b) {{ return b.x < a.x ? b : a; }}
vec3 heightColor(float f) {{
    float t = clamp((f + 2.0) / 4.0, 0.0, 1.0);
    vec3 c = mix(vec3(0.10, 0.20, 0.80), vec3(0.00, 0.80, 0.90), smoothstep(0.0, 0.35, t));
    c = mix(c, vec3(0.10, 0.80, 0.30), smoothstep(0.35, 0.60, t));
    c = mix(c, vec3(1.00, 0.85, 0.10), smoothstep(0.60, 0.85, t));
    c = mix(c, vec3(0.90, 0.15, 0.10), smoothstep(0.85, 1.0, t));
    return c;
}}
{funcs}
{curve_funcs}
vec4 sceneSDF(vec3 P) {{
    vec4 best = vec4(1e9, vec3(0.8));
    {sdf_terms}
    {axes_glsl}
    return best;
}}
vec3 sceneNormal(vec3 p) {{
    float e = 0.002;
    vec2 k = vec2(1.0, -1.0);
    return normalize(k.xyy * sceneSDF(p + k.xyy * e).x +
                     k.yyx * sceneSDF(p + k.yyx * e).x +
                     k.yxy * sceneSDF(p + k.yxy * e).x +
                     k.xxx * sceneSDF(p + k.xxx * e).x);
}}
vec3 blendCurve(vec3 col, float f, vec3 c) {{
    float px = abs(f) / max(fwidth(f), 1e-9);
    float a = 1.0 - smoothstep(1.1, 2.2, px);
    return mix(col, c, a);
}}
vec3 render2D(vec2 frag, vec2 panelSize) {{
    // منظور مسطّح: تحريك uPan وتقريب uScale (وحدات رياضية عبر اللوحة)، بلا دوران
    vec2 q = (frag - panelSize * 0.5) / min(panelSize.x, panelSize.y) * uScale + uPan;
    vec3 col = mix(vec3(0.063, 0.078, 0.137), vec3(0.980, 0.980, 0.969), uLight);
    if (uAxes > 0.5) {{
        vec2 g = abs(fract(q) - 0.5) / fwidth(q);
        float grid = 1.0 - min(min(g.x, g.y), 1.0);
        vec3 gridCol = mix(vec3(0.16, 0.20, 0.34), vec3(0.882, 0.894, 0.910), uLight);
        col = mix(col, gridCol, grid * 0.9);
        vec2 g5 = abs(fract(q / 5.0) - 0.5) / (fwidth(q) / 5.0);
        float grid5 = 1.0 - min(min(g5.x, g5.y), 1.0);
        col = mix(col, gridCol * 0.75, grid5 * 0.7);
        vec2 ax = abs(q) / fwidth(q);
        float axis = 1.0 - min(min(ax.x, ax.y), 1.0);
        col = mix(col, mix(vec3(0.75), vec3(0.30), uLight), axis);
    }}
    {curve_lines}
    return col;
}}
vec3 render3D(vec2 frag, vec2 panelSize) {{
    vec2 uv = (2.0 * frag - panelSize) / panelSize.y;
    float tbg = frag.y / panelSize.y;
    vec3 col = mix(mix(vec3(0.043, 0.059, 0.102), vec3(0.110, 0.145, 0.255), tbg),
                   mix(vec3(0.86, 0.90, 0.97), vec3(0.97, 0.98, 1.00), tbg), uLight);
    vec3 target = vec3(0.0, 0.0, 0.3);
    vec3 eye = target + uDist * vec3(sin(uYaw) * cos(uPitch),
                                      -cos(uYaw) * cos(uPitch), sin(uPitch));
    vec3 fwd = normalize(target - eye);
    vec3 right = normalize(cross(fwd, vec3(0.0, 0.0, 1.0)));
    vec3 up = cross(right, fwd);
    vec3 dir = normalize(fwd + right * uv.x * 0.62 + up * uv.y * 0.62);
    float b = dot(eye, dir);
    float c0 = dot(eye, eye) - 72.25;
    float disc = b * b - c0;
    if (disc >= 0.0) {{
        float t = max(-b - sqrt(disc), 0.0);
        vec4 hit = vec4(1e9, vec3(0.8));
        vec3 p = eye;
        for (int i = 0; i < 160; i++) {{
            p = eye + dir * t;
            hit = sceneSDF(p);
            if (hit.x < 0.0025 || t > 45.0) break;
            t += max(hit.x * 0.85, 0.004);
        }}
        if (hit.x < 0.01 && t <= 45.0) {{
            vec3 n = sceneNormal(p);
            vec3 light = normalize(vec3(0.6, -0.4, 0.9));
            vec3 view = normalize(eye - p);
            float diffuse = max(dot(n, light), 0.0);
            vec3 halfv = normalize(light + view);
            float spec = pow(max(dot(n, halfv), 0.0), 48.0) * 0.55;
            float fres = pow(1.0 - max(dot(n, view), 0.0), 3.0) * 0.18;
            float shade = 0.28 + 0.85 * diffuse;
            col = hit.yzw * shade + vec3(spec + fres);
        }}
    }}
    return col;
}}
void main() {{
    // لوحة واحدة كاملة: uView=0 منظور 2D مسطّح، 1 منظور 3D مداري
    vec3 col = uView < 0.5 ? render2D(gl_FragCoord.xy, uRes)
                           : render3D(gl_FragCoord.xy, uRes);
    fragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}}
"#),
        ShaderLang::Wgsl => format!(r#"// تبيان — شيدر WebGPU (WGSL) مولّد من نفس مشهد GLSL
struct Uniforms {{
    res: vec2<f32>, time: f32, yaw: f32, pitch: f32, dist: f32, view: f32, axes: f32,
    sliders: array<vec4<f32>, 2>,
    pan: vec2<f32>, scale: f32, light: f32,
}}
@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(pos[i], 0.0, 1.0);
}}

fn tpow(a: f32, b: f32) -> f32 {{
    if (a < 0.0 && abs(b - round(b)) < 0.001) {{
        let s = select(1.0, -1.0, (abs(round(b)) % 2.0) == 1.0);
        return s * pow(-a, b);
    }}
    return pow(max(a, 0.0), b);
}}
fn nearer(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {{
    return select(a, b, b.x < a.x);
}}
fn heightColor(f: f32) -> vec3<f32> {{
    let t = clamp((f + 2.0) / 4.0, 0.0, 1.0);
    var c = mix(vec3<f32>(0.10, 0.20, 0.80), vec3<f32>(0.00, 0.80, 0.90), smoothstep(0.0, 0.35, t));
    c = mix(c, vec3<f32>(0.10, 0.80, 0.30), smoothstep(0.35, 0.60, t));
    c = mix(c, vec3<f32>(1.00, 0.85, 0.10), smoothstep(0.60, 0.85, t));
    c = mix(c, vec3<f32>(0.90, 0.15, 0.10), smoothstep(0.85, 1.0, t));
    return c;
}}
{funcs}
{curve_funcs}
fn sceneSDF(P: vec3<f32>) -> vec4<f32> {{
    var best = vec4<f32>(1e9, vec3<f32>(0.8));
    {sdf_terms}
    {axes_wgsl}
    return best;
}}
fn sceneNormal(p: vec3<f32>) -> vec3<f32> {{
    let e = 0.002;
    let k = vec2<f32>(1.0, -1.0);
    return normalize(k.xyy * sceneSDF(p + k.xyy * e).x +
                     k.yyx * sceneSDF(p + k.yyx * e).x +
                     k.yxy * sceneSDF(p + k.yxy * e).x +
                     k.xxx * sceneSDF(p + k.xxx * e).x);
}}
fn blendCurve(col: vec3<f32>, f: f32, fw: f32, c: vec3<f32>) -> vec3<f32> {{
    let px = abs(f) / max(fw, 1e-9);
    let a = 1.0 - smoothstep(1.1, 2.2, px);
    return mix(col, c, a);
}}
fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> {{
    let q = (frag - panelSize * 0.5) / min(panelSize.x, panelSize.y) * u.scale + u.pan;
    let dq = u.scale / min(panelSize.x, panelSize.y);   // وحدات q لكل بكسل
    var col = mix(vec3<f32>(0.063, 0.078, 0.137), vec3<f32>(0.980, 0.980, 0.969), u.light);
    if (u.axes > 0.5) {{
        let g = abs(fract(q) - 0.5) / dq;
        let grid = 1.0 - min(min(g.x, g.y), 1.0);
        let gridCol = mix(vec3<f32>(0.16, 0.20, 0.34), vec3<f32>(0.882, 0.894, 0.910), u.light);
        col = mix(col, gridCol, grid * 0.9);
        let g5 = abs(fract(q / 5.0) - 0.5) / (dq / 5.0);
        let grid5 = 1.0 - min(min(g5.x, g5.y), 1.0);
        col = mix(col, gridCol * 0.75, grid5 * 0.7);
        let ax = abs(q) / dq;
        let axis = 1.0 - min(min(ax.x, ax.y), 1.0);
        col = mix(col, mix(vec3<f32>(0.75), vec3<f32>(0.30), u.light), axis);
    }}
    {curve_lines}
    return col;
}}
fn render3D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> {{
    let uv = (2.0 * frag - panelSize) / panelSize.y;
    let tbg = frag.y / panelSize.y;
    var col = mix(mix(vec3<f32>(0.043, 0.059, 0.102), vec3<f32>(0.110, 0.145, 0.255), tbg),
                  mix(vec3<f32>(0.86, 0.90, 0.97), vec3<f32>(0.97, 0.98, 1.00), tbg), u.light);
    let tgt = vec3<f32>(0.0, 0.0, 0.3);
    let eye = tgt + u.dist * vec3<f32>(sin(u.yaw) * cos(u.pitch),
                                           -cos(u.yaw) * cos(u.pitch), sin(u.pitch));
    let fwd = normalize(tgt - eye);
    let right = normalize(cross(fwd, vec3<f32>(0.0, 0.0, 1.0)));
    let up = cross(right, fwd);
    let dir = normalize(fwd + right * uv.x * 0.62 + up * uv.y * 0.62);
    let b = dot(eye, dir);
    let c0 = dot(eye, eye) - 72.25;
    let disc = b * b - c0;
    if (disc >= 0.0) {{
        var t = max(-b - sqrt(disc), 0.0);
        var hit = vec4<f32>(1e9, vec3<f32>(0.8));
        var p = eye;
        for (var i = 0; i < 160; i++) {{
            p = eye + dir * t;
            hit = sceneSDF(p);
            if (hit.x < 0.0025 || t > 45.0) {{ break; }}
            t += max(hit.x * 0.85, 0.004);
        }}
        if (hit.x < 0.01 && t <= 45.0) {{
            let n = sceneNormal(p);
            let light = normalize(vec3<f32>(0.6, -0.4, 0.9));
            let viewDir = normalize(eye - p);
            let diffuse = max(dot(n, light), 0.0);
            let halfv = normalize(light + viewDir);
            let spec = pow(max(dot(n, halfv), 0.0), 48.0) * 0.55;
            let fres = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.18;
            let shade = 0.28 + 0.85 * diffuse;
            col = hit.yzw * shade + vec3<f32>(spec + fres);
        }}
    }}
    return col;
}}
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {{
    // موضع WebGPU أصله أعلى اليسار (y لأسفل)، عكس WebGL — نقلبه
    // حتى يطابق مشهد WebGL2 تمامًا (المحاور والكاميرا والتدرج).
    let frag = vec2<f32>(pos.x, u.res.y - pos.y);
    var col: vec3<f32>;
    if (u.view > 0.5) {{ col = render3D(frag, u.res); }}
    else {{ col = render2D(frag, u.res); }}
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}}
"#),
    };
    Ok(if view3d {
        match lang {
            ShaderLang::Glsl => stub_render_fn(shader, "vec3 render2D", "vec3 render3D",
                "vec3 render2D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"),
            ShaderLang::Wgsl => stub_render_fn(shader, "fn render2D", "fn render3D",
                "fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"),
        }
    } else {
        match lang {
            ShaderLang::Glsl => stub_render_fn(shader, "vec3 render3D", "void main",
                "vec3 render3D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"),
            ShaderLang::Wgsl => stub_render_fn(shader, "fn render3D", "@fragment",
                "fn render3D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"),
        }
    })
}

/// Fragment Shader لـ WebGL2 (GLSL ES 3.0) بالمنظور التلقائي
fn scene_glsl(scene: &Scene) -> Result<String, String> {
    scene_shader(scene, ShaderLang::Glsl)
}

/// شيدر WebGPU كامل (WGSL: vertex + fragment) لنفس المشهد بالمنظور التلقائي
fn scene_wgsl(scene: &Scene) -> Result<String, String> {
    scene_shader(scene, ShaderLang::Wgsl)
}

/// استبدال جسم دالة عرض غير مستعملة بجسم فارغ داخل الشيدر المولّد.
fn stub_render_fn(shader: String, start: &str, end: &str, stub: &str) -> String {
    match (shader.find(start), shader.find(end)) {
        (Some(a), Some(b)) if a < b =>
            format!("{}{}\n{}", &shader[..a], stub, &shader[b..]),
        _ => shader,
    }
}

// ---------- PNG (std فقط: zlib بكتل مخزنة) ----------
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}
fn png_chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    let mut crc_data = name.to_vec();
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}
fn png_bytes(cv: &Canvas) -> Vec<u8> {
    let mut raw = Vec::with_capacity(cv.h * (1 + cv.w * 3));
    for y in 0..cv.h {
        raw.push(0u8);
        for x in 0..cv.w {
            raw.extend_from_slice(&cv.px[y * cv.w + x]);
        }
    }
    let mut zlib = vec![0x78u8, 0x01];
    for (i, chunk) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        zlib.push(if last { 1 } else { 0 });
        zlib.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(chunk.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(cv.w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(cv.h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", &zlib);
    png_chunk(&mut png, b"IEND", &[]);
    png
}
fn write_png(cv: &Canvas, path: &str) -> Result<(), String> {
    fs::write(path, png_bytes(cv)).map_err(|e| format!("تعذّرت كتابة {}: {}", path, e))
}

// ============================== التشغيل ==============================

fn run_source(src: &str) -> Result<Interp, String> {
    run_source_params(src, &HashMap::new())
}

/// تشغيل بقيم خارجية من الواجهة: منزلقات وزمن لقطة PNG ومحاور (@axes=0/1).
fn run_source_params(src: &str, overrides: &HashMap<String, f64>) -> Result<Interp, String> {
    let toks = lex(src)?;
    let mut parser = Parser { toks, pos: 0 };
    let stmts = parser.parse_program()?;
    let mut interp = Interp::new();
    interp.overrides = overrides.clone();
    if let Some(t) = overrides.get("زمن") {
        interp.vars.insert("زمن".to_string(), Value::Num(*t));
    }
    if let Some(a) = overrides.get("@axes") {
        interp.scene.show_axes = *a > 0.5;
    }
    if let Some(v) = overrides.get("@view") {
        // 0 = 2D يدوي، 1 = 3D يدوي، سالب = تلقائي
        if *v >= 0.0 { interp.scene.view_override = Some(*v > 0.5); }
    }
    interp.run(&stmts)?;
    Ok(interp)
}

/// صيغة القيم الخارجية من JS: سطر لكل قيمة «الاسم=القيمة».
fn parse_params(text: &str) -> HashMap<String, f64> {
    let mut out = HashMap::new();
    for line in text.lines() {
        if let Some((name, value)) = line.split_once('=') {
            if let Ok(v) = value.trim().parse::<f64>() {
                out.insert(normalize(name.trim()), v);
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("تبيان — الاستعمال: tibyan <ملف.tbn> [صورة.png]");
        exit(2);
    }
    let path = &args[1];
    if !path.ends_with(".tbn") {
        eprintln!("تحذير: امتداد ملفات تبيان هو .tbn");
    }
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("تعذّرت قراءة {}: {}", path, e);
            exit(1);
        }
    };
    match run_source(&src) {
        Ok(interp) => {
            for line in &interp.output {
                println!("{}", line);
            }
            println!("رُسم {} عنصرًا", interp.scene.drawn.len());
            if let Some(out) = args.get(2) {
                let cv = render_scene(&interp.scene);
                match write_png(&cv, out) {
                    Ok(()) => println!("حُفظت الصورة: {}", out),
                    Err(e) => {
                        eprintln!("{}", e);
                        exit(1);
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("{}", e);
            exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval_src(src: &str) -> Interp {
        run_source(src).expect("يجب أن يعمل")
    }

    #[test]
    fn arabic_digits_and_implicit_mul() {
        let it = eval_src("اطبع ٢ × ٣ + ٤\nاطبع ٣(٢ + ١)\n");
        assert_eq!(it.output, vec!["10", "9"]);
    }

    #[test]
    fn indentation_if_for_function() {
        let it = eval_src(
            "دالة مربع(س):\n    ارجع س²\nمجموع = ٠\nلكل ن في ١..٤:\n    مجموع += مربع(ن)\nإذا مجموع > ٢٠:\n    اطبع مجموع\nوإلا:\n    اطبع ٠\n");
        assert_eq!(it.output, vec!["30"]);
    }

    #[test]
    fn math_function_and_trig_names() {
        let it = eval_src("د(س) = س² - ٣س + ٢\nاطبع د(٣)\nاطبع جا(٠)\n");
        assert_eq!(it.output, vec!["2", "0"]);
    }

    #[test]
    fn draw_equations_and_solid() {
        let it = eval_src(
            "ارسم ص = س² بلون أزرق\nارسم س² + ص² = ٢٥\nارسم ع = جا(س) × جتا(ص)\nجسم = مكعب(٤) طرح كرة(٢)\nارسم جسم.دوّر(ع، ٣٠ درجة).لوّن(ذهبي)\n");
        assert_eq!(it.scene.drawn.len(), 4);
    }

    #[test]
    fn equals_is_assignment_only() {
        // إسناد بـ= يعمل، والمقارنة بـ== أو «يساوي»
        let it = eval_src("س = ٥\nإذا س == ٥:\n    اطبع ١\nإذا س يساوي ٥:\n    اطبع ٢\n");
        assert_eq!(it.output, vec!["1", "2"]);
        // معادلة عارية بلا ارسم/معادلة: خطأ مفسِّر لا صمت
        let err = run_source("س² + ص² = ٢٥\n").err().unwrap();
        assert!(err.contains("ارسم"), "{}", err);
        // = في شرط: خطأ يوجّه إلى ==
        let err = run_source("س = ٥\nإذا س = ٥:\n    اطبع س\n").err().unwrap();
        assert!(err.contains("=="), "{}", err);
    }

    #[test]
    fn equation_prefixed_forms() {
        // ارسم معادلة / معادلة وحدها / معادلة قيمة تُخزَّن ثم تُرسم
        let it = eval_src(
            "ارسم معادلة ص = س²\nمعادلة س² + ص² = ٢٥\nدائرة = معادلة س² + ص² = ٩\nارسم دائرة بلون أحمر\n");
        assert_eq!(it.scene.drawn.len(), 3);
    }

    #[test]
    fn implicit_mul_lexer_rule() {
        // ٢س تُفكَّك رقمًا واسمًا، وس١ اسم واحد، و٢س١ = ٢ × س١
        let toks = lex("٢س").unwrap();
        assert!(matches!(toks[0].tok, Tok::Num(n) if n == 2.0));
        assert!(matches!(&toks[1].tok, Tok::Ident(n) if n == "س"));
        let toks = lex("س١").unwrap();
        assert!(matches!(&toks[0].tok, Tok::Ident(n) if n == "س١"));
        let it = eval_src("س١ = ٣\nنصف_القطر = ٤\nاطبع ٢س١\nاطبع ٢نصف_القطر\n");
        assert_eq!(it.output, vec!["6", "8"]);
    }

    #[test]
    fn implicit_mul_binds_tighter_than_division() {
        // ١÷٢س = ١÷(٢س) لا (١÷٢)×س
        let it = eval_src("س = ٢\nاطبع ١÷٢س\nاطبع ٢س÷٢\n");
        assert_eq!(it.output, vec!["0.25", "2"]);
    }


    #[test]
    fn webgl_shader_generated_from_scene() {
        let it = eval_src(
            "ارسم ص = س² بلون أزرق\nارسم س² + ص² = ٢٥\nارسم ع = جا(س) × جتا(ص)\nجسم = مكعب(٤) طرح كرة(٢٫٦)\nارسم جسم.دوّر(ع، ٣٠ درجة).لوّن(ذهبي)\n");
        let sh = scene_glsl(&it.scene).expect("شيدر");
        assert!(sh.starts_with("#version 300 es"));
        assert!(sh.contains("sceneSDF") && sh.contains("render2D") && sh.contains("render3D"));
        assert!(sh.contains("sin(P.x)") && sh.contains("cos(P.y)"));
        assert!(sh.contains("tpow(P.x, 2.0)"));
        // دالة غير مدمجة في معادلة: خطأ واضح لا شيدر مكسور
        let it2 = eval_src("ارسم ص = دالة_مجهولة(س)\n");
        assert!(scene_glsl(&it2.scene).is_err());
    }

    #[test]
    fn webgpu_wgsl_shader_generated_from_same_scene() {
        // نفس مشهد WebGL2 لكن WGSL لـ WebGPU: اختيار تلقائي في الصفحة
        let it = eval_src(
            "ارسم ص = س² بلون أزرق\nارسم س² + ص² = ٢٥\nارسم ع = جا(س) × جتا(ص)\nارسم ر = ٢ + جا(٥θ)\nجسم = مكعب(٤) طرح كرة(٢٫٦)\nارسم جسم.دوّر(ع، ٣٠ درجة).لوّن(ذهبي)\n");
        let sh = scene_wgsl(&it.scene).expect("شيدر WGSL");
        assert!(sh.contains("@vertex") && sh.contains("@fragment"));
        assert!(sh.contains("@group(0) @binding(0) var<uniform> u: Uniforms;"));
        assert!(sh.contains("fn sceneSDF") && sh.contains("fn render2D") && sh.contains("fn render3D"));
        assert!(sh.contains("sin(P.x)") && sh.contains("cos(P.y)"));
        assert!(sh.contains("tpow(P.x, 2.0)"));
        assert!(sh.contains("atan2(q.y, q.x)"));      // قطبية: atan2 في WGSL
        assert!(sh.contains("select("));              // لا عامل ثلاثي في WGSL
        assert!(!sh.contains("gl_FragCoord") && !sh.contains("#version"));
        assert!(!sh.contains("vec3(") && !sh.contains("vec4(")); // vecN<f32> فقط
        assert!(!sh.contains("fwidth")); // ممنوع خارج التدفق الموحّد في WGSL
        // دالة غير مدمجة: نفس خطأ GLSL الواضح، فتسقط الصفحة لـ PNG
        let it2 = eval_src("ارسم ص = دالة_مجهولة(س)\n");
        assert!(scene_wgsl(&it2.scene).is_err());
    }


    #[test]
    fn slider_statement_and_live_uniform() {
        // منزلق أ في [-٥، ٥] = ١ خطوة ٠٫١ — تعريف وقيمة وUniform حي في الشيدرين
        let it = eval_src("منزلق أ في [-٥، ٥] = ١ خطوة ٠٫١\nارسم ص = أ × س\nاطبع أ\n");
        assert_eq!(it.output, vec!["1"]);
        assert_eq!(it.scene.sliders.len(), 1);
        let sl = &it.scene.sliders[0];
        assert_eq!((sl.min, sl.max, sl.step, sl.value), (-5.0, 5.0, 0.1, 1.0));
        assert!(scene_glsl(&it.scene).unwrap().contains("uSliders[0]"));
        assert!(scene_wgsl(&it.scene).unwrap().contains("u.sliders[0][0]"));
        assert!(scene_info_json(&it).contains("\"name\":\"ا\""));
        // قيمة الواجهة تتغلب على الابتدائية وتُقصّ داخل الحدين (لقطة PNG)
        let mut ov = HashMap::new();
        ov.insert("ا".to_string(), 99.0);
        let it2 = run_source_params(
            "منزلق أ في [-٥، ٥] = ١\nاطبع أ\n", &ov).unwrap();
        assert_eq!(it2.output, vec!["5"]);
        // حدان مقلوبان: خطأ عربي واضح
        let err = run_source("منزلق أ في [٥، -٥] = ١\n").err().unwrap();
        assert!(err.contains("المنزلق"), "{}", err);
    }

    #[test]
    fn time_variable_animates_equations_and_solids() {
        // زمن في معادلة ومجسّم وتدوير: uTime/u.time لا قيمة مضمّنة
        let it = eval_src(
            "ارسم ص = جا(س + زمن)\nارسم كرة(٢ + جا(زمن))\nجسم = مكعب(٣)\nارسم جسم.دوّر(ع، زمن × ٣٠)\n");
        assert!(scene_uses_time(&it.scene));
        assert!(scene_info_json(&it).contains("\"usesTime\":true"));
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("sin((P.x + uTime))"), "{}", gl);
        assert!(gl.contains("length(p) - ((2.0 + sin(uTime)))"));
        assert!(gl.contains("cos(((uTime * 30.0)))"));
        let wg = scene_wgsl(&it.scene).unwrap();
        assert!(wg.contains("sin(u.time)"));
        assert!(wg.contains("cos(((u.time * 30.0)))"));
        // بلا زمن: usesTime خطأ
        let it2 = eval_src("ارسم ص = س²\n");
        assert!(!scene_uses_time(&it2.scene));
    }

    #[test]
    fn axes_grid_and_height_gradient_in_shaders() {
        // سطح بلا لون: تدرج ارتفاع؛ ومحاور/شبكة قابلة للإطفاء بالـUniform
        let it = eval_src("ارسم ع = جا(س) × جتا(ص)\n");
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("heightColor(f)"));
        assert!(gl.contains("uAxes > 0.5"));
        let wg = scene_wgsl(&it.scene).unwrap();
        assert!(wg.contains("heightColor(f)"));
        assert!(wg.contains("u.axes > 0.5"));
        assert!(wg.contains("sliders: array<vec4<f32>, 2>"));
        // سطح بلون صريح: لا تدرج
        let it2 = eval_src("ارسم ع = جا(س) بلون سماوي\n");
        assert!(!scene_glsl(&it2.scene).unwrap().contains("heightColor(f)"));
    }

    #[test]
    fn auto_view_2d_vs_3d() {
        // منحنيات فقط => 2D؛ أي مجسّم/سطح/ضمنية ثلاثية => 3D؛ مختلط => 3D
        for src in ["ارسم ص = س²\n", "ارسم س² + ص² = ٢٥\n",
                    "ارسم ر = ٢ + جا(٥θ)\n", "اطبع ١\n"] {
            let it = eval_src(src);
            assert_eq!(scene_view(&it.scene), "2d", "{}", src);
            assert!(scene_info_json(&it).contains("\"view\":\"2d\""));
        }
        for src in ["ارسم كرة(٢)\n", "ارسم ع = جا(س) × جتا(ص)\n",
                    "ارسم س² + ص² + ع² = ٢٥\n",
                    "ارسم ص = س²\nارسم مكعب(٣)\n"] {
            let it = eval_src(src);
            assert_eq!(scene_view(&it.scene), "3d", "{}", src);
            assert!(scene_info_json(&it).contains("\"view\":\"3d\""));
        }
        // الشيدران فيهما مفتاح المنظور والتحريك/التقريب، بلا لوحتين منقسمتين
        let it = eval_src("ارسم ص = س²\nارسم كرة(٢)\n");
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("uniform float uView;") && gl.contains("uniform vec2 uPan;"));
        assert!(gl.contains("uScale") && !gl.contains("uSplit"));
        assert!(gl.contains("float curve0(vec2 q)"));   // منحنى كأنبوب في 3D
        let wg = scene_wgsl(&it.scene).unwrap();
        assert!(wg.contains("view: f32") && wg.contains("pan: vec2<f32>"));
        assert!(wg.contains("fn curve0(q: vec2<f32>) -> f32"));
        assert!(!wg.contains("split"));
        // شيدر المنظور الواحد: جسم العرض الآخر فارغ فلا كلفة Raymarching في 2D
        let gl2d = scene_shader_view(&it.scene, ShaderLang::Glsl, false).unwrap();
        assert!(gl2d.contains("vec3 render3D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"));
        assert!(!gl2d.contains("for (int i = 0; i < 160; i++)"));
        let wg3d = scene_shader_view(&it.scene, ShaderLang::Wgsl, true).unwrap();
        assert!(wg3d.contains("fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"));
        // تجاوز يدوي للقطة PNG عبر @view
        let mut ov = HashMap::new(); ov.insert("@view".to_string(), 0.0);
        let it2 = run_source_params("ارسم كرة(٢)\n", &ov).unwrap();
        assert!(!scene_effective_3d(&it2.scene));
    }

    #[test]
    fn arabic_error_for_undefined() {
        let err = run_source("اطبع مجهول\n").err().unwrap();
        assert!(err.contains("غير معرّف"));
    }
}
