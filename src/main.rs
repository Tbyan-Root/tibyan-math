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
            // التاء المربوطة والهاء صورتان مقبولتان: كرة/كره، أسطوانة/اسطوانه
            'ة' => out.push('ه'),
            'ؤ' => out.push('و'),
            'ئ' => out.push('ي'),
            _ => out.push(c),
        }
    }
    out
}

/// اقتراح تصحيح ذكي لاسم غير معرّف: أقرب اسم معروف بمسافة تحرير صغيرة.
fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<String> {
    fn dist(a: &[char], b: &[char]) -> usize {
        let mut prev: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut cur = vec![i];
            for j in 1..=b.len() {
                cur.push((prev[j] + 1).min(cur[j - 1] + 1)
                    .min(prev[j - 1] + if a[i - 1] == b[j - 1] { 0 } else { 1 }));
            }
            prev = cur;
        }
        prev[b.len()]
    }
    let a: Vec<char> = name.chars().collect();
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        let b: Vec<char> = c.chars().collect();
        let d = dist(&a, &b);
        if d <= 2 && best.map_or(true, |(bd, _)| d < bd) { best = Some((d, c)); }
    }
    best.map(|(_, c)| c.to_string())
}

/// أسماء مدمجة تصلح مرشحات لاقتراح التصحيح.
const BUILTIN_NAMES: &[&str] = &[
    "ارسم", "معادله", "منزلق", "داله", "ارجع", "اطبع", "اذا", "والا", "لكل",
    "طالما", "بلون", "عند", "درجه", "درجات", "راديان", "طرح", "فرق", "اتحاد", "تقاطع",
    "جا", "جتا", "ظا", "قا", "قتا", "ظتا", "قوس_جا", "قوس_جتا", "قوس_ظا", "معكوس_جا", "معكوس_جتا", "معكوس_ظا", "باي", "مستوي", "وسط_حسابي", "نها", "دايري",
    "جذر", "لو", "لو_ه", "مطلق", "مقياس",
    "كره", "مكعب", "اسطوانه", "مخروط", "طورس", "حلقه", "زمن", "يساوي", "صح", "خطا",
    "احمر", "ازرق", "اخضر", "ذهبي", "سماوي", "وردي", "برتقالي", "بنفسجي",
    // مكتبات المرحلة 2 بمصطلحات منهج الرياضيات المصري
    "مساحه", "محيط", "حجم", "مساحه_سطحيه", "مساحه_جانبيه", "مساحه_كليه",
    "المساحه_الجانبيه", "المساحه_الكليه", "مسافه", "نقطه", "قطعه_مستقيمه",
    "شعاع", "مثلث", "مضلع_منتظم", "دايره", "منشور", "هرم", "سهم", "شفافيه", "مقطع",
    "مربع", "مستطيل", "متوازي_اضلاع", "معين", "شبه_منحرف", "متوازي_مستطيلات",
    "خط_مستقيم", "عاملي", "مميز", "حل_معادله_تربيعيه", "القانون_العام",
    "مجموع_متتاليه_حسابيه", "مجموع_متتاليه_هندسيه", "حد_متتاليه_حسابيه",
    "حد_متتاليه_هندسيه", "صوره_مثلثيه", "صوره_قطبيه", "الضرب_القياسي",
    "الضرب_الاتجاهي", "محدد_مصفوفه", "منقوله_المصفوفه", "خط_الانحدار",
    "شكل_انتشاري", "المساحه_السطحيه", "نهايه",
    "مماس", "ميل_المماس", "مشتقه", "مساحه_تحت_المنحني", "تكامل_محدد",
    "متجه", "ضرب_قياسي", "ضرب_اتجاهي", "زاويه_بين", "مصفوفه", "محدد", "معكوس",
    "منقوله", "عدد_مركب", "مرافق", "سعه", "متوسط", "الوسط_الحسابي", "وسيط",
    "منوال", "انحراف_معياري", "تباين", "معامل_الارتباط", "انحدار_خطي", "نقاط_تشتت",
    "حراري", "طبوغرافي", "بحري",
];

/// تمييز العدد بالعربية السليمة: عنصر واحد، عنصران، ٣–١٠ عناصر، ١١–٩٩ عنصرًا.
fn arabic_count(n: usize, one: &str, two: &str, few: &str, many: &str) -> String {
    match n {
        0 => format!("لا {}", few),
        1 => format!("{} واحد", one),
        2 => two.to_string(),
        3..=10 => format!("{} {}", n, few),
        11..=99 => format!("{} {}", n, many),
        _ => format!("{} {}", n, one),
    }
}
fn drawn_count_text(n: usize) -> String {
    if n == 0 { "لم يُرسم أي عنصر".to_string() }
    else { format!("رُسم {}", arabic_count(n, "عنصر", "عنصران", "عناصر", "عنصرًا")) }
}
/// توحيد عرض الأرقام: مشرقية (٠١٢٣) أو غربية (0123) حسب إعداد المستخدم.
fn localize_digits(text: &str, eastern: bool) -> String {
    if !eastern { return text.to_string(); }
    text.chars().map(|c| match c {
        '0'..='9' => char::from_u32('٠' as u32 + c as u32 - '0' as u32).unwrap(),
        '.' => '٫',
        _ => c,
    }).collect()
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
                } else if "+-×*÷/^=<>(),،:.[]{}|".contains(c) {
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
    /// إعداد عام: الزوايا بالدرجات (true) أو بالراديان (false، الافتراضي)
    AngleMode(bool),
    /// إعداد عام: الأرقام مشرقية (true) أو غربية (false، الافتراضي)
    DigitMode(bool),
    /// جملة مع رقم سطرها، لرسائل خطأ دقيقة وWatchdog
    At(usize, Box<Stmt>),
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
        let line = self.line();
        let stmt = self.parse_stmt_inner()?;
        if self.is_sym("=") {
            return Err(format!(
                "خطأ في السطر {}: علامة «=» للإسناد فقط؛ المعادلة الرياضية تُسبق بـ«ارسم» أو «معادلة» (مثال: ارسم س² + ص² = ٢٥)، والمقارنة بالمساواة هي «==» أو «يساوي»",
                self.line()));
        }
        Ok(Stmt::At(line, Box::new(stmt)))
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
        if self.is_kw("داله") {
            self.bump();
            let name = match self.bump() {
                Tok::Ident(n) => n,
                _ => return Err(format!("خطأ في السطر {}: توقّعت اسم دالة", self.line())),
            };
            let params = self.parse_params()?;
            let body = self.parse_block()?;
            return Ok(Stmt::FuncDef(name, params, body));
        }
        // الزوايا بالدرجات / الزوايا بالراديان — إعداد عام لوحدة الزاوية
        if self.is_kw("الزوايا") {
            self.bump();
            if self.is_kw("بالدرجات") { self.bump(); return Ok(Stmt::AngleMode(true)); }
            if self.is_kw("بالراديان") { self.bump(); return Ok(Stmt::AngleMode(false)); }
            return Err(format!(
                "خطأ في السطر {}: توقّعت «بالدرجات» أو «بالراديان» بعد «الزوايا»", self.line()));
        }
        // الأرقام مشرقية / الأرقام غربية — توحيد عرض الأرقام في المخرجات
        if self.is_kw("الارقام") {
            self.bump();
            if self.is_kw("مشرقيه") { self.bump(); return Ok(Stmt::DigitMode(true)); }
            if self.is_kw("غربيه") { self.bump(); return Ok(Stmt::DigitMode(false)); }
            return Err(format!(
                "خطأ في السطر {}: توقّعت «مشرقية» أو «غربية» بعد «الأرقام»", self.line()));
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
        if self.is_kw("معادله") {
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
            let step = if self.is_kw("خطوه") {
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
        if self.is_kw("معادله") { self.bump(); }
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
            // «فرق» مرادف مدرسي لعملية «طرح» البوليانية (فرق مجموعتين/مجسمين)
            let op = if self.is_kw("طرح") || self.is_kw("فرق") { "طرح" }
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
            Tok::Ident(n) => !["و", "او", "في", "عند", "بلون", "طرح", "فرق", "اتحاد",
                               "تقاطع", "درجه", "اذا", "والا", "لكل", "طالما",
                               "يساوي", "معادله", "ارسم", "اطبع", "ارجع", "داله",
                               "حيث", "منزلق", "خطوه", "درجات", "راديان", "الزوايا", "الارقام"].contains(&n.as_str()),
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
            } else if self.is_kw("درجه") || self.is_kw("درجات") {
                self.bump();
                e = Expr::Unary("درجه".into(), Box::new(e));
            } else if self.is_kw("راديان") || self.is_kw("دايري") {
                self.bump();
                e = Expr::Unary("راديان".into(), Box::new(e));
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
                if name == "معادله" {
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
                // جا⁻¹(س) صيغة الأس للدالة العكسية في المنهج
                if ["جا","جتا","ظا"].contains(&name.as_str())
                    && self.is_sym("^")
                    && matches!(self.peek2(), Tok::Num(n) if *n == -1.0) {
                    self.bump(); self.bump();
                    let args = self.parse_args()?;
                    return Ok(Expr::Call(format!("معكوس_{}", name), args));
                }
                if self.is_sym("(") {
                    let args = self.parse_args()?;
                    Ok(Expr::Call(name, args))
                } else if name == "مستوي" || name == "مستو" {
                    Ok(Expr::Call(name, Vec::new()))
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
            Tok::Sym(s) if s == "|" => {
                // |س| مقياس (قيمة مطلقة) برمز المنهج
                let inner = self.parse_expr()?;
                self.expect_sym("|")?;
                Ok(Expr::Call("مقياس".into(), vec![inner]))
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
    /// منشور منتظم قائم: عدد أضلاع القاعدة، نصف قطر الدائرة المحيطة بها، الارتفاع
    Prism(usize, Dyn, Dyn),
    /// هرم منتظم قائم: عدد أضلاع القاعدة، نصف قطر الدائرة المحيطة بها، الارتفاع
    Pyramid(usize, Dyn, Dyn),
    /// سهم متجه من نقطة إلى نقطة (أسطوانة رفيعة ورأس مخروطي)
    Arrow([f64; 3], [f64; 3]),
    Translate(Box<Solid>, [Dyn; 3]),
    Rotate(Box<Solid>, usize, Dyn), // محور 0=س 1=ص 2=ع، زاوية بالراديان
    Scale(Box<Solid>, Dyn),
    Colored(Box<Solid>, Rgb),
    Boolean(String, Box<Solid>, Box<Solid>),
    /// شفافية: درجة العتامة ٠..١ (١ معتم تمامًا)
    Transparent(Box<Solid>, Dyn),
    /// مقطع: إظهار ما تحت مستوى قاطع عمودي على محور (0=س 1=ص 2=ع) عند قيمة
    Section(Box<Solid>, usize, Dyn),
    /// انعكاس حول مستوٍ عمودي على محور (تحويلة هندسية بالمنهج)
    Reflect(Box<Solid>, usize),
}

/// تدرج لوني علمي لأسطح ع = د(س، ص) — مكتبة «ألوان»
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gradient {
    Height,      // الافتراضي عند غياب اللون: أزرق منخفض إلى أحمر مرتفع
    Thermal,     // حراري: أسود، أحمر، برتقالي، أصفر، أبيض
    Topographic, // طبوغرافي: أخضر، أصفر، بني، أبيض مع خطوط كنتور
    Marine,      // بحري: أزرق عميق إلى سماوي إلى أبيض
}
impl Gradient {
    fn mode(self) -> f64 {
        match self { Gradient::Height => 0.0, Gradient::Thermal => 1.0,
                     Gradient::Topographic => 2.0, Gradient::Marine => 3.0 }
    }
    fn name(self) -> &'static str {
        match self { Gradient::Height => "تدرج الارتفاع", Gradient::Thermal => "حراري",
                     Gradient::Topographic => "طبوغرافي", Gradient::Marine => "بحري" }
    }
}

/// شكل هندسي ثنائي الأبعاد — مكتبة «هندسة» (قيمه مقيّمة وقت الإنشاء)
#[derive(Clone, Debug)]
enum Shape2D {
    Segment([f64; 2], [f64; 2]),
    Ray([f64; 2], [f64; 2]),                    // نقطة البداية واتجاه
    Polygon(Vec<[f64; 2]>, bool),               // رؤوس، ومملوء؟
    Points(Vec<[f64; 2]>),
    Circle([f64; 2], f64),                      // المركز ونصف القطر
    /// المساحة تحت منحنى ص = د(س) بين حدين، مع مستطيلات ريمان اختيارية
    AreaUnder { expr: Expr, env: HashMap<String, Value>,
                a: f64, b: f64, riemann: Option<usize> },
}

#[derive(Clone, Debug)]
enum Value {
    Num(f64),
    Bool(bool),
    Str(String),
    Vector(Vec<f64>),
    Color(Rgb),
    Solid(Box<Solid>),
    Shape(Box<Shape2D>),
    /// مصفوفة صفوفها متجهات: [[١، ٢]، [٣، ٤]]
    Matrix(Vec<Vec<f64>>),
    /// عدد مركب أ + ب ت (ت الوحدة التخيلية بمصطلح المنهج المصري)
    Complex(f64, f64),
    Gradient(Gradient),
    /// معادلة مخزَّنة مع بيئتها وقت تعريفها: دائرة = معادلة س² + ص² = ٢٥
    Equation(Expr, Expr, HashMap<String, Value>, Option<Gradient>),
    Nil,
}

impl Value {
    fn as_num(&self) -> Result<f64, String> {
        match self {
            Value::Num(n) => Ok(*n),
            // المساحة تحت المنحنى قيمة عددية (التكامل المحدد) تُرسم أيضًا مظللة
            Value::Shape(s) => match &**s {
                Shape2D::AreaUnder { expr, env, a, b, .. } =>
                    Ok(integral(expr, env, *a, *b)),
                _ => Err("توقّعت عددًا".into()),
            },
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
            Value::Shape(s) => match &**s {
                Shape2D::AreaUnder { expr, env, a, b, .. } =>
                    Value::Num(integral(expr, env, *a, *b)).display(),
                _ => "شكل هندسي".into(),
            },
            Value::Matrix(rows) => format!("[{}]", rows.iter().map(|r|
                format!("[{}]", r.iter().map(|n| Value::Num(*n).display())
                    .collect::<Vec<_>>().join("، ")))
                .collect::<Vec<_>>().join("، ")),
            Value::Complex(a, b) => {
                if *b == 0.0 { Value::Num(*a).display() }
                else if *a == 0.0 { format!("{}ت", Value::Num(*b).display()) }
                else if *b > 0.0 { format!("{} + {}ت",
                    Value::Num(*a).display(), Value::Num(*b).display()) }
                else { format!("{} - {}ت",
                    Value::Num(*a).display(), Value::Num(-*b).display()) }
            }
            Value::Gradient(g) => format!("تدرج {}", g.name()),
            Value::Equation(..) => "معادله".into(),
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
    Surface { expr: Expr, env: HashMap<String, Value>, color: Rgb,
              gradient: Option<Gradient> }, // ع = f(س,ص)
    Implicit3D { expr: Expr, env: HashMap<String, Value>, color: Rgb },       // f(س,ص,ع)=0
    Solid(Solid, Rgb),
    Shape(Shape2D, Rgb),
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

/// منظور المشهد: 2D فقط، 3D فقط، أو منقسم (2D+3D) عند اجتماع النوعين.
#[derive(Clone, Copy, PartialEq, Debug)]
enum ViewKind { TwoD, ThreeD, Split }
impl ViewKind {
    fn as_str(self) -> &'static str {
        match self { ViewKind::TwoD => "2d", ViewKind::ThreeD => "3d",
                     ViewKind::Split => "split" }
    }
}

/// التمثيل الوسيط المسطّح للمشهد (Evaluated Scene IR):
/// المفسر ينفّذ الحلقات والشروط والدوال أولًا فينتج قائمة نهائية مسطّحة
/// من العناصر، ثم تُترجم هذه القائمة النظيفة إلى WGSL وGLSL وPNG —
/// فلا حلقات ولا استدعاءات دوال داخل الشيدر، ولا تراجع إلى PNG بسببهما.
struct Scene {
    drawn: Vec<Drawn>,
    sliders: Vec<SliderDef>,
    show_axes: bool,
    /// منظور يدوي من الواجهة: None تلقائي، وإلا 2D/3D/منقسم
    view_override: Option<ViewKind>,
}
impl Default for Scene {
    fn default() -> Self {
        Scene { drawn: Vec::new(), sliders: Vec::new(), show_axes: true,
                view_override: None }
    }
}

fn drawn_is_3d(d: &Drawn) -> bool {
    matches!(d, Drawn::Solid(..) | Drawn::Surface { .. } | Drawn::Implicit3D { .. })
}
/// المنظور التلقائي ثلاثي الحالات من تحليل عناصر الـIR:
/// منحنيات فقط => 2D، مجسمات/أسطح فقط => 3D، اجتماعهما => منقسم.
fn scene_view_kind(scene: &Scene) -> ViewKind {
    let has3d = scene.drawn.iter().any(drawn_is_3d);
    let has2d = scene.drawn.iter().any(|d| !drawn_is_3d(d));
    match (has2d, has3d) {
        (true, true) => ViewKind::Split,
        (false, true) => ViewKind::ThreeD,
        _ => ViewKind::TwoD,
    }
}
fn scene_view(scene: &Scene) -> &'static str { scene_view_kind(scene).as_str() }
fn scene_effective_view(scene: &Scene) -> ViewKind {
    scene.view_override.unwrap_or_else(|| scene_view_kind(scene))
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
            Solid::Cylinder(a, b) | Solid::Cone(a, b) | Solid::Torus(a, b)
            | Solid::Prism(_, a, b) | Solid::Pyramid(_, a, b) =>
                a.uses_var("زمن") || b.uses_var("زمن"),
            Solid::Arrow(..) => false,
            Solid::Translate(c, t) => solid_uses(c) || t.iter().any(|d| d.uses_var("زمن")),
            Solid::Rotate(c, _, a) => solid_uses(c) || a.uses_var("زمن"),
            Solid::Scale(c, f) => solid_uses(c) || f.uses_var("زمن"),
            Solid::Colored(c, _) => solid_uses(c),
            Solid::Boolean(_, a, b) => solid_uses(a) || solid_uses(b),
            Solid::Transparent(c, a) => solid_uses(c) || a.uses_var("زمن"),
            Solid::Section(c, _, a) => solid_uses(c) || a.uses_var("زمن"),
            Solid::Reflect(c, _) => solid_uses(c),
        }
    }
    scene.drawn.iter().any(|d| match d {
        Drawn::Curve2D { expr, .. } | Drawn::Implicit2D { expr, .. }
        | Drawn::Polar { expr, .. } | Drawn::Surface { expr, .. }
        | Drawn::Implicit3D { expr, .. } => expr_uses(expr),
        Drawn::Solid(s, _) => solid_uses(s),
        Drawn::Shape(Shape2D::AreaUnder { expr, .. }, _) => expr_uses(expr),
        Drawn::Shape(..) => false,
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
    /// Watchdog: عدّاد خطوات التنفيذ وسطر الجملة الحالية وعمق الاستدعاء
    steps: u64,
    cur_line: usize,
    call_depth: usize,
    digits_eastern: bool,
}

/// حد خطوات التنفيذ: يمنع تجمّد المتصفح بحلقة لانهائية أو فترة ضخمة.
const STEP_BUDGET: u64 = 200_000;
const MAX_CALL_DEPTH: usize = 128;

impl Interp {
    fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert("ط".to_string(), Value::Num(std::f64::consts::PI));
        // «زمن»: ثوانٍ منذ بدء التشغيل؛ في الشيدر uTime/u.time، وفي PNG زمن اللقطة
        vars.insert("زمن".to_string(), Value::Num(0.0));
        vars.insert("ه".to_string(), Value::Num(std::f64::consts::E));
        vars.insert("باي".to_string(), Value::Num(std::f64::consts::PI));
        vars.insert("π".to_string(), Value::Num(std::f64::consts::PI));
        vars.insert("سيتا".to_string(), Value::Num(0.0));
        // الوحدة التخيلية بمصطلح المنهج المصري: ٣ + ٤ت
        vars.insert("ت".to_string(), Value::Complex(0.0, 1.0));
        // تدرجات مكتبة «ألوان» العلمية للأسطح
        for (name, g) in [("حراري", Gradient::Thermal),
                          ("طبوغرافي", Gradient::Topographic),
                          ("بحري", Gradient::Marine),
                          ("تدرج_حراري", Gradient::Thermal),
                          ("تدرج_طبوغرافي", Gradient::Topographic),
                          ("تدرج_بحري", Gradient::Marine)] {
            vars.insert(name.to_string(), Value::Gradient(g));
        }
        for name in ["احمر","ازرق","اخضر","ذهبي","فضي","ابيض","اسود","اصفر",
                     "برتقالي","بنفسجي","سماوي","وردي","رملي"] {
            vars.insert(name.to_string(), Value::Color(named_color(name).unwrap()));
        }
        // وضع الزوايا الافتراضي راديان؛ «الزوايا بالدرجات» يبدّله.
        // يُحفظ في البيئة فيصل لقطات PNG وبيئات المعادلات المخزّنة.
        vars.insert("الزوايا_بالدرجات".to_string(), Value::Num(0.0));
        Interp { vars, funcs: HashMap::new(), math_funcs: HashMap::new(),
                 scene: Scene::default(), output: Vec::new(),
                 overrides: HashMap::new(), steps: 0, cur_line: 1,
                 call_depth: 0, digits_eastern: false }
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

    fn step(&mut self) -> Result<(), String> {
        self.steps += 1;
        if self.steps > STEP_BUDGET {
            return Err(format!(
                "خطأ في السطر {}: تجاوز التنفيذ الحد الآمن ({} خطوة) — غالبًا حلقة لانهائية؛ أُوقف التنفيذ حتى لا يتجمّد المتصفح",
                localize_digits(&self.cur_line.to_string(), true),
                localize_digits(&STEP_BUDGET.to_string(), true)));
        }
        Ok(())
    }

    fn exec(&mut self, stmt: &Stmt) -> Result<Flow, String> {
        self.step()?;
        match stmt {
            Stmt::At(line, inner) => {
                let saved = self.cur_line;
                self.cur_line = *line;
                let r = self.exec(inner);
                if r.is_ok() { self.cur_line = saved; }
                return r;
            }
            Stmt::AngleMode(deg) => {
                self.vars.insert("الزوايا_بالدرجات".to_string(),
                    Value::Num(if *deg { 1.0 } else { 0.0 }));
            }
            Stmt::DigitMode(eastern) => { self.digits_eastern = *eastern; }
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
                        if b - a > STEP_BUDGET as f64 {
                            return Err(format!(
                                "خطأ في السطر {}: فترة «لكل» ضخمة جدًا (أكثر من {} قيمة) — أُوقف التنفيذ حتى لا يتجمّد المتصفح",
                                localize_digits(&self.cur_line.to_string(), true),
                                localize_digits(&STEP_BUDGET.to_string(), true)));
                        }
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
                    self.step()?;
                    self.vars.insert(name.clone(), Value::Num(x));
                    if let f @ Flow::Return(_) = self.exec_block(body)? { return Ok(f); }
                }
            }
            Stmt::While(cond, body) => {
                while self.eval(cond)?.truthy() {
                    self.step()?;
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
                self.output.push(localize_digits(&v.display(), self.digits_eastern));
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
        Ok(self.color_or_gradient(c, default)?.0)
    }
    /// «بلون» يقبل لونًا ثابتًا أو تدرجًا علميًا (حراري/طبوغرافي/بحري)
    fn color_or_gradient(&mut self, c: &Option<Expr>, default: Rgb)
        -> Result<(Rgb, Option<Gradient>), String> {
        match c {
            None => Ok((default, None)),
            Some(e) => match self.eval(e)? {
                Value::Color(rgb) => Ok((rgb, None)),
                Value::Gradient(g) => Ok((default, Some(g))),
                _ => Err("توقّعت لونًا أو تدرجًا (حراري/طبوغرافي/بحري) بعد «بلون»".into()),
            },
        }
    }

    fn push_equation(&mut self, lhs0: &Expr, rhs0: &Expr,
                     env: HashMap<String, Value>, color: Rgb,
                     gradient: Option<Gradient>) {
        // تضمين الدوال الرياضية المعرّفة من المستخدم في الـIR نفسه،
        // فتُترجم المعادلة إلى شيدر GPU بدل التراجع إلى PNG.
        let lhs_in = inline_math(lhs0, &self.math_funcs, 0);
        let rhs_in = inline_math(rhs0, &self.math_funcs, 0);
        let (lhs, rhs) = (&lhs_in, &rhs_in);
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
                // سطح بلا لون محدد: تدرج الارتفاع؛ و«بلون حراري» يختار تدرجه
                let none_given = color.is_none();
                let (color, gradient) =
                    self.color_or_gradient(color, [38, 110, 220])?;
                let gradient = gradient.or(
                    if none_given { Some(Gradient::Height) } else { None });
                let env = self.vars.clone();
                self.push_equation(lhs, rhs, env, color, gradient);
            }
            DrawItem::Value { expr, color, at } => {
                let color_expr_none = color.is_none();
                let (color, gradient) =
                    self.color_or_gradient(color, [212, 160, 32])?;
                let v = self.eval(expr)?;
                match v {
                    Value::Solid(s) => {
                        let mut solid = *s;
                        if let Some(at_expr) = at {
                            if let Value::Vector(p) = self.eval(at_expr)? {
                                let mut t = [Dyn::Const(0.0), Dyn::Const(0.0), Dyn::Const(0.0)];
                                if let Expr::Vector(items) = at_expr {
                                    for (i, item) in items.iter().take(3).enumerate() {
                                        t[i] = dyn_of(item, &self.vars, Some(&self.math_funcs));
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
                    Value::Equation(lhs, rhs, env, stored) => {
                        let g = gradient.or(stored).or(
                            if color_expr_none { Some(Gradient::Height) } else { None });
                        self.push_equation(&lhs, &rhs, env, color, g);
                    }
                    Value::Shape(shape) => {
                        let c = if color_expr_none { [38, 110, 220] } else { color };
                        self.scene.drawn.push(Drawn::Shape(*shape, c));
                    }
                    // العدد المركب على مستوى أرجاند: نقطة وقطعة من نقطة الأصل
                    Value::Complex(a, b) => {
                        let c = if color_expr_none { [220, 50, 47] } else { color };
                        self.scene.drawn.push(Drawn::Shape(
                            Shape2D::Segment([0.0, 0.0], [a, b]), c));
                        self.scene.drawn.push(Drawn::Shape(
                            Shape2D::Points(vec![[a, b]]), c));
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
        self.step()?;
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(format!(
                "خطأ في السطر {}: استدعاءات متداخلة كثيرة جدًا في «{}» — غالبًا استدعاء ذاتي بلا نهاية",
                localize_digits(&self.cur_line.to_string(), true), name));
        }
        self.call_depth += 1;
        let r = self.call_user_inner(name, args);
        self.call_depth -= 1;
        r
    }

    fn call_user_inner(&mut self, name: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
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

/// تضمين دالة رياضية معرّفة من المستخدم داخل التعبير (تعويض المعاملات)،
/// حتى يبقى الـIR خاليًا من استدعاءات لا يعرفها الشيدر.
fn inline_math(e: &Expr, funcs: &HashMap<String, (Vec<String>, Expr)>, depth: usize) -> Expr {
    if depth > 32 { return e.clone(); }
    match e {
        Expr::Call(name, args) => {
            let args: Vec<Expr> = args.iter().map(|a| inline_math(a, funcs, depth + 1)).collect();
            match funcs.get(name) {
                Some((params, body)) if params.len() == args.len() => {
                    let map: HashMap<&str, &Expr> = params.iter().map(|p| p.as_str())
                        .zip(args.iter()).collect();
                    inline_math(&subst(body, &map), funcs, depth + 1)
                }
                _ => Expr::Call(name.clone(), args),
            }
        }
        Expr::Unary(op, a) => Expr::Unary(op.clone(), Box::new(inline_math(a, funcs, depth + 1))),
        Expr::Binary(op, a, b) => Expr::Binary(op.clone(),
            Box::new(inline_math(a, funcs, depth + 1)),
            Box::new(inline_math(b, funcs, depth + 1))),
        Expr::Method(o, n, args) => Expr::Method(
            Box::new(inline_math(o, funcs, depth + 1)), n.clone(),
            args.iter().map(|a| inline_math(a, funcs, depth + 1)).collect()),
        Expr::Vector(items) => Expr::Vector(
            items.iter().map(|a| inline_math(a, funcs, depth + 1)).collect()),
        Expr::Range(a, b) => Expr::Range(
            Box::new(inline_math(a, funcs, depth + 1)),
            Box::new(inline_math(b, funcs, depth + 1))),
        Expr::Equation(a, b) => Expr::Equation(
            Box::new(inline_math(a, funcs, depth + 1)),
            Box::new(inline_math(b, funcs, depth + 1))),
        _ => e.clone(),
    }
}
fn subst(e: &Expr, map: &HashMap<&str, &Expr>) -> Expr {
    match e {
        Expr::Var(n) => map.get(n.as_str()).map(|x| (*x).clone())
            .unwrap_or_else(|| e.clone()),
        Expr::Unary(op, a) => Expr::Unary(op.clone(), Box::new(subst(a, map))),
        Expr::Binary(op, a, b) => Expr::Binary(op.clone(),
            Box::new(subst(a, map)), Box::new(subst(b, map))),
        Expr::Call(n, args) => Expr::Call(n.clone(),
            args.iter().map(|a| subst(a, map)).collect()),
        Expr::Method(o, n, args) => Expr::Method(
            Box::new(subst(o, map)), n.clone(),
            args.iter().map(|a| subst(a, map)).collect()),
        Expr::Vector(items) => Expr::Vector(items.iter().map(|a| subst(a, map)).collect()),
        Expr::Range(a, b) => Expr::Range(Box::new(subst(a, map)), Box::new(subst(b, map))),
        Expr::Equation(a, b) => Expr::Equation(Box::new(subst(a, map)), Box::new(subst(b, map))),
        _ => e.clone(),
    }
}

/// هل وضع الزوايا الحالي بالدرجات؟ (من بيئة التعبير نفسها)
fn to_rad(x: f64, vars: &HashMap<String, Value>) -> f64 {
    if angles_degrees(vars) { x * std::f64::consts::PI / 180.0 } else { x }
}
fn from_rad(x: f64, vars: &HashMap<String, Value>) -> f64 {
    if angles_degrees(vars) { x * 180.0 / std::f64::consts::PI } else { x }
}
fn angles_degrees(vars: &HashMap<String, Value>) -> bool {
    matches!(vars.get("الزوايا_بالدرجات"), Some(Value::Num(n)) if *n > 0.5)
}

/// تحويل تعبير معامل مجسّم إلى Dyn: الرقم الصريح ثابت، وغيره تعبير حي
/// ببيئته وقت الإنشاء (فيتحرك مع «زمن» والمنزلقات في الشيدر)،
/// مع تضمين الدوال الرياضية المعرّفة من المستخدم أولًا.
fn dyn_of(e: &Expr, vars: &HashMap<String, Value>,
          funcs: Option<&HashMap<String, (Vec<String>, Expr)>>) -> Dyn {
    match e {
        Expr::Num(n) => Dyn::Const(*n),
        _ => Dyn::Expr(match funcs {
            Some(f) => inline_math(e, f, 0),
            None => e.clone(),
        }, vars.clone()),
    }
}

// ================= مكتبات المرحلة 2 (هندسة/تحليل/جبر/إحصاء) =================
// كلها داخل نواة Rust std فقط، وبمصطلحات منهج الرياضيات المصري بالضبط.

/// التكامل المحدد عدديًا (قاعدة سمبسون) — المساحة تحت المنحنى
fn integral(expr: &Expr, env: &HashMap<String, Value>, a: f64, b: f64) -> f64 {
    let n = 2000usize;
    let h = (b - a) / n as f64;
    let mut sum = 0.0;
    for i in 0..=n {
        let x = a + h * i as f64;
        let f = eval_at(expr, env, x, 0.0, 0.0);
        if f.is_nan() { continue; }
        let w = if i == 0 || i == n { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += w * f;
    }
    sum * h / 3.0
}

/// المشتقة عدديًا عند نقطة (ميل المماس) بفرق مركزي
fn derivative_at(expr: &Expr, env: &HashMap<String, Value>, x: f64) -> f64 {
    let h = 1e-5;
    (eval_at(expr, env, x + h, 0.0, 0.0) - eval_at(expr, env, x - h, 0.0, 0.0))
        / (2.0 * h)
}

fn polygon_area(pts: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    for i in 0..pts.len() {
        let (x0, y0) = (pts[i][0], pts[i][1]);
        let (x1, y1) = (pts[(i + 1) % pts.len()][0], pts[(i + 1) % pts.len()][1]);
        s += x0 * y1 - x1 * y0;
    }
    (s / 2.0).abs()
}
fn polygon_perimeter(pts: &[[f64; 2]]) -> f64 {
    (0..pts.len()).map(|i| {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    }).sum()
}
fn regular_base(n: usize, r: f64) -> (f64, f64) {
    // (مساحة القاعدة المنتظمة، محيطها) بنصف قطر الدائرة المحيطة
    let nf = n as f64;
    (0.5 * nf * r * r * (2.0 * std::f64::consts::PI / nf).sin(),
     2.0 * nf * r * (std::f64::consts::PI / nf).sin())
}

/// قياس مجسّم بمصطلحات منهج مصر: (الحجم، المساحة الكلية، المساحة الجانبية).
/// الكلية = الجانبية + مساحتا القاعدتين (للمخروط/الهرم: + مساحة القاعدة)،
/// و«المساحة السطحية» مرادف للكلية. الجانبية None للكرة والحلقة إذ لا
/// أوجه جانبية لهما في المنهج — رسالة عربية واضحة بدل رقم مخترع.
fn solid_measure(s: &Solid) -> Option<(f64, f64, Option<f64>)> {
    use std::f64::consts::PI;
    Some(match s {
        Solid::Sphere(r) => { let r = r.val();
            (4.0 / 3.0 * PI * r.powi(3), 4.0 * PI * r * r, None) }
        // متوازي مستطيلات/مكعب: الارتفاع هو البعد الثالث (على محور ع)
        Solid::Cube(x, y, z) => { let (x, y, z) = (x.val(), y.val(), z.val());
            (x * y * z, 2.0 * (x * y + y * z + z * x), Some(2.0 * (x + y) * z)) }
        // أسطوانة قائمة: الجانبية ٢ط نق ع، والكلية ٢ط نق (نق + ع)
        Solid::Cylinder(r, h) => { let (r, h) = (r.val(), h.val());
            (PI * r * r * h, 2.0 * PI * r * (r + h), Some(2.0 * PI * r * h)) }
        // مخروط قائم: الجانبية ط نق ل (ل طول الراسم)، والكلية ط نق (نق + ل)
        Solid::Cone(r, h) => { let (r, h) = (r.val(), h.val());
            let slant = (r * r + h * h).sqrt();
            (PI * r * r * h / 3.0, PI * r * (r + slant), Some(PI * r * slant)) }
        Solid::Torus(big, small) => { let (big, small) = (big.val(), small.val());
            (2.0 * PI * PI * big * small * small, 4.0 * PI * PI * big * small, None) }
        // منشور قائم: الجانبية محيط القاعدة × الارتفاع
        Solid::Prism(n, r, h) => { let (base, per) = regular_base(*n, r.val());
            (base * h.val(), 2.0 * base + per * h.val(), Some(per * h.val())) }
        // هرم منتظم: الجانبية نصف محيط القاعدة × طول الراسم (الارتفاع الجانبي)
        Solid::Pyramid(n, r, h) => {
            let (base, per) = regular_base(*n, r.val());
            let apothem = r.val() * (PI / *n as f64).cos();
            let slant = (h.val().powi(2) + apothem.powi(2)).sqrt();
            (base * h.val() / 3.0, base + 0.5 * per * slant, Some(0.5 * per * slant))
        }
        Solid::Translate(c, _) | Solid::Rotate(c, ..) | Solid::Colored(c, _)
        | Solid::Transparent(c, _) | Solid::Section(c, ..)
        | Solid::Reflect(c, _) => solid_measure(c)?,
        Solid::Scale(c, f) => { let (v, a, lat) = solid_measure(c)?;
            let f = f.val();
            (v * f.abs().powi(3), a * f * f, lat.map(|l| l * f * f)) }
        Solid::Arrow(..) | Solid::Boolean(..) => return None,
    })
}

/// قياس شكل ثنائي: (المساحة، المحيط)
fn shape_measure(s: &Shape2D) -> Option<(f64, f64)> {
    use std::f64::consts::PI;
    Some(match s {
        Shape2D::Polygon(pts, _) => (polygon_area(pts), polygon_perimeter(pts)),
        Shape2D::Circle(_, r) => (PI * r * r, 2.0 * PI * r),
        Shape2D::Segment(a, b) => (0.0,
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()),
        Shape2D::AreaUnder { expr, env, a, b, .. } =>
            (integral(expr, env, *a, *b), 0.0),
        Shape2D::Ray(..) | Shape2D::Points(_) => return None,
    })
}

/// محدد مصفوفة مربعة (٢×٢ و٣×٣ بصيغة مباشرة، وأكبر بفكّ المحدد)
fn determinant(m: &[Vec<f64>]) -> Result<f64, String> {
    let n = m.len();
    if n == 0 || m.iter().any(|r| r.len() != n) {
        return Err("المحدد لمصفوفة مربعة فقط".into());
    }
    Ok(match n {
        1 => m[0][0],
        2 => m[0][0] * m[1][1] - m[0][1] * m[1][0],
        _ => {
            let mut det = 0.0;
            for j in 0..n {
                let minor: Vec<Vec<f64>> = m[1..].iter().map(|r|
                    r.iter().enumerate().filter(|(k, _)| *k != j)
                        .map(|(_, v)| *v).collect()).collect();
                det += (if j % 2 == 0 { 1.0 } else { -1.0 }) * m[0][j]
                    * determinant(&minor)?;
            }
            det
        }
    })
}

/// المعكوس الضربي لمصفوفة مربعة (٢×٢ و٣×٣) بطريقة المصفوفة المرافقة
fn matrix_inverse(m: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
    let n = m.len();
    if n == 0 || n > 3 || m.iter().any(|r| r.len() != n) {
        return Err("المعكوس الضربي لمصفوفة مربعة ٢×٢ أو ٣×٣".into());
    }
    let det = determinant(m)?;
    if det.abs() < 1e-12 {
        return Err("المصفوفة منفردة (محددها صفر) فلا معكوس ضربي لها".into());
    }
    if n == 1 { return Ok(vec![vec![1.0 / m[0][0]]]); }
    let mut inv = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            let minor: Vec<Vec<f64>> = m.iter().enumerate()
                .filter(|(r, _)| *r != j)
                .map(|(_, row)| row.iter().enumerate()
                    .filter(|(c, _)| *c != i).map(|(_, v)| *v).collect())
                .collect();
            let cofactor = (if (i + j) % 2 == 0 { 1.0 } else { -1.0 })
                * determinant(&minor)?;
            inv[i][j] = cofactor / det;
        }
    }
    Ok(inv)
}

/// عمليات مكتبة «جبر» بين قيمتين؛ None تعني أكمل كأعداد عادية
fn binary_algebra(op: &str, l: &Value, r: &Value)
    -> Result<Option<Value>, String> {
    let complex = |v: &Value| match v {
        Value::Complex(a, b) => Some((*a, *b)),
        Value::Num(n) => Some((*n, 0.0)),
        _ => None,
    };
    if matches!(l, Value::Complex(..)) || matches!(r, Value::Complex(..)) {
        let (a, b) = complex(l).ok_or("عملية عدد مركب مع قيمة غير عددية")?;
        let (c, d) = complex(r).ok_or("عملية عدد مركب مع قيمة غير عددية")?;
        return Ok(Some(match op {
            "+" => Value::Complex(a + c, b + d),
            "-" => Value::Complex(a - c, b - d),
            "×" => Value::Complex(a * c - b * d, a * d + b * c),
            "÷" => {
                let den = c * c + d * d;
                if den == 0.0 { return Err("القسمة على صفر".into()); }
                Value::Complex((a * c + b * d) / den, (b * c - a * d) / den)
            }
            "^" => {
                if d != 0.0 || c.fract() != 0.0 || c < 0.0 || c > 64.0 {
                    return Err("أس العدد المركب عدد صحيح موجب صغير".into());
                }
                let mut acc = (1.0, 0.0);
                for _ in 0..c as usize {
                    acc = (acc.0 * a - acc.1 * b, acc.0 * b + acc.1 * a);
                }
                Value::Complex(acc.0, acc.1)
            }
            "==" => Value::Bool((a - c).abs() < 1e-9 && (b - d).abs() < 1e-9),
            "≠" => Value::Bool((a - c).abs() >= 1e-9 || (b - d).abs() >= 1e-9),
            _ => return Err("الأعداد المركبة لا تُقارن بـ«أكبر/أصغر»".into()),
        }));
    }
    match (l, r) {
        (Value::Vector(a), Value::Vector(b)) => {
            if a.len() != b.len() {
                return Err("المتجهان يجب أن يتساويا في عدد المركبات".into());
            }
            Ok(Some(match op {
                "+" => Value::Vector(a.iter().zip(b).map(|(x, y)| x + y).collect()),
                "-" => Value::Vector(a.iter().zip(b).map(|(x, y)| x - y).collect()),
                "==" => Value::Bool(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)),
                _ => return Err("لضرب متجهين استعمل «ضرب_قياسي» أو «ضرب_اتجاهي»".into()),
            }))
        }
        (Value::Num(k), Value::Vector(a)) if op == "×" =>
            Ok(Some(Value::Vector(a.iter().map(|x| k * x).collect()))),
        (Value::Vector(a), Value::Num(k)) if op == "×" || op == "÷" => {
            if op == "÷" && *k == 0.0 { return Err("القسمة على صفر".into()); }
            Ok(Some(Value::Vector(a.iter()
                .map(|x| if op == "×" { x * k } else { x / k }).collect())))
        }
        (Value::Matrix(a), Value::Matrix(b)) => Ok(Some(match op {
            "+" | "-" => {
                if a.len() != b.len()
                    || a.iter().zip(b).any(|(x, y)| x.len() != y.len()) {
                    return Err("المصفوفتان يجب أن تتساويا في الرتبة للجمع/الطرح".into());
                }
                Value::Matrix(a.iter().zip(b).map(|(x, y)| x.iter().zip(y)
                    .map(|(u, v)| if op == "+" { u + v } else { u - v })
                    .collect()).collect())
            }
            "×" => {
                if a[0].len() != b.len() {
                    return Err("ضرب مصفوفتين: أعمدة الأولى تساوي صفوف الثانية".into());
                }
                Value::Matrix(a.iter().map(|row| (0..b[0].len()).map(|j|
                    row.iter().enumerate().map(|(k, v)| v * b[k][j]).sum())
                    .collect()).collect())
            }
            _ => return Err("عملية غير مدعومة بين مصفوفتين".into()),
        })),
        (Value::Matrix(a), Value::Vector(v)) if op == "×" => {
            if a[0].len() != v.len() {
                return Err("أعمدة المصفوفة تساوي مركبات المتجه".into());
            }
            Ok(Some(Value::Vector(a.iter()
                .map(|row| row.iter().zip(v).map(|(x, y)| x * y).sum()).collect())))
        }
        (Value::Num(k), Value::Matrix(a)) if op == "×" =>
            Ok(Some(Value::Matrix(a.iter()
                .map(|row| row.iter().map(|x| k * x).collect()).collect()))),
        (Value::Matrix(a), Value::Num(k)) if op == "×" || op == "÷" => {
            if op == "÷" && *k == 0.0 { return Err("القسمة على صفر".into()); }
            Ok(Some(Value::Matrix(a.iter().map(|row| row.iter()
                .map(|x| if op == "×" { x * k } else { x / k }).collect()).collect())))
        }
        _ => Ok(None),
    }
}

/// قائمة أعداد من معاملات الدالة: قائمة واحدة [١، ٢] أو معاملات متفرقة
fn arg_list(vals: &[Value]) -> Result<Vec<f64>, String> {
    if vals.len() == 1 {
        if let Value::Vector(v) = &vals[0] { return Ok(v.clone()); }
    }
    vals.iter().map(|v| v.as_num()).collect()
}
/// نقطة ثنائية/ثلاثية من قيمة متجه
fn arg_point(v: &Value) -> Result<Vec<f64>, String> {
    match v {
        Value::Vector(p) if p.len() >= 2 => Ok(p.clone()),
        _ => Err("توقّعت نقطة مثل (١، ٢)".into()),
    }
}
fn point2(vals: &[Value], i: usize) -> Result<[f64; 2], String> {
    let p = arg_point(vals.get(i).ok_or("معامل مفقود")?)?;
    Ok([p[0], p[1]])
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
            vars.get(name).cloned().ok_or_else(|| {
                let cand = vars.keys().map(|k| k.as_str())
                    .chain(BUILTIN_NAMES.iter().copied());
                match suggest(name, cand) {
                    Some(c) => format!("الاسم «{}» غير معرّف — هل تقصد «{}»؟", name, c),
                    None => format!("الاسم «{}» غير معرّف", name),
                }
            })
        }
        Expr::Vector(items) => {
            // [[١، ٢]، [٣، ٤]] مصفوفة صفوفها متجهات، وغيرها متجه/قائمة أعداد
            if !items.is_empty()
                && items.iter().all(|it| matches!(it, Expr::Vector(_))) {
                let mut rows = Vec::new();
                for it in items {
                    match eval_expr_xyz(it, vars, interp.as_deref_mut(), xyz)? {
                        Value::Vector(r) => rows.push(r),
                        _ => return Err("صفوف المصفوفة متجهات أعداد".into()),
                    }
                }
                if rows.iter().any(|r| r.len() != rows[0].len()) {
                    return Err("صفوف المصفوفة يجب أن تتساوى في عدد العناصر".into());
                }
                return Ok(Value::Matrix(rows));
            }
            let mut v = Vec::new();
            for it in items { v.push(eval_expr_xyz(it, vars, interp.as_deref_mut(), xyz)?.as_num()?); }
            Ok(Value::Vector(v))
        }
        Expr::Range(_, _) => Err("الفترة تُستخدم مع «لكل»".into()),
        Expr::Equation(lhs, rhs) => Ok(Value::Equation(
            (**lhs).clone(), (**rhs).clone(), vars.clone(), None)),
        Expr::Unary(op, a) => {
            let v = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?;
            match op.as_str() {
                "-" => Ok(match v {
                    Value::Complex(x, y) => Value::Complex(-x, -y),
                    Value::Vector(v) => Value::Vector(v.iter().map(|n| -n).collect()),
                    Value::Matrix(m) => Value::Matrix(m.iter()
                        .map(|r| r.iter().map(|n| -n).collect()).collect()),
                    other => Value::Num(-other.as_num()?),
                }),
                // وحدة صريحة: جا(٣٠ درجة) تعمل في الوضعين؛ التحويل لوحدة الوضع الحالي
                "درجه" => Ok(Value::Num(if angles_degrees(vars) { v.as_num()? }
                    else { v.as_num()? * std::f64::consts::PI / 180.0 })),
                "راديان" => Ok(Value::Num(if angles_degrees(vars) {
                    v.as_num()? * 180.0 / std::f64::consts::PI } else { v.as_num()? })),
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
                    // عمليات الأعداد المركبة والمتجهات والمصفوفات (مكتبة «جبر»)
                    if let Some(v) = binary_algebra(op, &l, &r)? {
                        return Ok(v);
                    }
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
            let funcs = interp.as_ref().map(|i| i.math_funcs.clone());
            // مكتبة «تحليل»: المعامل الأول دالة (اسمها أو تعبير في س) لا قيمة،
            // فتُعالج قبل تقييم المعاملات: مماس(د، عند: ١)،
            // مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢، مستطيلات: ١٠)
            if ["مماس", "ميل_المماس", "مشتقه", "مساحه_تحت_المنحني",
                "تكامل_محدد", "نهايه", "نها"].contains(&name.as_str()) {
                if args.len() < 2 {
                    return Err(format!("«{}» تحتاج دالة وقيمة", name));
                }
                let f_expr = match &args[0] {
                    Expr::Var(fname) => match funcs.as_ref()
                        .and_then(|f| f.get(fname)) {
                        Some((params, body)) if params.len() == 1 => {
                            let var_s = Expr::Var("س".into());
                            let map: HashMap<&str, &Expr> =
                                [(params[0].as_str(), &var_s)].into_iter().collect();
                            subst(body, &map)
                        }
                        _ => return Err(format!(
                            "الدالة «{}» غير معرّفة — عرّفها أولًا مثل: {}(س) = س²",
                            fname, fname)),
                    },
                    other => match &funcs {
                        Some(f) => inline_math(other, f, 0),
                        None => other.clone(),
                    },
                };
                let mut nums = Vec::new();
                for a in &args[1..] {
                    nums.push(eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?
                        .as_num()?);
                }
                return Ok(match name.as_str() {
                    "مماس" => {
                        let at = nums[0];
                        let m = derivative_at(&f_expr, vars, at);
                        let y0 = eval_at(&f_expr, vars, at, 0.0, 0.0);
                        // ص = م(س - أ) + د(أ) معادلة خط المماس
                        Value::Equation(
                            Expr::Var("ص".into()),
                            Expr::Binary("+".into(),
                                Box::new(Expr::Binary("×".into(),
                                    Box::new(Expr::Num(m)),
                                    Box::new(Expr::Var("س".into())))),
                                Box::new(Expr::Num(y0 - m * at))),
                            vars.clone(), None)
                    }
                    "ميل_المماس" | "مشتقه" =>
                        Value::Num(derivative_at(&f_expr, vars, nums[0])),
                    "نهايه" | "نها" => {
                        // نهاية د عند نقطة: تقريب عددي من الجانبين
                        let (at, h) = (nums[0], 1e-6);
                        let l = eval_at(&f_expr, vars, at - h, 0.0, 0.0);
                        let r = eval_at(&f_expr, vars, at + h, 0.0, 0.0);
                        if l.is_nan() || r.is_nan()
                            || (l - r).abs() > 1e-3 * (1.0 + l.abs()) {
                            return Err("النهاية غير موجودة عند هذه النقطة (الجانبان مختلفان)".into());
                        }
                        Value::Num((l + r) / 2.0)
                    }
                    _ => {
                        if nums.len() < 2 {
                            return Err("«مساحة_تحت_المنحنى» تحتاج حدين: من، إلى".into());
                        }
                        Value::Shape(Box::new(Shape2D::AreaUnder {
                            expr: f_expr, env: vars.clone(),
                            a: nums[0], b: nums[1],
                            riemann: nums.get(2).map(|n| (*n as usize).max(1)),
                        }))
                    }
                });
            }
            let mut vals = Vec::new();
            for a in args { vals.push(eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?); }
            let nums: Vec<f64> = vals.iter().map(|v| v.as_num()).collect::<Result<_, _>>()
                .unwrap_or_default();
            // دالة عرّفها المستخدم تتغلب على اسم جاهز بنفس الاسم
            // (مثل دالة مربع(س) مع شكل «مربع» الجاهز)
            let user_defined = interp.as_ref().map(|i|
                i.math_funcs.contains_key(name) || i.funcs.contains_key(name))
                .unwrap_or(false);
            if user_defined {
                if let Some(it) = interp.as_deref_mut() {
                    if let Some(v) = it.call_user(name, vals.clone())? {
                        return Ok(v);
                    }
                }
            }
            let need = |n: usize| -> Result<(), String> {
                if nums.len() >= n { Ok(()) }
                else { Err(format!("«{}» تحتاج {} معاملًا على الأقل", name, n)) }
            };
            match name.as_str() {
                // دوال رياضية بأسمائها المدرسية
                "جا" | "sin" => { need(1)?; Ok(Value::Num(to_rad(nums[0], vars).sin())) }
                "جتا" | "cos" => { need(1)?; Ok(Value::Num(to_rad(nums[0], vars).cos())) }
                "ظا" | "tan" => { need(1)?; Ok(Value::Num(to_rad(nums[0], vars).tan())) }
                // مقلوبات الدوال المثلثية بمصطلح المنهج المصري: قا، قتا، ظتا
                "قا" => { need(1)?; Ok(Value::Num(1.0 / to_rad(nums[0], vars).cos())) }
                "قتا" => { need(1)?; Ok(Value::Num(1.0 / to_rad(nums[0], vars).sin())) }
                "ظتا" => { need(1)?; Ok(Value::Num(1.0 / to_rad(nums[0], vars).tan())) }
                "قوس_جا" | "جا_عكسيه" | "معكوس_جا" => { need(1)?; if nums[0].abs()>1.0 { return Err("معكوس جا يحتاج قيمة بين -١ و١".into()); } Ok(Value::Num(from_rad(nums[0].asin(), vars))) }
                "قوس_جتا" | "جتا_عكسيه" | "معكوس_جتا" => { need(1)?; if nums[0].abs()>1.0 { return Err("معكوس جتا يحتاج قيمة بين -١ و١".into()); } Ok(Value::Num(from_rad(nums[0].acos(), vars))) }
                "قوس_ظا" | "ظا_عكسيه" | "معكوس_ظا" => { need(1)?; Ok(Value::Num(from_rad(nums[0].atan(), vars))) }
                "جذر" | "sqrt" => { need(1)?; if nums[0]<0.0 { return Err("الجذر التربيعي لعدد سالب غير معرّف في الأعداد الحقيقية".into()); } Ok(Value::Num(nums[0].sqrt())) }
                // في منهج مصر: لو للأساس ١٠، ولو_هـ للوغاريتم الطبيعي
                "لو" | "log" => { need(1)?; if nums[0]<=0.0 { return Err("اللوغاريتم يحتاج عددًا موجبًا".into()); } Ok(Value::Num(nums[0].log10())) }
                "لو_ه" | "ln" => { need(1)?; if nums[0]<=0.0 { return Err("اللوغاريتم يحتاج عددًا موجبًا".into()); } Ok(Value::Num(nums[0].ln())) }
                // المقياس: قيمة مطلقة لعدد، ومقياس عدد مركب، ومعيار متجه
                "مطلق" | "مقياس" | "معيار" | "abs" => Ok(Value::Num(match vals.first() {
                    Some(Value::Complex(a, b)) => (a * a + b * b).sqrt(),
                    Some(Value::Vector(v)) =>
                        v.iter().map(|x| x * x).sum::<f64>().sqrt(),
                    _ => { need(1)?; nums[0].abs() }
                })),
                "اس" | "اسي" | "exp" => { need(1)?; Ok(Value::Num(nums[0].exp())) }
                // ===== مكتبة «هندسة»: قياس وأدوات مدرسية =====
                "مساحه" | "محيط" | "حجم" | "مساحه_سطحيه" | "المساحه_السطحيه"
                | "مساحه_جانبيه" | "المساحه_الجانبيه"
                | "مساحه_كليه" | "المساحه_الكليه" => {
                    let v = vals.first().ok_or("معامل مفقود")?;
                    let lateral = matches!(name.as_str(),
                        "مساحه_جانبيه" | "المساحه_الجانبيه");
                    let (area, per, vol, surf) = match v {
                        Value::Solid(s) => {
                            let (vol, surf, lat) = solid_measure(s).ok_or(
                                "لا صيغة قياس مغلقة لهذا المجسّم (بوليان/سهم)")?;
                            let surf = if lateral {
                                lat.ok_or("لا مساحة جانبية لهذا المجسّم في المنهج                                             (الكرة والحلقة)؛ استخدم مساحة_كلية")?
                            } else { surf };
                            (surf, 0.0, vol, surf)
                        }
                        Value::Shape(s) => {
                            if lateral {
                                return Err("المساحة الجانبية للمجسمات فقط".into());
                            }
                            let (area, per) = shape_measure(s).ok_or(
                                "لا مساحة/محيط لهذا الشكل")?;
                            (area, per, 0.0, area)
                        }
                        _ => return Err("القياس لشكل هندسي أو مجسّم".into()),
                    };
                    Ok(Value::Num(match name.as_str() {
                        "مساحه" => area, "محيط" => per,
                        "حجم" => vol, _ => surf,
                    }))
                }
                "مسافه" => {
                    if vals.len() >= 4 && nums.len() >= 4 {
                        Ok(Value::Num(((nums[0] - nums[2]).powi(2)
                            + (nums[1] - nums[3]).powi(2)).sqrt()))
                    } else {
                        let a = arg_point(vals.first().ok_or("نقطة مفقودة")?)?;
                        let b = arg_point(vals.get(1).ok_or("نقطة مفقودة")?)?;
                        if a.len() != b.len() {
                            return Err("النقطتان من البعد نفسه".into());
                        }
                        Ok(Value::Num(a.iter().zip(&b)
                            .map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()))
                    }
                }
                "نقطه" => {
                    need(2)?;
                    Ok(Value::Shape(Box::new(Shape2D::Points(
                        vec![[nums[0], nums[1]]]))))
                }
                "قطعه_مستقيمه" => {
                    let (a, b) = if vals.len() >= 4 && nums.len() >= 4 {
                        ([nums[0], nums[1]], [nums[2], nums[3]])
                    } else { (point2(&vals, 0)?, point2(&vals, 1)?) };
                    Ok(Value::Shape(Box::new(Shape2D::Segment(a, b))))
                }
                "شعاع" => {
                    let a = point2(&vals, 0)?;
                    let b = point2(&vals, 1)?;
                    Ok(Value::Shape(Box::new(Shape2D::Ray(a,
                        [b[0] - a[0], b[1] - a[1]]))))
                }
                "مثلث" => {
                    let pts = if vals.len() >= 6 && nums.len() >= 6 {
                        vec![[nums[0], nums[1]], [nums[2], nums[3]],
                             [nums[4], nums[5]]]
                    } else {
                        vec![point2(&vals, 0)?, point2(&vals, 1)?, point2(&vals, 2)?]
                    };
                    Ok(Value::Shape(Box::new(Shape2D::Polygon(pts, true))))
                }
                "مضلع_منتظم" => {
                    need(2)?;
                    let n = nums[0] as usize;
                    if n < 3 { return Err("المضلع المنتظم ٣ أضلاع على الأقل".into()); }
                    let center = if vals.len() >= 3 {
                        point2(&vals, 2).unwrap_or([0.0, 0.0])
                    } else { [0.0, 0.0] };
                    let pts = (0..n).map(|i| {
                        let th = std::f64::consts::PI / 2.0
                            + 2.0 * std::f64::consts::PI * i as f64 / n as f64;
                        [center[0] + nums[1] * th.cos(),
                         center[1] + nums[1] * th.sin()]
                    }).collect();
                    Ok(Value::Shape(Box::new(Shape2D::Polygon(pts, true))))
                }
                "دايره" => {
                    // دائرة(نق) أو دائرة(نق، المركز) أو دائرة(المركز، نق)
                    let (center, r) = match (vals.first(), vals.get(1)) {
                        (Some(Value::Num(r)), Some(_)) =>
                            (point2(&vals, 1).unwrap_or([0.0, 0.0]), *r),
                        (Some(_), Some(Value::Num(r))) =>
                            (point2(&vals, 0)?, *r),
                        (Some(Value::Num(r)), None) => ([0.0, 0.0], *r),
                        _ => return Err("«دائرة» تحتاج نصف القطر".into()),
                    };
                    Ok(Value::Shape(Box::new(Shape2D::Circle(center, r))))
                }
                "منشور" | "هرم" => {
                    need(2)?;
                    // منشور(ضلع القاعدة، الارتفاع) ثلاثي، أو
                    // منشور(عدد الأضلاع، نصف قطر القاعدة، الارتفاع) منتظم
                    let (n, r, h) = if args.len() >= 3 {
                        (nums[0] as usize, dyn_of(&args[1], vars, funcs.as_ref()),
                         dyn_of(&args[2], vars, funcs.as_ref()))
                    } else {
                        // مثلث متساوي الأضلاع ضلعه ل: نصف قطر دائرته المحيطة ل/√٣
                        (3, dyn_of(&Expr::Binary("÷".into(),
                                Box::new(args[0].clone()),
                                Box::new(Expr::Num(3.0f64.sqrt()))),
                            vars, funcs.as_ref()),
                         dyn_of(&args[1], vars, funcs.as_ref()))
                    };
                    if n < 3 { return Err("قاعدة المنشور/الهرم ٣ أضلاع على الأقل".into()); }
                    Ok(Value::Solid(Box::new(if name == "منشور" {
                        Solid::Prism(n, r, h)
                    } else {
                        Solid::Pyramid(n, r, h)
                    })))
                }
                "سهم" => {
                    let a = arg_point(vals.first().ok_or("نقطة بداية مفقودة")?)?;
                    let b = arg_point(vals.get(1).ok_or("نقطة نهاية مفقودة")?)?;
                    let p3 = |p: &[f64]| [p[0], p[1], *p.get(2).unwrap_or(&0.0)];
                    Ok(Value::Solid(Box::new(Solid::Arrow(p3(&a), p3(&b)))))
                }
                "شفافيه" => {
                    match vals.first() {
                        Some(Value::Solid(s)) => {
                            need(2)?;
                            Ok(Value::Solid(Box::new(Solid::Transparent(
                                s.clone(), dyn_of(&args[1], vars, funcs.as_ref())))))
                        }
                        _ => Err("«شفافية» تعمل على مجسّم: شفافية(كرة(٢)، ٠٫٥)".into()),
                    }
                }
                "مقطع" => {
                    match vals.first() {
                        Some(Value::Solid(s)) => {
                            let axis = match args.get(1) {
                                Some(Expr::Var(n)) if n == "س" => 0,
                                Some(Expr::Var(n)) if n == "ص" => 1,
                                Some(Expr::Var(n)) if n == "ع" => 2,
                                _ => return Err(
                                    "«مقطع» يحتاج محورًا: مقطع(المجسّم، ع، ٠)".into()),
                            };
                            let at = args.get(2).ok_or("قيمة مستوى القطع مفقودة")?;
                            Ok(Value::Solid(Box::new(Solid::Section(
                                s.clone(), axis, dyn_of(at, vars, funcs.as_ref())))))
                        }
                        _ => Err("«مقطع» يعمل على مجسّم".into()),
                    }
                }
                // ===== مكتبة «جبر»: متجهات ومصفوفات وأعداد مركبة =====
                "متجه" => Ok(Value::Vector(nums.clone())),
                "ضرب_قياسي" | "قياسي" | "الضرب_القياسي" => {
                    let a = arg_point(vals.first().ok_or("متجه مفقود")?)?;
                    let b = arg_point(vals.get(1).ok_or("متجه مفقود")?)?;
                    if a.len() != b.len() {
                        return Err("المتجهان يجب أن يتساويا في عدد المركبات".into());
                    }
                    Ok(Value::Num(a.iter().zip(&b).map(|(x, y)| x * y).sum()))
                }
                "ضرب_اتجاهي" | "اتجاهي" | "الضرب_الاتجاهي" => {
                    let a = arg_point(vals.first().ok_or("متجه مفقود")?)?;
                    let b = arg_point(vals.get(1).ok_or("متجه مفقود")?)?;
                    let p3 = |p: &[f64]| [p[0], p[1], *p.get(2).unwrap_or(&0.0)];
                    Ok(Value::Vector(cross(p3(&a), p3(&b)).to_vec()))
                }
                "زاويه_بين" | "الزاويه_بين_متجهين" => {
                    let a = arg_point(vals.first().ok_or("متجه مفقود")?)?;
                    let b = arg_point(vals.get(1).ok_or("متجه مفقود")?)?;
                    let dot: f64 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
                    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
                    let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
                    if na == 0.0 || nb == 0.0 {
                        return Err("الزاوية بين متجهين غير صفريين".into());
                    }
                    Ok(Value::Num(from_rad(
                        (dot / (na * nb)).clamp(-1.0, 1.0).acos(), vars)))
                }
                "مصفوفه" => {
                    match vals.first() {
                        Some(Value::Matrix(m)) => Ok(Value::Matrix(m.clone())),
                        _ => Err("«مصفوفة» صفوفها متجهات: مصفوفة([[١، ٢]، [٣، ٤]])".into()),
                    }
                }
                "محدد" | "محدد_مصفوفه" | "المحدد" => match vals.first() {
                    Some(Value::Matrix(m)) => Ok(Value::Num(determinant(m)?)),
                    _ => Err("«محدد» يعمل على مصفوفة مربعة".into()),
                },
                "معكوس" | "معكوس_مصفوفه" | "المعكوس_الضربي" => match vals.first() {
                    Some(Value::Matrix(m)) => Ok(Value::Matrix(matrix_inverse(m)?)),
                    Some(Value::Num(n)) => {
                        if *n == 0.0 { return Err("القسمة على صفر".into()); }
                        Ok(Value::Num(1.0 / n))
                    }
                    _ => Err("«معكوس» يعمل على مصفوفة مربعة".into()),
                },
                "منقوله" | "منقول_مصفوفه" | "منقوله_المصفوفه" => match vals.first() {
                    Some(Value::Matrix(m)) => Ok(Value::Matrix(
                        (0..m[0].len()).map(|j| m.iter().map(|r| r[j]).collect())
                            .collect())),
                    _ => Err("«منقولة» تعمل على مصفوفة".into()),
                },
                "عدد_مركب" => {
                    need(2)?;
                    Ok(Value::Complex(nums[0], nums[1]))
                }
                "مرافق" => match vals.first() {
                    Some(Value::Complex(a, b)) => Ok(Value::Complex(*a, -*b)),
                    _ => Err("«مرافق» يعمل على عدد مركب".into()),
                },
                "جزء_حقيقي" => match vals.first() {
                    Some(Value::Complex(a, _)) => Ok(Value::Num(*a)),
                    Some(Value::Num(n)) => Ok(Value::Num(*n)),
                    _ => Err("«جزء_حقيقي» يعمل على عدد مركب".into()),
                },
                "جزء_تخيلي" => match vals.first() {
                    Some(Value::Complex(_, b)) => Ok(Value::Num(*b)),
                    Some(Value::Num(_)) => Ok(Value::Num(0.0)),
                    _ => Err("«جزء_تخيلي» يعمل على عدد مركب".into()),
                },
                // السعة: زاوية العدد المركب على مستوى أرجاند
                "سعه" => match vals.first() {
                    Some(Value::Complex(a, b)) =>
                        Ok(Value::Num(from_rad(b.atan2(*a), vars))),
                    _ => Err("«سعة» تعمل على عدد مركب".into()),
                },
                // ===== مكتبة «إحصاء» =====
                "متوسط" | "الوسط_الحسابي" | "وسط_حسابي" | "وسط" | "وسيط" | "منوال" | "انحراف_معياري"
                | "تباين" | "مدي" | "المدي" => {
                    let mut data = arg_list(&vals)?;
                    if data.is_empty() { return Err("قائمة بيانات فارغة".into()); }
                    let mean = data.iter().sum::<f64>() / data.len() as f64;
                    Ok(match name.as_str() {
                        "متوسط" | "الوسط_الحسابي" | "وسط_حسابي" | "وسط" => Value::Num(mean),
                        "وسيط" => {
                            data.sort_by(|a, b| a.partial_cmp(b).unwrap());
                            let n = data.len();
                            Value::Num(if n % 2 == 1 { data[n / 2] }
                                       else { (data[n / 2 - 1] + data[n / 2]) / 2.0 })
                        }
                        "منوال" => {
                            let mut best: Vec<f64> = Vec::new();
                            let mut best_n = 0usize;
                            for x in &data {
                                let c = data.iter().filter(|y| *y == x).count();
                                if c > best_n { best_n = c; best = vec![*x]; }
                                else if c == best_n && !best.contains(x) {
                                    best.push(*x);
                                }
                            }
                            if best.len() == 1 { Value::Num(best[0]) }
                            else { Value::Vector(best) }
                        }
                        "تباين" => Value::Num(data.iter()
                            .map(|x| (x - mean).powi(2)).sum::<f64>()
                            / data.len() as f64),
                        "انحراف_معياري" => Value::Num((data.iter()
                            .map(|x| (x - mean).powi(2)).sum::<f64>()
                            / data.len() as f64).sqrt()),
                        _ => Value::Num(data.iter().cloned()
                            .fold(f64::NEG_INFINITY, f64::max)
                            - data.iter().cloned().fold(f64::INFINITY, f64::min)),
                    })
                }
                "معامل_الارتباط" | "انحدار_خطي" | "خط_الانحدار" | "نقاط_تشتت" | "شكل_انتشاري" => {
                    // قائمتا س وص، أو مصفوفة نقاط صفوفها (س، ص)
                    let (xs, ys): (Vec<f64>, Vec<f64>) =
                        if let Some(Value::Matrix(rows)) = vals.first() {
                            (rows.iter().map(|r| r[0]).collect(),
                             rows.iter().map(|r| r[1]).collect())
                        } else if vals.len() >= 2 {
                            (arg_list(&vals[0..1])?, arg_list(&vals[1..2])?)
                        } else {
                            return Err("تحتاج قائمتين أو نقاطًا [[س، ص]، ...]".into());
                        };
                    if xs.len() != ys.len() || xs.is_empty() {
                        return Err("قائمتا س وص متساويتا الطول وغير فارغتين".into());
                    }
                    if name == "نقاط_تشتت" || name == "شكل_انتشاري" {
                        return Ok(Value::Shape(Box::new(Shape2D::Points(
                            xs.iter().zip(&ys).map(|(x, y)| [*x, *y]).collect()))));
                    }
                    let n = xs.len() as f64;
                    let mx = xs.iter().sum::<f64>() / n;
                    let my = ys.iter().sum::<f64>() / n;
                    let sxy: f64 = xs.iter().zip(&ys)
                        .map(|(x, y)| (x - mx) * (y - my)).sum();
                    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
                    let syy: f64 = ys.iter().map(|y| (y - my).powi(2)).sum();
                    if sxx == 0.0 {
                        return Err("كل قيم س متساوية فلا خط انحدار".into());
                    }
                    if name == "معامل_الارتباط" {
                        if syy == 0.0 {
                            return Err("كل قيم ص متساوية فلا معامل ارتباط".into());
                        }
                        Ok(Value::Num(sxy / (sxx * syy).sqrt()))
                    } else {
                        // خط الانحدار ص = م س + ب بطريقة المربعات الصغرى
                        let m = sxy / sxx;
                        let b = my - m * mx;
                        Ok(Value::Equation(
                            Expr::Var("ص".into()),
                            Expr::Binary("+".into(),
                                Box::new(Expr::Binary("×".into(),
                                    Box::new(Expr::Num(m)),
                                    Box::new(Expr::Var("س".into())))),
                                Box::new(Expr::Num(b))),
                            vars.clone(), None))
                    }
                }
                // مجسمات بدائية
                "كره" => {
                    need(1)?;
                    if nums[0] <= 0.0 { return Err("الكرة تحتاج نصف قطر موجبًا".into()); }
                    Ok(Value::Solid(Box::new(Solid::Sphere(dyn_of(&args[0], vars, funcs.as_ref())))))
                }
                "مكعب" => {
                    need(1)?;
                    let (x, y, z) = if args.len() >= 3 {
                        (dyn_of(&args[0], vars, funcs.as_ref()), dyn_of(&args[1], vars, funcs.as_ref()), dyn_of(&args[2], vars, funcs.as_ref()))
                    } else {
                        let d = dyn_of(&args[0], vars, funcs.as_ref());
                        (d.clone(), d.clone(), d)
                    };
                    Ok(Value::Solid(Box::new(Solid::Cube(x, y, z))))
                }
                "اسطوانه" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Cylinder(
                        dyn_of(&args[0], vars, funcs.as_ref()), dyn_of(&args[1], vars, funcs.as_ref())))))
                }
                "مخروط" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Cone(
                        dyn_of(&args[0], vars, funcs.as_ref()), dyn_of(&args[1], vars, funcs.as_ref())))))
                }
                "طورس" | "حلقه" => {
                    need(2)?;
                    Ok(Value::Solid(Box::new(Solid::Torus(
                        dyn_of(&args[0], vars, funcs.as_ref()), dyn_of(&args[1], vars, funcs.as_ref())))))
                }
                "مستوي" | "مستو" => {
                    // مستوى: لوح رفيع، أبعاده اختيارية (مستوى / مستوى(١٠، ٨))
                    let a = args.get(0).map(|e| dyn_of(e, vars, funcs.as_ref())).unwrap_or(Dyn::Const(10.0));
                    let b = args.get(1).map(|e| dyn_of(e, vars, funcs.as_ref())).unwrap_or(Dyn::Const(10.0));
                    Ok(Value::Solid(Box::new(Solid::Cube(a, b, Dyn::Const(0.1)))))
                }
                // أشكال رباعية بمصطلحات المنهج (مملوءة، متمركزة حول الأصل)
                "مربع" | "مستطيل" | "متوازي_اضلاع" | "معين" | "شبه_منحرف" => {
                    need(1)?;
                    let (a, b) = (nums[0], *nums.get(1).unwrap_or(&nums[0]));
                    let pts = match name.as_str() {
                        "مربع" => vec![[-a/2.0,-a/2.0],[a/2.0,-a/2.0],
                                       [a/2.0,a/2.0],[-a/2.0,a/2.0]],
                        "مستطيل" => vec![[-a/2.0,-b/2.0],[a/2.0,-b/2.0],
                                         [a/2.0,b/2.0],[-a/2.0,b/2.0]],
                        // متوازي أضلاع: القاعدة والارتفاع وإزاحة اختيارية
                        "متوازي_اضلاع" => {
                            let sh = nums.get(2).copied().unwrap_or(b * 0.4);
                            vec![[-a/2.0,-b/2.0],[a/2.0,-b/2.0],
                                 [a/2.0+sh,b/2.0],[-a/2.0+sh,b/2.0]]
                        }
                        // معين: طولا القطرين
                        "معين" => vec![[a/2.0,0.0],[0.0,b/2.0],
                                       [-a/2.0,0.0],[0.0,-b/2.0]],
                        // شبه منحرف: القاعدتان والارتفاع
                        _ => {
                            let h = nums.get(2).copied().unwrap_or(2.0);
                            vec![[-a/2.0,-h/2.0],[a/2.0,-h/2.0],
                                 [b/2.0,h/2.0],[-b/2.0,h/2.0]]
                        }
                    };
                    Ok(Value::Shape(Box::new(Shape2D::Polygon(pts, true))))
                }
                "متوازي_مستطيلات" => {
                    need(3)?;
                    Ok(Value::Solid(Box::new(Solid::Cube(
                        dyn_of(&args[0], vars, funcs.as_ref()),
                        dyn_of(&args[1], vars, funcs.as_ref()),
                        dyn_of(&args[2], vars, funcs.as_ref())))))
                }
                "خط_مستقيم" => {
                    let a = point2(&vals, 0)?;
                    let b = point2(&vals, 1)?;
                    let d = [b[0]-a[0], b[1]-a[1]];
                    let len = (d[0]*d[0]+d[1]*d[1]).sqrt().max(1e-9);
                    Ok(Value::Shape(Box::new(Shape2D::Segment(
                        [a[0]-d[0]/len*8.0, a[1]-d[1]/len*8.0],
                        [b[0]+d[0]/len*8.0, b[1]+d[1]/len*8.0]))))
                }
                // عاملي العدد ن! بمصطلح المنهج «مضروب العدد»
                "عاملي" => {
                    need(1)?;
                    if nums[0] < 0.0 || nums[0].fract() != 0.0 {
                        return Err("العاملي لعدد صحيح غير سالب".into());
                    }
                    Ok(Value::Num((1..=nums[0] as u64)
                        .map(|i| i as f64).product()))
                }
                // القانون العام لحل المعادلة التربيعية والمميز
                "مميز" => {
                    need(3)?;
                    Ok(Value::Num(nums[1]*nums[1] - 4.0*nums[0]*nums[2]))
                }
                "حل_معادله_تربيعيه" | "القانون_العام" => {
                    need(3)?;
                    let (a, b, c) = (nums[0], nums[1], nums[2]);
                    if a == 0.0 {
                        return Err("معامل س² صفر فليست معادلة تربيعية".into());
                    }
                    let disc = b*b - 4.0*a*c;
                    if disc >= 0.0 {
                        let r = disc.sqrt();
                        Ok(Value::Vector(vec![
                            (-b + r) / (2.0*a), (-b - r) / (2.0*a)]))
                    } else {
                        let r = (-disc).sqrt();
                        Ok(Value::Str(format!("{} ، {}",
                            Value::Complex(-b/(2.0*a), r/(2.0*a)).display(),
                            Value::Complex(-b/(2.0*a), -r/(2.0*a)).display())))
                    }
                }
                // المتتاليات الحسابية والهندسية: الحد العام والمجموع
                "حد_متتاليه_حسابيه" => {
                    need(3)?; // الحد الأول، الأساس، رتبة الحد
                    Ok(Value::Num(nums[0] + (nums[2]-1.0)*nums[1]))
                }
                "مجموع_متتاليه_حسابيه" => {
                    need(3)?;
                    let n = nums[2];
                    Ok(Value::Num(n/2.0 * (2.0*nums[0] + (n-1.0)*nums[1])))
                }
                "حد_متتاليه_هندسيه" => {
                    need(3)?; // الحد الأول، الأساس، رتبة الحد
                    Ok(Value::Num(nums[0] * nums[1].powf(nums[2]-1.0)))
                }
                "مجموع_متتاليه_هندسيه" => {
                    need(3)?;
                    let (a, r, n) = (nums[0], nums[1], nums[2]);
                    if (r - 1.0).abs() < 1e-12 {
                        Ok(Value::Num(a * n))
                    } else {
                        Ok(Value::Num(a * (r.powf(n) - 1.0) / (r - 1.0)))
                    }
                }
                // الصورة المثلثية/القطبية لعدد مركب: ل(جتا θ + ت جا θ)
                "صوره_مثلثيه" | "صوره_قطبيه" => {
                    match vals.first() {
                        Some(Value::Complex(re, im)) => {
                            let l = (re*re + im*im).sqrt();
                            let th = im.atan2(*re).to_degrees();
                            Ok(Value::Str(format!(
                                "{} (جتا {}° + ت جا {}°)",
                                Value::Num(l).display(), Value::Num(th).display(), Value::Num(th).display())))
                        }
                        _ => Err("الصورة المثلثية لعدد مركب".into()),
                    }
                }
                _ => {
                    if let Some(it) = interp.as_deref_mut() {
                        if let Some(v) = it.call_user(name, vals.clone())? {
                            return Ok(v);
                        }
                    }
                    let cand = vars.keys().map(|k| k.as_str())
                        .chain(BUILTIN_NAMES.iter().copied());
                    Err(match suggest(name, cand) {
                        Some(c) => format!("الدالة «{}» غير معرّفة — هل تقصد «{}»؟", name, c),
                        None => format!("الدالة «{}» غير معرّفة", name),
                    })
                }
            }
        }
        Expr::Method(obj, name, args) => {
            let funcs = interp.as_ref().map(|i| i.math_funcs.clone());
            let base = eval_expr_xyz(obj, vars, interp.as_deref_mut(), xyz)?;
            // طرق على غير المجسمات: مستطيلات ريمان، تدرج معادلة، قياس
            match (&base, name.as_str()) {
                (Value::Shape(s), "مستطيلات") => {
                    let n = match args.first() {
                        Some(a) => eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?
                            .as_num()? as usize,
                        None => return Err("«مستطيلات» تحتاج عددًا".into()),
                    };
                    return Ok(match &**s {
                        Shape2D::AreaUnder { expr, env, a, b, .. } =>
                            Value::Shape(Box::new(Shape2D::AreaUnder {
                                expr: expr.clone(), env: env.clone(),
                                a: *a, b: *b, riemann: Some(n.max(1)) })),
                        _ => return Err(
                            "«مستطيلات» للمساحة تحت المنحنى فقط".into()),
                    });
                }
                (Value::Equation(lhs, rhs, env, _), "لون") => {
                    let c = match args.first() {
                        Some(a) => eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?,
                        None => return Err("«لوّن» تحتاج لونًا أو تدرجًا".into()),
                    };
                    return Ok(match c {
                        Value::Gradient(g) => Value::Equation(
                            lhs.clone(), rhs.clone(), env.clone(), Some(g)),
                        _ => return Err(
                            "لوّن المعادلة بتدرج: حراري/طبوغرافي/بحري".into()),
                    });
                }
                (Value::Shape(s), "مساحه" | "محيط") => {
                    let (area, per) = shape_measure(s)
                        .ok_or("لا مساحة/محيط لهذا الشكل")?;
                    return Ok(Value::Num(if name == "مساحه" { area } else { per }));
                }
                (Value::Solid(s), "حجم" | "مساحه_سطحيه" | "مساحه"
                    | "مساحه_جانبيه" | "المساحه_الجانبيه"
                    | "مساحه_كليه" | "المساحه_الكليه") => {
                    let (vol, surf, lat) = solid_measure(s)
                        .ok_or("لا صيغة قياس مغلقة لهذا المجسّم")?;
                    return Ok(Value::Num(match name.as_str() {
                        "حجم" => vol,
                        "مساحه_جانبيه" | "المساحه_الجانبيه" => lat.ok_or(
                            "لا مساحة جانبية لهذا المجسّم في المنهج                              (الكرة والحلقة)؛ استخدم مساحة_كلية")?,
                        _ => surf,
                    }));
                }
                _ => {}
            }
            let solid = match base {
                Value::Solid(s) => *s,
                _ => return Err(format!("الطريقة «{}» تعمل على مجسّم", name)),
            };
            match name.as_str() {
                "حرك" | "انسحب" => {
                    let mut t = [Dyn::Const(0.0), Dyn::Const(0.0), Dyn::Const(0.0)];
                    for (i, a) in args.iter().take(3).enumerate() {
                        eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                        t[i] = dyn_of(a, vars, funcs.as_ref());
                    }
                    Ok(Value::Solid(Box::new(Solid::Translate(Box::new(solid), t))))
                }
                "دور" | "ادر" => {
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
                            // SDF يعمل بالراديان دائمًا: في وضع الدرجات نحوّل
                            let a2 = if angles_degrees(vars) {
                                Expr::Binary("×".into(), Box::new(a.clone()),
                                    Box::new(Expr::Num(std::f64::consts::PI / 180.0)))
                            } else { a.clone() };
                            dyn_of(&a2, vars, funcs.as_ref())
                        }
                        None => return Err("«دوّر» تحتاج زاوية".into()),
                    };
                    Ok(Value::Solid(Box::new(Solid::Rotate(Box::new(solid), axis, angle))))
                }
                "كبر" => {
                    let f = match args.first() {
                        Some(a) => {
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                            dyn_of(a, vars, funcs.as_ref())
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
                "شفافيه" => {
                    let a = match args.first() {
                        Some(a) => {
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                            dyn_of(a, vars, funcs.as_ref())
                        }
                        None => return Err("«شفافية» تحتاج درجة عتامة ٠..١".into()),
                    };
                    Ok(Value::Solid(Box::new(
                        Solid::Transparent(Box::new(solid), a))))
                }
                "مقطع" => {
                    let axis = match args.first() {
                        Some(Expr::Var(n)) if n == "س" => 0,
                        Some(Expr::Var(n)) if n == "ص" => 1,
                        Some(Expr::Var(n)) if n == "ع" => 2,
                        _ => return Err("«مقطع» يحتاج محورًا: س أو ص أو ع".into()),
                    };
                    let at = match args.get(1) {
                        Some(a) => {
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?.as_num()?;
                            dyn_of(a, vars, funcs.as_ref())
                        }
                        None => return Err("«مقطع» يحتاج قيمة مستوى القطع".into()),
                    };
                    Ok(Value::Solid(Box::new(
                        Solid::Section(Box::new(solid), axis, at))))
                }
                "انعكس" => {
                    let axis = match args.first() {
                        Some(Expr::Var(n)) if n == "س" => 0,
                        Some(Expr::Var(n)) if n == "ص" => 1,
                        Some(Expr::Var(n)) if n == "ع" => 2,
                        _ => return Err("«انعكس» يحتاج محورًا: س أو ص أو ع".into()),
                    };
                    Ok(Value::Solid(Box::new(
                        Solid::Reflect(Box::new(solid), axis))))
                }
                _ => Err(match suggest(name, ["حرك", "انسحب", "دور", "ادر", "كبر", "لون", "شفافيه", "مقطع", "مستطيلات", "انعكس"].iter().copied()) {
                    Some(c) => format!("الطريقة «{}» غير معروفة — هل تقصد «{}»؟", name, c),
                    None => format!("الطريقة «{}» غير معروفة", name),
                }),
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
    fn blend(&mut self, x: i32, y: i32, c: Rgb, alpha: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            for k in 0..3 {
                self.px[i][k] = (self.px[i][k] as f64 * (1.0 - alpha)
                    + c[k] as f64 * alpha) as u8;
            }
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
            // أشكال مكتبة «هندسة» و«إحصاء» و«تحليل» في المستوى
            Drawn::Shape(shape, color) => {
                let seg = |cv: &mut Canvas, a: [f64; 2], b: [f64; 2]| {
                    let (x0, y0) = to_px(a[0], a[1]);
                    let (x1, y1) = to_px(b[0], b[1]);
                    cv.line(x0, y0, x1, y1, *color, 2.0);
                };
                match shape {
                    Shape2D::Segment(a, b) => {
                        seg(cv, *a, *b);
                        for p in [a, b] {
                            let (x, y) = to_px(p[0], p[1]);
                            cv.disc(x, y, 4.0, *color);
                        }
                    }
                    Shape2D::Ray(a, dir) => {
                        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt()
                            .max(1e-9);
                        let end = [a[0] + dir[0] / len * range * 1.5,
                                   a[1] + dir[1] / len * range * 1.5];
                        seg(cv, *a, end);
                        let (x, y) = to_px(a[0], a[1]);
                        cv.disc(x, y, 4.0, *color);
                    }
                    Shape2D::Polygon(pts, filled) => {
                        if *filled && pts.len() >= 3 {
                            // تعبئة شفافة بفحص نقطة داخل المضلع
                            let min_x = pts.iter().map(|p| p[0])
                                .fold(f64::INFINITY, f64::min);
                            let max_x = pts.iter().map(|p| p[0])
                                .fold(f64::NEG_INFINITY, f64::max);
                            let min_y = pts.iter().map(|p| p[1])
                                .fold(f64::INFINITY, f64::min);
                            let max_y = pts.iter().map(|p| p[1])
                                .fold(f64::NEG_INFINITY, f64::max);
                            let (px0, py1) = to_px(min_x, min_y);
                            let (px1, py0) = to_px(max_x, max_y);
                            for py in (py0 as i32).max(0)..=(py1 as i32) {
                                for px in (px0 as i32).max(0)..=(px1 as i32) {
                                    let s = (px as f64 - cx) / scale;
                                    let p = (cy - py as f64) / scale;
                                    let mut inside = false;
                                    for i in 0..pts.len() {
                                        let (x0, y0) = (pts[i][0], pts[i][1]);
                                        let (x1, y1) = (pts[(i + 1) % pts.len()][0],
                                                        pts[(i + 1) % pts.len()][1]);
                                        if (y0 > p) != (y1 > p)
                                            && s < (x1 - x0) * (p - y0) / (y1 - y0) + x0 {
                                            inside = !inside;
                                        }
                                    }
                                    if inside { cv.blend(px, py, *color, 0.30); }
                                }
                            }
                        }
                        for i in 0..pts.len() {
                            seg(cv, pts[i], pts[(i + 1) % pts.len()]);
                        }
                    }
                    Shape2D::Points(pts) => {
                        for p in pts {
                            let (x, y) = to_px(p[0], p[1]);
                            cv.disc(x, y, 5.0, *color);
                        }
                    }
                    Shape2D::Circle(center, r) => {
                        let mut prev: Option<(f64, f64)> = None;
                        for i in 0..=180 {
                            let th = 2.0 * std::f64::consts::PI * i as f64 / 180.0;
                            let pt = to_px(center[0] + r * th.cos(),
                                           center[1] + r * th.sin());
                            if let Some(q) = prev {
                                cv.line(q.0, q.1, pt.0, pt.1, *color, 2.0);
                            }
                            prev = Some(pt);
                        }
                    }
                    Shape2D::AreaUnder { expr, env, a, b, riemann } => {
                        // تظليل بين المنحنى ومحور السينات، أو مستطيلات ريمان
                        let cols = 400usize;
                        for i in 0..cols {
                            let x = a + (b - a) * (i as f64 + 0.5) / cols as f64;
                            let fx = match riemann {
                                Some(n) => {
                                    let w = (b - a) / *n as f64;
                                    let mid = a + ((x - a) / w).floor() * w + w / 2.0;
                                    eval_at(expr, env, mid, 0.0, 0.0)
                                }
                                None => eval_at(expr, env, x, 0.0, 0.0),
                            };
                            if fx.is_nan() { continue; }
                            let (px, py_top) = to_px(x, fx.max(0.0));
                            let (_, py_bot) = to_px(x, fx.min(0.0));
                            for py in (py_top as i32)..=(py_bot as i32) {
                                cv.blend(px as i32, py, *color, 0.40);
                            }
                        }
                        if let Some(n) = riemann {
                            let w = (b - a) / *n as f64;
                            for i in 0..*n {
                                let x0 = a + w * i as f64;
                                let fx = eval_at(expr, env, x0 + w / 2.0, 0.0, 0.0);
                                if fx.is_nan() { continue; }
                                seg(cv, [x0, 0.0], [x0, fx]);
                                seg(cv, [x0, fx], [x0 + w, fx]);
                                seg(cv, [x0 + w, fx], [x0 + w, 0.0]);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------- SDF ثلاثي الأبعاد ----------
/// مسافة موقعة لمضلع منتظم (قاعدة المنشور/الهرم) — صيغة iq
fn sd_regular_polygon(p: [f64; 2], r: f64, n: usize) -> f64 {
    let an = std::f64::consts::PI / n as f64;
    let acs = [an.cos(), an.sin()];
    let bn = ((p[0].atan2(p[1]) % (2.0 * an)) + 2.0 * an) % (2.0 * an) - an;
    let len = (p[0] * p[0] + p[1] * p[1]).sqrt();
    let mut q = [len * bn.cos(), (len * bn.sin()).abs()];
    q[0] -= r * acs[0];
    q[1] -= r * acs[1];
    q[1] += (-q[1]).clamp(0.0, r * acs[1]);
    (q[0] * q[0] + q[1] * q[1]).sqrt() * if q[0] < 0.0 { -1.0 } else { 1.0 }
}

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
            // مخروط قمته لأعلى: SDF دقيق capped cone (نصف الارتفاع hh،
            // نصف قطر القاعدة r والقمة صفر)
            let (r, hh) = (r.val(), h.val() / 2.0);
            let q = [(p[0]*p[0] + p[1]*p[1]).sqrt(), p[2]];
            let k1 = [0.0, hh];
            let k2 = [-r, 2.0 * hh];
            let ca = [q[0] - q[0].min(if q[1] < 0.0 { r } else { 0.0 }),
                      q[1].abs() - hh];
            let t = (((k1[0]-q[0])*k2[0] + (k1[1]-q[1])*k2[1])
                / (k2[0]*k2[0] + k2[1]*k2[1]).max(1e-12)).clamp(0.0, 1.0);
            let cb = [q[0] - k1[0] + k2[0]*t, q[1] - k1[1] + k2[1]*t];
            let sign = if cb[0] < 0.0 && ca[1] < 0.0 { -1.0 } else { 1.0 };
            (sign * (ca[0]*ca[0] + ca[1]*ca[1])
                .min(cb[0]*cb[0] + cb[1]*cb[1]).sqrt(), base_color)
        }
        Solid::Torus(big_r, small_r) => {
            let qx = (p[0]*p[0] + p[1]*p[1]).sqrt() - big_r.val();
            ((qx*qx + p[2]*p[2]).sqrt() - small_r.val(), base_color)
        }
        Solid::Prism(n, r, h) => {
            let d2 = sd_regular_polygon([p[0], p[1]], r.val(), *n);
            let dz = p[2].abs() - h.val() / 2.0;
            (((d2.max(0.0)).powi(2) + dz.max(0.0).powi(2)).sqrt()
                + d2.max(dz).min(0.0), base_color)
        }
        Solid::Pyramid(n, r, h) => {
            let (r, h) = (r.val(), h.val());
            let t = ((p[2] + h / 2.0) / h).clamp(0.0, 1.0);
            let radius_at = (r * (1.0 - t)).max(0.001);
            let apothem = r * (std::f64::consts::PI / *n as f64).cos();
            let side = sd_regular_polygon([p[0], p[1]], radius_at, *n)
                * (h / (h * h + apothem * apothem).sqrt());
            (side.max(p[2] - h / 2.0).max(-h / 2.0 - p[2]), base_color)
        }
        Solid::Arrow(a, b) => {
            let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let pa = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            let t = ((pa[0]*ba[0] + pa[1]*ba[1] + pa[2]*ba[2])
                / (ba[0]*ba[0] + ba[1]*ba[1] + ba[2]*ba[2]).max(1e-9))
                .clamp(0.0, 1.0);
            let radius = if t < 0.75 { 0.07 }
                else { 0.26 * (1.0 - (t - 0.75) / 0.25) };
            let d = [pa[0] - ba[0] * t, pa[1] - ba[1] * t, pa[2] - ba[2] * t];
            ((d[0]*d[0] + d[1]*d[1] + d[2]*d[2]).sqrt() - radius, base_color)
        }
        Solid::Transparent(child, alpha) => {
            let (d, c) = sdf_solid(child, p, base_color);
            let a = alpha.val().clamp(0.0, 1.0);
            // تقريب الشفافية بمزج اللون نحو لون سماوي فاتح (لا ترتيب عمق)
            (d, [0, 1, 2].map(|i| (c[i] as f64 * a
                + [191.0, 209.0, 235.0][i] * (1.0 - a)) as u8))
        }
        Solid::Section(child, axis, at) => {
            let (d, c) = sdf_solid(child, p, base_color);
            let cut = p[*axis] - at.val();
            let col = if cut.abs() < 0.03 && d < 0.0 { [255, 140, 26] } else { c };
            (d.max(cut), col)
        }
        Solid::Reflect(child, axis) => {
            let mut q = p;
            q[*axis] = -q[*axis];
            sdf_solid(child, q, base_color)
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

/// تدرجات مكتبة «ألوان»: ارتفاع/حراري/طبوغرافي (بخطوط كنتور)/بحري
fn gradient_rgb(f: f64, g: Gradient) -> Rgb {
    let t = ((f + 2.0) / 4.0).clamp(0.0, 1.0);
    let stops: &[(f64, [f64; 3])] = match g {
        Gradient::Height => return height_rgb(f),
        Gradient::Thermal => &[(0.0, [0.0, 0.0, 0.0]), (0.35, [204.0, 26.0, 0.0]),
            (0.6, [255.0, 128.0, 0.0]), (0.85, [255.0, 230.0, 26.0]),
            (1.0, [255.0, 255.0, 255.0])],
        Gradient::Topographic => &[(0.0, [26.0, 128.0, 51.0]),
            (0.4, [140.0, 204.0, 77.0]), (0.65, [230.0, 204.0, 128.0]),
            (0.85, [153.0, 102.0, 51.0]), (1.0, [255.0, 255.0, 255.0])],
        Gradient::Marine => &[(0.0, [0.0, 26.0, 102.0]),
            (0.4, [0.0, 102.0, 204.0]), (0.75, [51.0, 204.0, 230.0]),
            (1.0, [242.0, 255.0, 255.0])],
    };
    let mut col = [255u8; 3];
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let k = (t - w[0].0) / (w[1].0 - w[0].0);
            col = [0, 1, 2].map(|i| (w[0].1[i] + (w[1].1[i] - w[0].1[i]) * k) as u8);
            break;
        }
    }
    if g == Gradient::Topographic {
        // خطوط كنتور عند مستويات ارتفاع صحيحة
        let frac = (f - f.floor()).abs();
        if frac.min(1.0 - frac) < 0.04 {
            col = col.map(|c| (c as f64 * 0.55) as u8);
        }
    }
    col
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

/// include_2d=false في المنظور المنقسم: لوحة 3D للمجسمات فقط ولوحة 2D
/// للمنحنيات فقط، فلا تتسرب المنحنيات أنابيبَ منقطة فوق المجسمات.
fn scene_sdf(scene: &Scene, p: [f64; 3], include_2d: bool) -> (f64, Rgb) {
    let mut best = (f64::INFINITY, [200, 200, 200]);
    for drawn in &scene.drawn {
        if !include_2d && !drawn_is_3d(drawn) { continue; }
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
                        // مسافة حقيقية تقريبًا: القسمة على |∇f| حتى لا
                        // يتغير سمك السطح ولا يقفز الشعاع فوقه عند الميل
                        let e = 0.02;
                        let fx = (eval_at(expr, env, p[0] + e, p[1], 0.0) - f) / e;
                        let fy = (eval_at(expr, env, p[0], p[1] + e, 0.0) - f) / e;
                        let grad = (1.0 + fx * fx + fy * fy).sqrt();
                        let edge = (p[0].abs() - 3.2).max(p[1].abs() - 3.2);
                        let d = ((p[2] - f).abs() / grad - 0.035).max(edge);
                        (d, match gradient {
                            Some(g) => gradient_rgb(f, *g),
                            None => *color,
                        })
                    }
                }
            }
            Drawn::Implicit3D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], p[1], p[2]);
                if f.is_nan() { (f64::INFINITY, *color) }
                else {
                    // |f|/|∇f|: معامل ثابت كان يجعل الشعاع يقفز فوق
                    // القشرة بعيدًا عنها فتظهر منقطة أو تختفي
                    let e = 0.02;
                    let gx = (eval_at(expr, env, p[0] + e, p[1], p[2]) - f) / e;
                    let gy = (eval_at(expr, env, p[0], p[1] + e, p[2]) - f) / e;
                    let gz = (eval_at(expr, env, p[0], p[1], p[2] + e) - f) / e;
                    let grad = (gx*gx + gy*gy + gz*gz).sqrt().max(1e-6);
                    (f.abs() / grad - 0.02, *color)
                }
            }
            Drawn::Curve2D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], 0.0, 0.0);
                if f.is_nan() { (f64::INFINITY, *color) }
                else {
                    let e = 0.02;
                    let df = (eval_at(expr, env, p[0] + e, 0.0, 0.0) - f) / e;
                    let dy = (p[1] - f) / (1.0 + df * df).sqrt();
                    ((dy * dy + p[2] * p[2]).sqrt() - 0.045, *color)
                }
            }
            Drawn::Implicit2D { expr, env, color } => {
                let f = eval_at(expr, env, p[0], p[1], 0.0);
                if f.is_nan() { (f64::INFINITY, *color) }
                else {
                    let e = 0.02;
                    let gx = (eval_at(expr, env, p[0] + e, p[1], 0.0) - f) / e;
                    let gy = (eval_at(expr, env, p[0], p[1] + e, 0.0) - f) / e;
                    let d2 = f.abs() / (gx*gx + gy*gy).sqrt().max(1e-6);
                    ((d2 * d2 + p[2] * p[2]).sqrt() - 0.045, *color)
                }
            }
            Drawn::Polar { expr, env, color } => {
                let th = p[1].atan2(p[0]);
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let f = eval_at(expr, env, th, 0.0, 0.0);
                let f2 = eval_at(expr, env, th + 2.0 * std::f64::consts::PI, 0.0, 0.0);
                let e = 0.01;
                let df = (eval_at(expr, env, th + e, 0.0, 0.0) - f) / e;
                let norm = (1.0 + (df / r.max(0.05)).powi(2)).sqrt();
                let d = (r - f).abs().min((r - f2).abs()) / norm;
                if d.is_nan() { (f64::INFINITY, *color) }
                else { ((d * d + p[2] * p[2]).sqrt() - 0.045, *color) }
            }
            // أشكال 2D كأنابيب/صفائح على مستوي ع=0 في مشهد ثلاثي
            Drawn::Shape(shape, color) => {
                let seg_d = |a: [f64; 2], b: [f64; 2]| {
                    let ba = [b[0] - a[0], b[1] - a[1]];
                    let pa = [p[0] - a[0], p[1] - a[1]];
                    let t = ((pa[0] * ba[0] + pa[1] * ba[1])
                        / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-9)).clamp(0.0, 1.0);
                    ((pa[0] - ba[0] * t).powi(2) + (pa[1] - ba[1] * t).powi(2)).sqrt()
                };
                let d2 = match shape {
                    Shape2D::Segment(a, b) => seg_d(*a, *b),
                    Shape2D::Ray(a, dir) => {
                        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-9);
                        seg_d(*a, [a[0] + dir[0] / len * 8.0, a[1] + dir[1] / len * 8.0])
                    }
                    Shape2D::Polygon(pts, _) => (0..pts.len())
                        .map(|i| seg_d(pts[i], pts[(i + 1) % pts.len()]))
                        .fold(f64::INFINITY, f64::min),
                    Shape2D::Points(pts) => pts.iter()
                        .map(|q| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() - 0.09)
                        .fold(f64::INFINITY, f64::min),
                    Shape2D::Circle(c, r) =>
                        (((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt() - r).abs(),
                    Shape2D::AreaUnder { expr, env, a, b, .. } => {
                        let f = eval_at(expr, env, p[0], 0.0, 0.0);
                        if f.is_nan() { f64::INFINITY } else {
                            let lo = f.min(0.0);
                            let hi = f.max(0.0);
                            (lo - p[1]).max(p[1] - hi)
                                .max(a - p[0]).max(p[0] - b)
                        }
                    }
                };
                let filled = matches!(shape,
                    Shape2D::Polygon(_, true) | Shape2D::Points(_)
                    | Shape2D::AreaUnder { .. });
                let d = if filled {
                    d2.max(p[2].abs() - 0.02)
                } else {
                    (d2 * d2 + p[2] * p[2]).sqrt() - 0.045
                };
                (d, *color)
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
fn render_3d(cv: &mut Canvas, scene: &Scene, ox: usize, oy: usize, w: usize, h: usize,
             include_2d: bool) {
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
                    let (d, c) = scene_sdf(scene, p, include_2d);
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
                        scene_sdf(scene, [p[0]+e, p[1], p[2]], include_2d).0
                            - scene_sdf(scene, [p[0]-e, p[1], p[2]], include_2d).0,
                        scene_sdf(scene, [p[0], p[1]+e, p[2]], include_2d).0
                            - scene_sdf(scene, [p[0], p[1]-e, p[2]], include_2d).0,
                        scene_sdf(scene, [p[0], p[1], p[2]+e], include_2d).0
                            - scene_sdf(scene, [p[0], p[1], p[2]-e], include_2d).0,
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
    // لوحة كاملة بالمنظور الفعّال؛ المنقسم: 2D يمينًا و3D يسارًا (RTL)
    let mut cv = Canvas::new(1280, 760, [16, 20, 34]);
    match scene_effective_view(scene) {
        ViewKind::ThreeD => render_3d(&mut cv, scene, 0, 0, 1280, 760, true),
        ViewKind::TwoD => render_2d(&mut cv, scene, 0, 0, 1280, 760),
        ViewKind::Split => {
            render_3d(&mut cv, scene, 0, 0, 640, 760, false);
            render_2d(&mut cv, scene, 640, 0, 640, 760);
            cv.rect(638, 0, 642, 760, [212, 160, 32]);
        }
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
            "درجه" => if angles_degrees(env) {
                format!("({})", expr_shader(a, env, lang, sliders)?)
            } else {
                format!("({} * 0.017453292519943295)", expr_shader(a, env, lang, sliders)?)
            },
            "راديان" => if angles_degrees(env) {
                format!("({} * 57.29577951308232)", expr_shader(a, env, lang, sliders)?)
            } else {
                format!("({})", expr_shader(a, env, lang, sliders)?)
            },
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
                "قا" => "sec", "قتا" => "csc", "ظتا" => "cot",
                "قوس_جا" | "جا_عكسيه" | "معكوس_جا" => "asin", "قوس_جتا" | "جتا_عكسيه" | "معكوس_جتا" => "acos",
                "قوس_ظا" | "ظا_عكسيه" | "معكوس_ظا" => "atan",
                "جذر" | "sqrt" => "sqrt", "لو" | "log" => "log10",
                "لو_ه" | "ln" => "log",
                "مطلق" | "مقياس" | "abs" => "abs", "اس" | "اسي" | "exp" => "exp",
                _ => return Err(format!(
                    "الدالة «{}» لا تُرسم على GPU بعد (المدمجة فقط)", name)),
            };
            if args.len() != 1 {
                return Err(format!("«{}» تحتاج معاملًا واحدًا للرسم", name));
            }
            // حماية مجال التعريف من NaN الذي يفسد الشيدر كله
            let a = expr_shader(&args[0], env, lang, sliders)?;
            let deg = angles_degrees(env);
            match f {
                "sqrt" => format!("sqrt(max({}, 0.0))", a),
                "log" => format!("log(max({}, 1e-12))", a),
                "asin" | "acos" => if deg {
                    format!("({}(clamp({}, -1.0, 1.0)) * 57.29577951308232)", f, a)
                } else {
                    format!("{}(clamp({}, -1.0, 1.0))", f, a)
                },
                "atan" => if deg {
                    format!("(atan({}) * 57.29577951308232)", a)
                } else { format!("atan({})", a) },
                "sec" | "csc" | "cot" => {
                    let inner = if deg { format!("{} * 0.017453292519943295", a) } else { a };
                    let base = match f { "sec" => "cos", "csc" => "sin", _ => "tan" };
                    format!("(1.0 / {}({}))", base, inner)
                },
                "log10" => format!("(log(max({}, 1e-12)) / 2.302585092994046)", a),
                "sin" | "cos" | "tan" => if deg {
                    format!("{}({} * 0.017453292519943295)", f, a)
                } else { format!("{}({})", f, a) },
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
            Solid::Cone(r, h) => format!(
                "return {};",
                v4(&format!("sdCone(p, {}, {}), {}",
                    r.shader(lang, sliders)?, h.shader(lang, sliders)?, col))),
            Solid::Torus(big, small) => format!(
                "{d2} q = {qq}; \
                 return {ret};",
                qq = v2(&format!("length(p.xy) - {}, p.z", big.shader(lang, sliders)?)),
                ret = v4(&format!("length(q) - {}, {}", small.shader(lang, sliders)?, col))),
            Solid::Prism(n, r, h) => format!(
                "{df} d2 = sdPoly(p.xy, {rs}, {nf}); \
                 {df} dz = abs(p.z) - {hs}/2.0; \
                 return {ret};",
                rs = r.shader(lang, sliders)?, hs = h.shader(lang, sliders)?,
                nf = glsl_num(*n as f64),
                ret = v4(&format!(
                    "length({mx}) + min(max(d2, dz), 0.0), {col}",
                    mx = v2("max(d2, 0.0), max(dz, 0.0)")))),
            Solid::Pyramid(n, r, h) => {
                let (rs, hs) = (r.shader(lang, sliders)?, h.shader(lang, sliders)?);
                let apothem = format!("({rs} * {})",
                    glsl_num((std::f64::consts::PI / *n as f64).cos()));
                format!(
                "{df} t = clamp((p.z + {hs}/2.0) / {hs}, 0.0, 1.0); \
                 {df} side = sdPoly(p.xy, max({rs} * (1.0 - t), 0.001), {nf}) \
                     * ({hs} / sqrt({hs}*{hs} + {apothem}*{apothem})); \
                 {df} d = max(side, max(p.z - {hs}/2.0, -{hs}/2.0 - p.z)); \
                 return {ret};",
                nf = glsl_num(*n as f64),
                ret = v4(&format!("d, {}", col)))
            }
            Solid::Arrow(a, b) => {
                let (va, vb) = (v3(&format!("{},{},{}",
                        glsl_num(a[0]), glsl_num(a[1]), glsl_num(a[2]))),
                    v3(&format!("{},{},{}",
                        glsl_num(b[0]), glsl_num(b[1]), glsl_num(b[2]))));
                let (d3m, dfm) = (lang.decl("vec3", false), lang.decl("float", false));
                format!(
                "{d3m} ba = {vb} - {va}; {d3m} pa = p - {va}; \
                 {dfm} t = clamp(dot(pa, ba) / max(dot(ba, ba), 0.000000001), 0.0, 1.0); \
                 {dfm} rad = {pick}; \
                 return {ret};",
                pick = lang.pick("t < 0.75", "0.07",
                    "0.26 * (1.0 - (t - 0.75) / 0.25)"),
                ret = v4(&format!("length(pa - ba * t) - rad, {}", col)))
            }
            Solid::Transparent(child, alpha) => {
                let c = self.solid(child, base, sliders)?;
                let a = alpha.shader(lang, sliders)?;
                format!("{d4} r = {}(p); return {};",
                    c, v4(&format!("r.x, mix({}, r.yzw, clamp({}, 0.0, 1.0))",
                        v3("0.75, 0.82, 0.92"), a)))
            }
            Solid::Section(child, axis, at) => {
                let c = self.solid(child, base, sliders)?;
                let coord = ["p.x", "p.y", "p.z"][*axis];
                let ats = at.shader(lang, sliders)?;
                format!("{d4} r = {}(p); {df} cut = {} - {}; return {};",
                    c, coord, ats,
                    v4(&format!("max(r.x, cut), {}",
                        lang.pick("abs(cut) < 0.03 && r.x < 0.0",
                            &v3("1.0, 0.55, 0.10"), "r.yzw"))))
            }
            Solid::Reflect(child, axis) => {
                let c = self.solid(child, base, sliders)?;
                let q = match axis {
                    0 => "-p.x, p.y, p.z",
                    1 => "p.x, -p.y, p.z",
                    _ => "p.x, p.y, -p.z",
                };
                format!("return {}({});", c, v3(q))
            }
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
    scene_shader_view(scene, lang, scene_view_kind(scene))
}

/// شيدر لمنظور واحد فعّال: الدالة غير المستعملة تُستبدل بجسم فارغ، فلا يدفع
/// جهاز ضعيف (أو SwiftShader) كلفة Raymarching في منظور 2D ولا العكس.
fn scene_shader_view(scene: &Scene, lang: ShaderLang, view: ViewKind)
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
                let col = match gradient {
                    Some(Gradient::Height) => "heightColor(f)".to_string(),
                    Some(g) => format!("heightColorMode(f, {})", glsl_num(g.mode())),
                    None => shader_color(*color, lang),
                };
                // مسافة مقسومة على |∇f| بمشتقات عددية: سمك ثابت
                // وشعاع لا يقفز فوق السطح عند الميل الحاد
                // إزاحة الإحداثي داخل التعبير نفسه: بلا تعديل P
                // (معامل WGSL ثابت، والتظليل مخاطرة ترجمة)
                let (ex, ey) = (e.replace("P.x", "(P.x + 0.02)"),
                                e.replace("P.y", "(P.y + 0.02)"));
                let grad = format!(
                    "{df} gfx = (({ex}) - f) / 0.02; \
                     {df} gfy = (({ey}) - f) / 0.02; ");
                sdf_terms.push(format!(
                    "{{ {df} f = {e}; {grad} \
                     {df} edge = max(abs(P.x) - 3.2, abs(P.y) - 3.2); \
                     {df} d = max(abs(P.z - f) / sqrt(1.0 + gfx*gfx + gfy*gfy) - 0.035, edge); \
                     if (abs(P.x) < 4.2 && abs(P.y) < 4.2) {{ \
                     best = nearer(best, {ret}); }} }}",
                    ret = v4(&format!("d, {}", col))));
            }
            Drawn::Implicit3D { expr, env, color } => {
                let e = expr_shader(expr, env, lang, &scene.sliders)?;
                let (ex, ey, ez) = (e.replace("P.x", "(P.x + 0.02)"),
                                    e.replace("P.y", "(P.y + 0.02)"),
                                    e.replace("P.z", "(P.z + 0.02)"));
                let grad = format!(
                    "{df} gx = (({ex}) - f) / 0.02; \
                     {df} gy = (({ey}) - f) / 0.02; \
                     {df} gz = (({ez}) - f) / 0.02; ");
                sdf_terms.push(format!(
                    "{{ {df} f = {e}; {grad} \
                     {df} d = abs(f) / max(sqrt(gx*gx + gy*gy + gz*gz), 0.000001) - 0.02; \
                     best = nearer(best, {ret}); }}",
                    ret = v4(&format!("d, {}", shader_color(*color, lang)))));
            }
            Drawn::Curve2D { .. } | Drawn::Implicit2D { .. } | Drawn::Polar { .. }
            | Drawn::Shape(..) => {
                // جسم دالة المنحنى f(q): صفرها هو المنحنى نفسه،
                // وللأشكال المملوءة سالبها داخل الشكل
                let filled = matches!(drawn, Drawn::Shape(
                    Shape2D::Polygon(_, true) | Shape2D::Points(_)
                    | Shape2D::AreaUnder { .. }, _));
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
                    Drawn::Shape(shape, color) => {
                        let v2 = |a: &str| lang.vec(2, a);
                        let pt = |p: &[f64; 2]| v2(&format!("{}, {}",
                            glsl_num(p[0]), glsl_num(p[1])));
                        let seg = |a: &[f64; 2], b: &[f64; 2]| format!(
                            "segDist(q, {}, {})", pt(a), pt(b));
                        let body = match shape {
                            Shape2D::Segment(a, b) =>
                                format!("return {};", seg(a, b)),
                            Shape2D::Ray(a, dir) => {
                                let len = (dir[0] * dir[0] + dir[1] * dir[1])
                                    .sqrt().max(1e-9);
                                let end = [a[0] + dir[0] / len * 10.0,
                                           a[1] + dir[1] / len * 10.0];
                                format!("return {};", seg(a, &end))
                            }
                            Shape2D::Polygon(pts, filled) => {
                                let dists: Vec<String> = (0..pts.len())
                                    .map(|i| seg(&pts[i], &pts[(i + 1) % pts.len()]))
                                    .collect();
                                let d = dists.iter().skip(1).fold(
                                    dists[0].clone(),
                                    |acc, x| format!("min({}, {})", acc, x));
                                if *filled {
                                    // إشارة الداخل بعدّ تقاطعات شعاع أفقي
                                    let (dfm, d2m) = (lang.decl("float", true),
                                                      lang.decl("vec2", false));
                                    let mut code = format!(
                                        "{dfm} sd = {d}; {dfm} sgn = 1.0; ");
                                    for i in 0..pts.len() {
                                        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                                        code += &format!(
                                            "{{ {d2m} A = {}; {d2m} B = {}; \
                                             if ((A.y > q.y) != (B.y > q.y) && \
                                             q.x < (B.x - A.x) * (q.y - A.y) / (B.y - A.y) + A.x) \
                                             {{ sgn = -sgn; }} }} ",
                                            pt(&a), pt(&b));
                                    }
                                    code + "return sd * sgn;"
                                } else {
                                    format!("return {};", d)
                                }
                            }
                            Shape2D::Points(pts) => {
                                let dists: Vec<String> = pts.iter()
                                    .map(|p| format!("length(q - {}) - 0.09", pt(p)))
                                    .collect();
                                let d = dists.iter().skip(1).fold(
                                    dists[0].clone(),
                                    |acc, x| format!("min({}, {})", acc, x));
                                format!("return {};", d)
                            }
                            Shape2D::Circle(c, r) => format!(
                                "return abs(length(q - {}) - {});",
                                pt(c), glsl_num(*r)),
                            Shape2D::AreaUnder { expr, env, a, b, riemann } => {
                                let e = expr_shader(expr, env, lang, &scene.sliders)?;
                                let (d3m, dfm) = (lang.decl("vec3", true),
                                                  lang.decl("float", false));
                                let fx = match riemann {
                                    Some(n) => {
                                        let w = (b - a) / *n as f64;
                                        format!(
                                            "{dfm} rw = {}; \
                                             {dfm} xi = {} + clamp(floor((q.x - {}) / rw), 0.0, {}) * rw + rw * 0.5; \
                                             {d3m} P = {}; {dfm} fx = {e}; ",
                                            glsl_num(w), glsl_num(*a), glsl_num(*a),
                                            glsl_num((*n - 1) as f64),
                                            v3("xi, 0.0, 0.0"))
                                    }
                                    None => format!(
                                        "{d3m} P = {}; {dfm} fx = {e}; ",
                                        v3("q.x, 0.0, 0.0")),
                                };
                                format!(
                                    "{fx}{dfm} lo = min(0.0, fx); {dfm} hi = max(0.0, fx); \
                                     return max(max(lo - q.y, q.y - hi), \
                                                max({} - q.x, q.x - {}));",
                                    glsl_num(*a), glsl_num(*b))
                            }
                        };
                        (body, *color)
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
                        if filled {
                            curve_lines.push(format!(
                                "{{ float f = {name}(q); \
                                 float a = 1.0 - smoothstep(-fwidth(f), fwidth(f), f); \
                                 col = mix(col, {c}, a * 0.45); \
                                 col = blendCurve(col, f, {c}); }}"));
                        } else {
                            curve_lines.push(format!(
                                "{{ float f = {name}(q); col = blendCurve(col, f, {c}); }}"));
                        }
                        if view != ViewKind::Split { sdf_terms.push(if filled {
                            format!(
                            "{{ vec2 q2 = P.xy; float f = {name}(q2); \
                             float d = max(f, abs(P.z) - 0.02); \
                             best = nearer(best, vec4(d, {c})); }}")
                        } else {
                            format!(
                            "{{ vec2 q2 = P.xy; float f = {name}(q2); \
                             float e = 0.01; \
                             vec2 g = vec2({name}(q2 + vec2(e, 0.0)) - f, \
                                            {name}(q2 + vec2(0.0, e)) - f) / e; \
                             float d2 = abs(f) / max(length(g), 0.001); \
                             float d = sqrt(d2 * d2 + P.z * P.z) - 0.045; \
                             best = nearer(best, vec4(d, {c})); }}")
                        }); }
                    }
                    ShaderLang::Wgsl => {
                        if filled {
                            curve_lines.push(format!(
                                "{{ let f = {name}(q); \
                                 let g = vec2<f32>({name}(q + vec2<f32>(dq, 0.0)) - f, \
                                                    {name}(q + vec2<f32>(0.0, dq)) - f); \
                                 let fw = length(g); \
                                 let a = 1.0 - smoothstep(-fw, fw, f); \
                                 col = mix(col, {c}, a * 0.45); \
                                 col = blendCurve(col, f, fw, {c}); }}"));
                        } else {
                            curve_lines.push(format!(
                                "{{ let f = {name}(q); \
                                 let g = vec2<f32>({name}(q + vec2<f32>(dq, 0.0)) - f, \
                                                    {name}(q + vec2<f32>(0.0, dq)) - f); \
                                 col = blendCurve(col, f, length(g), {c}); }}"));
                        }
                        if view != ViewKind::Split { sdf_terms.push(if filled {
                            format!(
                            "{{ let q2 = P.xy; let f = {name}(q2); \
                             let d = max(f, abs(P.z) - 0.02); \
                             best = nearer(best, vec4<f32>(d, {c})); }}")
                        } else {
                            format!(
                            "{{ let q2 = P.xy; let f = {name}(q2); \
                             let e = 0.01; \
                             let g = vec2<f32>({name}(q2 + vec2<f32>(e, 0.0)) - f, \
                                                {name}(q2 + vec2<f32>(0.0, e)) - f) / e; \
                             let d2 = abs(f) / max(length(g), 0.001); \
                             let d = sqrt(d2 * d2 + P.z * P.z) - 0.045; \
                             best = nearer(best, vec4<f32>(d, {c})); }}")
                        }); }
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

float segDist(vec2 q, vec2 a, vec2 b) {{
    vec2 ba = b - a;
    float t = clamp(dot(q - a, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(q - a - ba * t);
}}
float sdPoly(vec2 p, float r, float n) {{
    float an = 3.14159265359 / n;
    vec2 acs = vec2(cos(an), sin(an));
    float bn = mod(atan(p.x, p.y), 2.0 * an) - an;
    vec2 q = length(p) * vec2(cos(bn), abs(sin(bn)));
    q -= r * acs;
    q.y += clamp(-q.y, 0.0, r * acs.y);
    return length(q) * sign(q.x);
}}
vec3 heightColorMode(float f, float mode) {{
    float t = clamp((f + 2.0) / 4.0, 0.0, 1.0);
    vec3 c;
    if (mode < 1.5) {{           // حراري
        c = mix(vec3(0.0), vec3(0.80, 0.10, 0.0), smoothstep(0.0, 0.35, t));
        c = mix(c, vec3(1.0, 0.50, 0.0), smoothstep(0.35, 0.60, t));
        c = mix(c, vec3(1.0, 0.90, 0.10), smoothstep(0.60, 0.85, t));
        c = mix(c, vec3(1.0), smoothstep(0.85, 1.0, t));
    }} else if (mode < 2.5) {{    // طبوغرافي بخطوط كنتور
        c = mix(vec3(0.10, 0.50, 0.20), vec3(0.55, 0.80, 0.30), smoothstep(0.0, 0.40, t));
        c = mix(c, vec3(0.90, 0.80, 0.50), smoothstep(0.40, 0.65, t));
        c = mix(c, vec3(0.60, 0.40, 0.20), smoothstep(0.65, 0.85, t));
        c = mix(c, vec3(1.0), smoothstep(0.85, 1.0, t));
        float fr = abs(fract(f) - 0.5);
        c *= 0.55 + 0.45 * smoothstep(0.0, 0.06, fr);
    }} else {{                    // بحري
        c = mix(vec3(0.0, 0.10, 0.40), vec3(0.0, 0.40, 0.80), smoothstep(0.0, 0.40, t));
        c = mix(c, vec3(0.20, 0.80, 0.90), smoothstep(0.40, 0.75, t));
        c = mix(c, vec3(0.95, 1.0, 1.0), smoothstep(0.75, 1.0, t));
    }}
    return c;
}}
float sdCone(vec3 p, float r, float h) {{
    float hh = h / 2.0;
    vec2 q = vec2(length(p.xy), p.z);
    vec2 k1 = vec2(0.0, hh);
    vec2 k2 = vec2(-r, 2.0 * hh);
    vec2 ca = vec2(q.x - min(q.x, q.y < 0.0 ? r : 0.0), abs(q.y) - hh);
    vec2 cb = q - k1 + k2 * clamp(dot(k1 - q, k2) / dot(k2, k2), 0.0, 1.0);
    float s = (cb.x < 0.0 && ca.y < 0.0) ? -1.0 : 1.0;
    return s * sqrt(min(dot(ca, ca), dot(cb, cb)));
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
    // uView: 0 منظور 2D، 1 منظور 3D، 2 منقسم (2D يمينًا و3D يسارًا)
    vec3 col;
    if (uView > 1.5) {{
        vec2 half_ = vec2(uRes.x * 0.5, uRes.y);
        if (abs(gl_FragCoord.x - half_.x) < 1.5) col = vec3(0.83, 0.63, 0.13);
        else if (gl_FragCoord.x > half_.x)
            col = render2D(gl_FragCoord.xy - vec2(half_.x, 0.0), half_);
        else col = render3D(gl_FragCoord.xy, half_);
    }} else {{
        col = uView < 0.5 ? render2D(gl_FragCoord.xy, uRes)
                          : render3D(gl_FragCoord.xy, uRes);
    }}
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

fn segDist(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {{
    let ba = b - a;
    let t = clamp(dot(q - a, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(q - a - ba * t);
}}
fn sdPoly(p: vec2<f32>, r: f32, n: f32) -> f32 {{
    let an = 3.14159265359 / n;
    let acs = vec2<f32>(cos(an), sin(an));
    let bn = ((atan2(p.x, p.y) % (2.0 * an)) + 2.0 * an) % (2.0 * an) - an;
    var q = length(p) * vec2<f32>(cos(bn), abs(sin(bn)));
    q -= r * acs;
    q.y += clamp(-q.y, 0.0, r * acs.y);
    return length(q) * sign(q.x);
}}
fn heightColorMode(f: f32, mode: f32) -> vec3<f32> {{
    let t = clamp((f + 2.0) / 4.0, 0.0, 1.0);
    var c: vec3<f32>;
    if (mode < 1.5) {{
        c = mix(vec3<f32>(0.0), vec3<f32>(0.80, 0.10, 0.0), smoothstep(0.0, 0.35, t));
        c = mix(c, vec3<f32>(1.0, 0.50, 0.0), smoothstep(0.35, 0.60, t));
        c = mix(c, vec3<f32>(1.0, 0.90, 0.10), smoothstep(0.60, 0.85, t));
        c = mix(c, vec3<f32>(1.0), smoothstep(0.85, 1.0, t));
    }} else if (mode < 2.5) {{
        c = mix(vec3<f32>(0.10, 0.50, 0.20), vec3<f32>(0.55, 0.80, 0.30), smoothstep(0.0, 0.40, t));
        c = mix(c, vec3<f32>(0.90, 0.80, 0.50), smoothstep(0.40, 0.65, t));
        c = mix(c, vec3<f32>(0.60, 0.40, 0.20), smoothstep(0.65, 0.85, t));
        c = mix(c, vec3<f32>(1.0), smoothstep(0.85, 1.0, t));
        let fr = abs(fract(f) - 0.5);
        c *= 0.55 + 0.45 * smoothstep(0.0, 0.06, fr);
    }} else {{
        c = mix(vec3<f32>(0.0, 0.10, 0.40), vec3<f32>(0.0, 0.40, 0.80), smoothstep(0.0, 0.40, t));
        c = mix(c, vec3<f32>(0.20, 0.80, 0.90), smoothstep(0.40, 0.75, t));
        c = mix(c, vec3<f32>(0.95, 1.0, 1.0), smoothstep(0.75, 1.0, t));
    }}
    return c;
}}
fn sdCone(p: vec3<f32>, r: f32, h: f32) -> f32 {{
    let hh = h / 2.0;
    let q = vec2<f32>(length(p.xy), p.z);
    let k1 = vec2<f32>(0.0, hh);
    let k2 = vec2<f32>(-r, 2.0 * hh);
    let ca = vec2<f32>(q.x - min(q.x, select(0.0, r, q.y < 0.0)), abs(q.y) - hh);
    let cb = q - k1 + k2 * clamp(dot(k1 - q, k2) / dot(k2, k2), 0.0, 1.0);
    let s = select(1.0, -1.0, cb.x < 0.0 && ca.y < 0.0);
    return s * sqrt(min(dot(ca, ca), dot(cb, cb)));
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
    if (u.view > 1.5) {{
        let half_ = vec2<f32>(u.res.x * 0.5, u.res.y);
        if (abs(frag.x - half_.x) < 1.5) {{ col = vec3<f32>(0.83, 0.63, 0.13); }}
        else if (frag.x > half_.x) {{ col = render2D(frag - vec2<f32>(half_.x, 0.0), half_); }}
        else {{ col = render3D(frag, half_); }}
    }} else if (u.view > 0.5) {{ col = render3D(frag, u.res); }}
    else {{ col = render2D(frag, u.res); }}
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}}
"#),
    };
    // المنقسم يحتاج الدالتين؛ المنظور الواحد يفرّغ الأخرى توفيرًا للكلفة
    Ok(match view {
        ViewKind::Split => shader,
        ViewKind::ThreeD => match lang {
            ShaderLang::Glsl => stub_render_fn(shader, "vec3 render2D", "vec3 render3D",
                "vec3 render2D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"),
            ShaderLang::Wgsl => stub_render_fn(shader, "fn render2D", "fn render3D",
                "fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"),
        },
        ViewKind::TwoD => match lang {
            ShaderLang::Glsl => stub_render_fn(shader, "vec3 render3D", "void main",
                "vec3 render3D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"),
            ShaderLang::Wgsl => stub_render_fn(shader, "fn render3D", "@fragment",
                "fn render3D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"),
        },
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

// ============================== التصدير: STL وSVG ==============================
// المرحلة 4: تصدير ملموس لمعامل المدارس وأوراق الامتحانات، من النواة نفسها
// (std فقط) فيعمل في التنفيذي والمتصفح (WASM) معًا.

/// حقل المسافة/الإشارة لمشهد ثلاثي: سالب داخل المجسّم، موجب خارجه.
/// يجمع المجسمات (SDF) والمعادلات الضمنية الثلاثية (قيمتها نفسها إشارة).
fn scene_field_3d(scene: &Scene, p: [f64; 3]) -> f64 {
    let mut d = f64::INFINITY;
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Solid(solid, color) => {
                d = d.min(sdf_solid(solid, p, *color).0);
            }
            Drawn::Implicit3D { expr, env, .. } => {
                let v = eval_at(expr, env, p[0], p[1], p[2]);
                if v.is_finite() { d = d.min(v); }
            }
            _ => {}
        }
    }
    d
}
fn scene_has_3d_solid(scene: &Scene) -> bool {
    scene.drawn.iter().any(|d| matches!(d,
        Drawn::Solid(..) | Drawn::Implicit3D { .. } | Drawn::Surface { .. }))
}

/// حدود المجسّمات بمسح خشن: أين الحقل سالب؟ (حتى ±١٢ وحدة)
fn scene_bounds_3d(scene: &Scene) -> Option<([f64; 3], [f64; 3])> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut found = false;
    let n = 60i32;
    for i in 0..=n { for j in 0..=n { for k in 0..=n {
        let p = [-12.0 + 24.0 * i as f64 / n as f64,
                 -12.0 + 24.0 * j as f64 / n as f64,
                 -12.0 + 24.0 * k as f64 / n as f64];
        if scene_field_3d(scene, p) < 0.0 {
            found = true;
            for a in 0..3 { lo[a] = lo[a].min(p[a]); hi[a] = hi[a].max(p[a]); }
        }
    }}}
    if !found { return None; }
    // حشوة حول المجسّم حتى لا يُقصّ السطح عند حدود الشبكة
    for a in 0..3 {
        // الحشوة أكبر من خطوة المسح (٠٫٤) حتى لا تُقصّ وجوه المجسّم عند الحدود
        let pad = ((hi[a] - lo[a]) * 0.08).max(0.75);
        lo[a] -= pad; hi[a] += pad;
    }
    Some((lo, hi))
}

type Tri = [[f64; 3]; 3];
fn tri_normal(t: &Tri) -> [f64; 3] {
    let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
    let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2],
             u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-12 { [0.0, 0.0, 1.0] } else { [n[0] / len, n[1] / len, n[2] / len] }
}

/// شبكة مثلثات من حقل SDF بطريقة Marching Tetrahedra:
/// كل مكعب شبكة يُقسَّم ٦ رباعيات، والسطح حيث تعبر الحواف الصفر.
fn marching_tetrahedra(scene: &Scene, lo: [f64; 3], hi: [f64; 3]) -> Vec<Tri> {
    let span = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let max_span = span[0].max(span[1]).max(span[2]).max(1e-9);
    // دقة الشبكة: ٤٨ خلية على أطول بعد — توازن نعومة/حجم ملف للطباعة
    let cells: [usize; 3] = [0, 1, 2].map(|a|
        ((48.0 * span[a] / max_span).round() as usize).clamp(8, 48));
    let step = [span[0] / cells[0] as f64, span[1] / cells[1] as f64,
                span[2] / cells[2] as f64];
    let pos = |i: usize, j: usize, k: usize| -> [f64; 3] {
        [lo[0] + step[0] * i as f64, lo[1] + step[1] * j as f64,
         lo[2] + step[2] * k as f64]
    };
    // قيم الحقل على رؤوس الشبكة مرة واحدة
    let (nx, ny, nz) = (cells[0] + 1, cells[1] + 1, cells[2] + 1);
    let mut field = vec![0.0f64; nx * ny * nz];
    for k in 0..nz { for j in 0..ny { for i in 0..nx {
        field[(k * ny + j) * nx + i] = scene_field_3d(scene, pos(i, j, k));
    }}}
    let val = |i: usize, j: usize, k: usize| field[(k * ny + j) * nx + i];
    // أركان المكعب الثمانية ورباعياته الستة حول القطر الرئيسي
    const CORNERS: [[usize; 3]; 8] = [
        [0,0,0],[1,0,0],[1,1,0],[0,1,0],[0,0,1],[1,0,1],[1,1,1],[0,1,1]];
    const TETS: [[usize; 4]; 6] = [
        [0,1,2,6],[0,2,3,6],[0,3,7,6],[0,7,4,6],[0,4,5,6],[0,5,1,6]];
    let mut tris: Vec<Tri> = Vec::new();
    let cross = |a: [f64; 3], va: f64, b: [f64; 3], vb: f64| -> [f64; 3] {
        let t = if (va - vb).abs() < 1e-12 { 0.5 } else { va / (va - vb) };
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t,
         a[2] + (b[2] - a[2]) * t]
    };
    for k in 0..cells[2] { for j in 0..cells[1] { for i in 0..cells[0] {
        let cp: Vec<[f64; 3]> = CORNERS.iter()
            .map(|c| pos(i + c[0], j + c[1], k + c[2])).collect();
        let cv: Vec<f64> = CORNERS.iter()
            .map(|c| val(i + c[0], j + c[1], k + c[2])).collect();
        if cv.iter().all(|v| *v < 0.0) || cv.iter().all(|v| *v >= 0.0) { continue; }
        for tet in TETS {
            let inside: Vec<usize> = tet.iter().cloned()
                .filter(|&c| cv[c] < 0.0).collect();
            let outside: Vec<usize> = tet.iter().cloned()
                .filter(|&c| cv[c] >= 0.0).collect();
            if inside.is_empty() || outside.is_empty() { continue; }
            // توجيه الناظم إلى الخارج بتدرّج الحقل عند مركز المثلث:
            // التدرّج يشير لاتجاه تزايد الحقل (من الداخل السالب إلى الخارج)،
            // وهو أدق من مركز الرؤوس الداخلية في أسطح البوليان المقعرّة
            let eps = step[0].min(step[1]).min(step[2]) * 0.25;
            let push = |mut t: Tri, tris: &mut Vec<Tri>| {
                let n = tri_normal(&t);
                let cen = [(t[0][0] + t[1][0] + t[2][0]) / 3.0,
                           (t[0][1] + t[1][1] + t[2][1]) / 3.0,
                           (t[0][2] + t[1][2] + t[2][2]) / 3.0];
                let mut grad = [0.0; 3];
                for a in 0..3 {
                    let (mut plus, mut minus) = (cen, cen);
                    plus[a] += eps; minus[a] -= eps;
                    grad[a] = scene_field_3d(scene, plus)
                        - scene_field_3d(scene, minus);
                }
                if n[0] * grad[0] + n[1] * grad[1] + n[2] * grad[2] < 0.0 {
                    t.swap(1, 2);
                }
                tris.push(t);
            };
            if inside.len() == 1 || inside.len() == 3 {
                // مثلث واحد: نقاط عبور الحواف من الرأس المنفرد
                let (solo, others) = if inside.len() == 1 {
                    (inside[0], &outside)
                } else { (outside[0], &inside) };
                let pts: Vec<[f64; 3]> = others.iter()
                    .map(|&o| cross(cp[solo], cv[solo], cp[o], cv[o])).collect();
                push([pts[0], pts[1], pts[2]], &mut tris);
            } else {
                // رأسان داخل ورأسان خارج: رباعي يُقسَّم مثلثين
                let a = cross(cp[inside[0]], cv[inside[0]],
                              cp[outside[0]], cv[outside[0]]);
                let b = cross(cp[inside[0]], cv[inside[0]],
                              cp[outside[1]], cv[outside[1]]);
                let c = cross(cp[inside[1]], cv[inside[1]],
                              cp[outside[1]], cv[outside[1]]);
                let d = cross(cp[inside[1]], cv[inside[1]],
                              cp[outside[0]], cv[outside[0]]);
                push([a, b, c], &mut tris);
                push([a, c, d], &mut tris);
            }
        }
    }}}
    tris
}

/// سطح ع = د(س، ص) كشبكة مثلثات (ورقة سطحية) لتصدير STL
fn surface_triangles(expr: &Expr, env: &HashMap<String, Value>) -> Vec<Tri> {
    let (range, n) = (6.0f64, 72usize);
    let mut tris = Vec::new();
    let pt = |i: usize, j: usize| -> Option<[f64; 3]> {
        let x = -range + 2.0 * range * i as f64 / n as f64;
        let y = -range + 2.0 * range * j as f64 / n as f64;
        let z = eval_at(expr, env, x, y, 0.0);
        if z.is_finite() && z.abs() <= 12.0 { Some([x, y, z]) } else { None }
    };
    for j in 0..n { for i in 0..n {
        if let (Some(a), Some(b), Some(c), Some(d)) =
            (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1)) {
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }}
    tris
}

/// تصدير المجسمات ثلاثية الأبعاد إلى Binary STL للطباعة في معامل المدارس.
/// الوحدة وحدة النموذج نفسها (برامج التقطيع تقرؤها ملليمترًا عادة).
fn scene_stl_bytes(scene: &Scene) -> Result<Vec<u8>, String> {
    if !scene_has_3d_solid(scene) {
        return Err("لا مجسّم ثلاثي الأبعاد في المشهد لتصديره STL؛ \
                    ارسم كرة أو مكعبًا أو سطحًا أولًا".into());
    }
    let mut tris: Vec<Tri> = Vec::new();
    if let Some((lo, hi)) = scene_bounds_3d(scene) {
        tris.extend(marching_tetrahedra(scene, lo, hi));
    }
    for drawn in &scene.drawn {
        if let Drawn::Surface { expr, env, .. } = drawn {
            tris.extend(surface_triangles(expr, env));
        }
    }
    if tris.is_empty() {
        return Err("لم ينتج سطح مغلق للتصدير؛ كبّر المجسّم أو قرّبه من نقطة الأصل".into());
    }
    // Binary STL: ترويسة ٨٠ بايت (لا تبدأ بـ solid) + عدد المثلثات + مثلثات
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = b"Tibyan (.tbn) - Arabic math language - binary STL".to_vec();
    header.resize(80, b' ');
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in &tris {
        for v in tri_normal(t) { out.extend_from_slice(&(v as f32).to_le_bytes()); }
        for p in t { for v in p { out.extend_from_slice(&(*v as f32).to_le_bytes()); } }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    Ok(out)
}

// ---------- SVG: رسم ثنائي متجهي نظيف للطباعة ----------
fn svg_color(c: Rgb) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
fn eastern_num(n: i32) -> String {
    n.to_string().chars().map(|c| match c {
        '0'..='9' => char::from_u32('٠' as u32 + c as u32 - '0' as u32).unwrap(),
        '-' => '−',
        _ => c,
    }).collect()
}

/// تصدير الرسوم ثنائية الأبعاد إلى SVG: شبكة ومحاور س/ص بأرقام عربية،
/// منحنيات وقطبية وضمنية وأشكال هندسية — قابل للطباعة في أوراق الامتحانات.
fn scene_svg(scene: &Scene) -> Result<String, String> {
    let has2d = scene.drawn.iter().any(|d| !drawn_is_3d(d));
    if !has2d {
        return Err("لا رسم ثنائي الأبعاد في المشهد لتصديره SVG؛ \
                    ارسم منحنى ص = ... أو شكلًا هندسيًا أولًا".into());
    }
    let (size, range) = (800.0f64, 6.5f64);
    let scale = size / (2.0 * range);
    let to_xy = |s: f64, p: f64| -> (f64, f64) {
        (size / 2.0 + s * scale, size / 2.0 - p * scale)
    };
    let mut svg = String::new();
    svg.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{0}\" \
         viewBox=\"0 0 {0} {0}\" dir=\"rtl\">\n<title>رسم تبيان</title>\n\
         <desc>رسم رياضي ثنائي الأبعاد من لغة تبيان العربية (.tbn)</desc>\n\
         <rect width=\"{0}\" height=\"{0}\" fill=\"#ffffff\"/>\n", size as i32));
    // شبكة ومحاور وأرقام تدريج
    for g in -6..=6i32 {
        let (x, _) = to_xy(g as f64, 0.0);
        let (_, y) = to_xy(0.0, g as f64);
        let (stroke, width) = if g == 0 { ("#555555", 1.6) } else { ("#e1e4e8", 1.0) };
        svg.push_str(&format!(
            "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{size:.0}\" \
             stroke=\"{stroke}\" stroke-width=\"{width}\"/>\n\
             <line x1=\"0\" y1=\"{y:.1}\" x2=\"{size:.0}\" y2=\"{y:.1}\" \
             stroke=\"{stroke}\" stroke-width=\"{width}\"/>\n"));
        if g != 0 {
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"15\" fill=\"#333333\" \
                 text-anchor=\"middle\">{}</text>\n\
                 <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"15\" fill=\"#333333\" \
                 text-anchor=\"middle\">{}</text>\n",
                x, size / 2.0 + 20.0, eastern_num(g),
                size / 2.0 + 16.0, y + 5.0, eastern_num(g)));
        }
    }
    svg.push_str(&format!(
        "<text x=\"{:.0}\" y=\"{:.1}\" font-size=\"22\" font-weight=\"bold\" \
         fill=\"#222222\">س</text>\n\
         <text x=\"{:.1}\" y=\"26\" font-size=\"22\" font-weight=\"bold\" \
         fill=\"#222222\">ص</text>\n",
        size - 28.0, size / 2.0 - 10.0, size / 2.0 + 10.0));
    let polyline = |pts: &[(f64, f64)], color: Rgb, close: bool| -> String {
        if pts.len() < 2 { return String::new(); }
        let points: Vec<String> = pts.iter()
            .map(|(x, y)| format!("{:.1},{:.1}", x, y)).collect();
        format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" \
                 stroke-width=\"2.5\" stroke-linejoin=\"round\"{}/>\n",
                points.join(" "), svg_color(color),
                if close { "" } else { "" })
    };
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Curve2D { expr, env, color } => {
                let mut seg: Vec<(f64, f64)> = Vec::new();
                let mut prev_y = f64::NAN;
                for i in 0..=800 {
                    let s = -range + 2.0 * range * i as f64 / 800.0;
                    let p = eval_at(expr, env, s, 0.0, 0.0);
                    // قطع عند اللانهاية/خط التقارب حتى لا يصل خط زائف الفرعين
                    if p.is_nan() || p.abs() > range
                        || (prev_y.is_finite() && (p - prev_y).abs() > 3.0) {
                        svg.push_str(&polyline(&seg, *color, false));
                        seg.clear();
                        prev_y = f64::NAN;
                        continue;
                    }
                    seg.push(to_xy(s, p));
                    prev_y = p;
                }
                svg.push_str(&polyline(&seg, *color, false));
            }
            Drawn::Polar { expr, env, color } => {
                let mut seg: Vec<(f64, f64)> = Vec::new();
                for i in 0..=720 {
                    let th = 2.0 * std::f64::consts::PI * i as f64 / 720.0;
                    let r = eval_at(expr, env, th, 0.0, 0.0);
                    if r.is_nan() || r.abs() > range * 1.5 {
                        svg.push_str(&polyline(&seg, *color, false));
                        seg.clear();
                        continue;
                    }
                    seg.push(to_xy(r * th.cos(), r * th.sin()));
                }
                svg.push_str(&polyline(&seg, *color, false));
            }
            Drawn::Implicit2D { expr, env, color } => {
                // Marching Squares: قطع مستقيمة قصيرة على منحنى f(س،ص)=٠
                let n = 200usize;
                let mut grid = vec![0.0f64; (n + 1) * (n + 1)];
                for j in 0..=n { for i in 0..=n {
                    let s = -range + 2.0 * range * i as f64 / n as f64;
                    let p = range - 2.0 * range * j as f64 / n as f64;
                    grid[j * (n + 1) + i] = eval_at(expr, env, s, p, 0.0);
                }}
                let pt = |i: usize, j: usize| -> (f64, f64) {
                    to_xy(-range + 2.0 * range * i as f64 / n as f64,
                          range - 2.0 * range * j as f64 / n as f64)
                };
                let mut d = String::new();
                for j in 0..n { for i in 0..n {
                    let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    let mut crossings = Vec::new();
                    for k in 0..4 {
                        let (x0, y0) = corners[k];
                        let (x1, y1) = corners[(k + 1) % 4];
                        let (v0, v1) = (grid[y0 * (n + 1) + x0],
                                        grid[y1 * (n + 1) + x1]);
                        if v0.is_nan() || v1.is_nan() { continue; }
                        if (v0 < 0.0) != (v1 < 0.0) {
                            let t = v0 / (v0 - v1);
                            let (a, b) = (pt(x0, y0), pt(x1, y1));
                            crossings.push((a.0 + (b.0 - a.0) * t,
                                            a.1 + (b.1 - a.1) * t));
                        }
                    }
                    if crossings.len() >= 2 {
                        d.push_str(&format!("M{:.1} {:.1}L{:.1} {:.1}",
                            crossings[0].0, crossings[0].1,
                            crossings[1].0, crossings[1].1));
                    }
                    if crossings.len() == 4 {
                        d.push_str(&format!("M{:.1} {:.1}L{:.1} {:.1}",
                            crossings[2].0, crossings[2].1,
                            crossings[3].0, crossings[3].1));
                    }
                }}
                svg.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" \
                     stroke-width=\"2.5\" stroke-linecap=\"round\"/>\n",
                    d, svg_color(*color)));
            }
            Drawn::Shape(shape, color) => {
                let col = svg_color(*color);
                match shape {
                    Shape2D::Segment(a, b) => {
                        let (x0, y0) = to_xy(a[0], a[1]);
                        let (x1, y1) = to_xy(b[0], b[1]);
                        svg.push_str(&format!(
                            "<line x1=\"{x0:.1}\" y1=\"{y0:.1}\" x2=\"{x1:.1}\" \
                             y2=\"{y1:.1}\" stroke=\"{col}\" stroke-width=\"2.5\"/>\n\
                             <circle cx=\"{x0:.1}\" cy=\"{y0:.1}\" r=\"4\" fill=\"{col}\"/>\n\
                             <circle cx=\"{x1:.1}\" cy=\"{y1:.1}\" r=\"4\" fill=\"{col}\"/>\n"));
                    }
                    Shape2D::Ray(a, dir) => {
                        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-9);
                        let end = [a[0] + dir[0] / len * range * 1.5,
                                   a[1] + dir[1] / len * range * 1.5];
                        let (x0, y0) = to_xy(a[0], a[1]);
                        let (x1, y1) = to_xy(end[0], end[1]);
                        svg.push_str(&format!(
                            "<line x1=\"{x0:.1}\" y1=\"{y0:.1}\" x2=\"{x1:.1}\" \
                             y2=\"{y1:.1}\" stroke=\"{col}\" stroke-width=\"2.5\"/>\n\
                             <circle cx=\"{x0:.1}\" cy=\"{y0:.1}\" r=\"4\" fill=\"{col}\"/>\n"));
                    }
                    Shape2D::Polygon(pts, filled) => {
                        let points: Vec<String> = pts.iter().map(|p| {
                            let (x, y) = to_xy(p[0], p[1]);
                            format!("{:.1},{:.1}", x, y)
                        }).collect();
                        svg.push_str(&format!(
                            "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"{}\" \
                             stroke=\"{col}\" stroke-width=\"2.5\" \
                             stroke-linejoin=\"round\"/>\n",
                            points.join(" "),
                            if *filled { col.as_str() } else { "none" },
                            if *filled { "0.30" } else { "0" }));
                    }
                    Shape2D::Points(pts) => {
                        for p in pts {
                            let (x, y) = to_xy(p[0], p[1]);
                            svg.push_str(&format!(
                                "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"5\" \
                                 fill=\"{col}\"/>\n"));
                        }
                    }
                    Shape2D::Circle(center, r) => {
                        let (x, y) = to_xy(center[0], center[1]);
                        svg.push_str(&format!(
                            "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" \
                             fill=\"none\" stroke=\"{col}\" stroke-width=\"2.5\"/>\n",
                            r * scale));
                    }
                    Shape2D::AreaUnder { expr, env, a, b, riemann } => {
                        if let Some(n) = riemann {
                            let w = (b - a) / *n as f64;
                            for i in 0..*n {
                                let x0 = a + w * i as f64;
                                let fx = eval_at(expr, env, x0 + w / 2.0, 0.0, 0.0);
                                if fx.is_nan() { continue; }
                                let (px, py) = to_xy(x0, fx.max(0.0));
                                let (_, py2) = to_xy(x0, fx.min(0.0));
                                svg.push_str(&format!(
                                    "<rect x=\"{px:.1}\" y=\"{py:.1}\" \
                                     width=\"{:.1}\" height=\"{:.1}\" fill=\"{col}\" \
                                     fill-opacity=\"0.35\" stroke=\"{col}\"/>\n",
                                    w * scale, (py2 - py).abs()));
                            }
                        } else {
                            let mut pts: Vec<(f64, f64)> = Vec::new();
                            for i in 0..=400 {
                                let x = a + (b - a) * i as f64 / 400.0;
                                let fx = eval_at(expr, env, x, 0.0, 0.0);
                                if fx.is_finite() { pts.push(to_xy(x, fx)); }
                            }
                            if pts.len() >= 2 {
                                let (xa, ya) = to_xy(*a, 0.0);
                                let (xb, _) = to_xy(*b, 0.0);
                                let mut d = format!("M{xa:.1} {ya:.1}");
                                for (x, y) in &pts {
                                    d.push_str(&format!("L{x:.1} {y:.1}"));
                                }
                                d.push_str(&format!("L{xb:.1} {ya:.1}Z"));
                                svg.push_str(&format!(
                                    "<path d=\"{d}\" fill=\"{col}\" \
                                     fill-opacity=\"0.35\" stroke=\"{col}\" \
                                     stroke-width=\"2\"/>\n"));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    svg.push_str("</svg>\n");
    Ok(svg)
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
        // 0 = 2D يدوي، 1 = 3D يدوي، 2 = منقسم يدوي، سالب = تلقائي
        if *v >= 0.0 {
            interp.scene.view_override = Some(match *v as i32 {
                0 => ViewKind::TwoD, 2 => ViewKind::Split, _ => ViewKind::ThreeD,
            });
        }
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
        eprintln!("تبيان — الاستعمال: tibyan <ملف.tbn> [ناتج.png|ناتج.stl|ناتج.svg]");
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
            println!("{}", localize_digits(&drawn_count_text(interp.scene.drawn.len()), interp.digits_eastern));
            if let Some(out) = args.get(2) {
                // التصدير حسب الامتداد: PNG صورة، STL طباعة ثلاثية، SVG طباعة ورقية
                let lower = out.to_lowercase();
                let result: Result<&str, String> = if lower.ends_with(".stl") {
                    scene_stl_bytes(&interp.scene)
                        .and_then(|b| fs::write(out, b)
                            .map_err(|e| format!("تعذّرت كتابة {}: {}", out, e)))
                        .map(|_| "حُفظ المجسّم STL")
                } else if lower.ends_with(".svg") {
                    scene_svg(&interp.scene)
                        .and_then(|t| fs::write(out, t)
                            .map_err(|e| format!("تعذّرت كتابة {}: {}", out, e)))
                        .map(|_| "حُفظ الرسم SVG")
                } else {
                    write_png(&render_scene(&interp.scene), out)
                        .map(|_| "حُفظت الصورة")
                };
                match result {
                    Ok(what) => println!("{}: {}", what, out),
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
                    "ارسم س² + ص² + ع² = ٢٥\n"] {
            let it = eval_src(src);
            assert_eq!(scene_view(&it.scene), "3d", "{}", src);
            assert!(scene_info_json(&it).contains("\"view\":\"3d\""));
        }
        // اجتماع منحنى ومجسّم => منقسم 2D+3D
        let it = eval_src("ارسم ص = س²\nارسم مكعب(٣)\n");
        assert_eq!(scene_view(&it.scene), "split");
        assert!(scene_info_json(&it).contains("\"view\":\"split\""));
        // الشيدران فيهما مفتاح المنظور والتحريك/التقريب، بلا لوحتين منقسمتين
        let it = eval_src("ارسم ص = س²\nارسم كرة(٢)\n");
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("uniform float uView;") && gl.contains("uniform vec2 uPan;"));
        assert!(gl.contains("uScale") && gl.contains("uView > 1.5"));
        assert!(gl.contains("float curve0(vec2 q)"));   // منحنى كأنبوب في 3D
        let wg = scene_wgsl(&it.scene).unwrap();
        assert!(wg.contains("view: f32") && wg.contains("pan: vec2<f32>"));
        assert!(wg.contains("fn curve0(q: vec2<f32>) -> f32"));
        assert!(wg.contains("u.view > 1.5"));
        // شيدر المنظور الواحد: جسم العرض الآخر فارغ فلا كلفة Raymarching في 2D
        let gl2d = scene_shader_view(&it.scene, ShaderLang::Glsl, ViewKind::TwoD).unwrap();
        assert!(gl2d.contains("vec3 render3D(vec2 frag, vec2 panelSize) { return vec3(0.0); }"));
        assert!(!gl2d.contains("for (int i = 0; i < 160; i++)"));
        let wg3d = scene_shader_view(&it.scene, ShaderLang::Wgsl, ViewKind::ThreeD).unwrap();
        // المنقسم يحتاج الدالتين معًا بلا تفريغ
        let glsp = scene_shader_view(&it.scene, ShaderLang::Glsl, ViewKind::Split).unwrap();
        assert!(glsp.contains("for (int i = 0; i < 160; i++)"));
        assert!(glsp.contains("blendCurve(col, f,"));
        let wgsp = scene_shader_view(&it.scene, ShaderLang::Wgsl, ViewKind::Split).unwrap();
        assert!(wgsp.contains("u.view > 1.5") && wgsp.contains("fn render2D")
            && wgsp.contains("fn render3D"));
        assert!(wg3d.contains("fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }"));
        // تجاوز يدوي للقطة PNG عبر @view
        let mut ov = HashMap::new(); ov.insert("@view".to_string(), 0.0);
        let it2 = run_source_params("ارسم كرة(٢)\n", &ov).unwrap();
        assert_eq!(scene_effective_view(&it2.scene), ViewKind::TwoD);
        let mut ov2 = HashMap::new(); ov2.insert("@view".to_string(), 2.0);
        let it3 = run_source_params("ارسم كرة(٢)\n", &ov2).unwrap();
        assert_eq!(scene_effective_view(&it3.scene), ViewKind::Split);
    }

    #[test]
    fn scene_ir_flattens_loops_conditions_and_user_math() {
        // حلقات وشروط ودالة رياضية معرّفة: IR مسطّح يُترجم لشيدر بلا PNG
        let it = eval_src(
            "د(س) = س² - ٣س\nارسم ص = د(س) بلون أزرق\nلكل ن في ١..٤:\n    إذا ن > ١:\n        ارسم كرة(٠٫٥) عند (ن، ٠، ٠)\n");
        assert_eq!(it.scene.drawn.len(), 4); // منحنى + ٣ كرات
        assert_eq!(scene_view(&it.scene), "split");
        for sh in [scene_glsl(&it.scene).unwrap(), scene_wgsl(&it.scene).unwrap()] {
            assert!(sh.contains("tpow(P.x, 2.0)"), "{}", sh); // د(س) مضمّنة
            assert_eq!(sh.matches("length(p) - 0.5").count(), 3);
            assert!(!sh.contains("د("));
        }
    }

    #[test]
    fn watchdog_stops_infinite_loop_with_line() {
        let err = run_source("س = ٠\nطالما صح:\n    س += ١\n").err().unwrap();
        assert!(err.contains("الحد الآمن"), "{}", err);
        assert!(err.contains("السطر ٢") || err.contains("السطر ٣"), "{}", err);
        // فترة ضخمة لا تُبنى في الذاكرة
        let err = run_source("لكل ن في ١..١٠٠٠٠٠٠٠٠:\n    اطبع ن\n").err().unwrap();
        assert!(err.contains("السطر ١"), "{}", err);
        // استدعاء ذاتي بلا نهاية
        let err = run_source("دالة ف(س):\n    ارجع ف(س)\nاطبع ف(١)\n").err().unwrap();
        assert!(err.contains("استدعاء"), "{}", err);
        // حلقة عادية طويلة نسبيًا تعمل
        let it = eval_src("م = ٠\nلكل ن في ١..١٠٠٠:\n    م += ن\nاطبع م\n");
        assert_eq!(it.output, vec!["500500"]);
    }

    #[test]
    fn arabic_normalization_variants() {
        // كره/اسطوانه/اذا/او/مستوي بصورها المقبولة
        let it = eval_src(
            "ارسم كره(٢)\nارسم اسطوانه(١، ٣)\nإذا صح او خطأ:\n    اطبع ١\n");
        assert_eq!(it.scene.drawn.len(), 2);
        assert_eq!(it.output, vec!["1"]);
        assert_eq!(normalize("مستوى"), normalize("مستوي"));
        assert_eq!(normalize("أسطوانة"), normalize("اسطوانه"));
        // اقتراح تصحيح
        let err = run_source("ارسم كررة(٢)\n").err().unwrap();
        assert!(err.contains("هل تقصد"), "{}", err);
    }

    #[test]
    fn angle_units_degrees_and_radians() {
        // وحدة صريحة في الوضع الافتراضي (راديان)
        let it = eval_src("اطبع جا(٣٠ درجة)\nاطبع جا(٣٠ درجات)\n");
        assert_eq!(it.output, vec!["0.5", "0.5"]);
        // إعداد عام بالدرجات يناسب طلاب المدارس
        let it = eval_src("الزوايا بالدرجات\nاطبع جا(٣٠)\nاطبع قوس_جا(٠٫٥)\nاطبع جا((ط ÷ ٦) راديان)\n");
        assert_eq!(it.output, vec!["0.5", "30", "0.5"]);
        // الشيدر يحترم الوضع
        let it = eval_src("الزوايا بالدرجات\nارسم ص = جا(س)\n");
        assert!(scene_glsl(&it.scene).unwrap().contains("0.017453292519943295"));
        assert!(scene_wgsl(&it.scene).unwrap().contains("0.017453292519943295"));
        let it = eval_src("ارسم ص = جا(س درجة)\n");
        assert!(scene_glsl(&it.scene).unwrap().contains("0.017453292519943295"));
    }

    #[test]
    fn arabic_count_grammar_and_digits() {
        assert_eq!(drawn_count_text(1), "رُسم عنصر واحد");
        assert_eq!(drawn_count_text(2), "رُسم عنصران");
        assert_eq!(drawn_count_text(5), "رُسم 5 عناصر");
        assert_eq!(drawn_count_text(11), "رُسم 11 عنصرًا");
        assert_eq!(drawn_count_text(100), "رُسم 100 عنصر");
        let it = eval_src("الأرقام مشرقية\nاطبع ١٢٣٫٥\n");
        assert_eq!(it.output, vec!["١٢٣٫٥"]);
        let it = eval_src("الأرقام مشرقية\nالأرقام غربية\nاطبع ١٢٣\n");
        assert_eq!(it.output, vec!["123"]);
    }

    #[test]
    fn egyptian_curriculum_terminology() {
        // مصطلحات منهج الرياضيات المصري بالضبط
        let it = eval_src(
            "الزوايا بالدرجات\nاطبع قا(٦٠)\nاطبع قتا(٣٠)\nاطبع ظتا(٤٥)\nاطبع لو(١٠٠)\nاطبع مقياس(-٣)\n");
        assert_eq!(it.output, vec!["2", "2", "1", "2", "3"]);
        let it = eval_src("ارسم حلقة(١٫٥، ٠٫٥).انسحب(١، ٠، ٠)\nارسم مكعب(٢).أدر(ع، ٣٠ درجة)\n");
        assert_eq!(it.scene.drawn.len(), 2);
        let it = eval_src("ارسم ص = قا(س) + لو(س)\n");
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("1.0 / cos(P.x)"), "{}", gl);
        assert!(gl.contains("2.302585092994046"), "{}", gl);
    }


    // ---------- المرحلة الثانية: المكتبات ----------
    #[test]
    fn geometry_measures_and_shapes() {
        let it = eval_src(
            "اطبع مساحة(مثلث((٠، ٠)، (٤، ٠)، (٠، ٣)))\n\
             اطبع محيط(مستطيل(٤، ٣))\n\
             اطبع مساحة(دائرة(١))\n\
             اطبع مسافة((٠، ٠)، (٣، ٤))\n\
             اطبع حجم(كرة(٣))\n\
             اطبع مساحة_سطحية(أسطوانة(٢، ٥))\n\
             اطبع حجم(منشور(٤، ٢))\n\
             اطبع حجم(هرم(٣، ٢))\n");
        assert_eq!(it.output[0], "6");
        assert_eq!(it.output[1], "14");
        assert_eq!(it.output[2], "3.1416");
        assert_eq!(it.output[3], "5");
        assert_eq!(it.output[4], "113.0973");
        assert_eq!(it.output[5], "87.9646");
        // منشور ثلاثي ضلع قاعدته ٤: مساحة القاعدة ٤√٣ والارتفاع ٢
        assert_eq!(it.output[6], "13.8564");
        // هرم ثلاثي: ثلث مساحة القاعدة × الارتفاع
        assert_eq!(it.output[7], "2.5981");
        let it = eval_src(
            "ارسم قطعة_مستقيمة((٠، ٠)، (٣، ٢)) بلون أحمر\n\
             ارسم شعاع((٠، ٠)، (١، ١))\n\
             ارسم مثلث((-٢، -١)، (٢، -١)، (٠، ٢)) بلون أخضر\n\
             ارسم مضلع_منتظم(٦، ٢) بلون أزرق\n\
             ارسم دائرة((١، ١)، ٢)\n\
             ارسم منشور(٦، ٢، ٣).لوّن(سماوي)\n\
             ارسم هرم(٤، ٢، ٣).لوّن(ذهبي)\n\
             ارسم سهم((٠، ٠، ٠)، (٢، ٢، ٢)) بلون أحمر\n\
             ارسم كرة(١٫٥).شفافية(٠٫٤)\n\
             ارسم مخروط(٢، ٣).مقطع(ع، ٠)\n\
             ارسم مكعب(٢).انعكس(س)\n");
        assert_eq!(it.scene.drawn.len(), 11);
        for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
            let sh = scene_shader(&it.scene, lang).unwrap();
            assert!(sh.contains("sdPoly"), "{}", sh);
            assert!(sh.contains("segDist"), "{}", sh);
        }
        // قياس بطرق على الشكل والمجسم
        let it = eval_src("اطبع مثلث((٠، ٠)، (٤، ٠)، (٠، ٣)).مساحة()\nاطبع كرة(٣).حجم()\n");
        assert_eq!(it.output, vec!["6", "113.0973"]);
    }

    #[test]
    fn calculus_tangent_and_area() {
        let it = eval_src(
            "د(س) = س²\n\
             اطبع ميل_المماس(د، عند: ٢)\n\
             اطبع مشتقة(د، عند: ٣)\n\
             اطبع مساحة_تحت_المنحنى(د، من: ٠، إلى: ٣)\n\
             اطبع تكامل_محدد(د، من: ٠، إلى: ١)\n\
             هـ(س) = (س² - ١) ÷ (س - ١)\n\
             اطبع نهاية(هـ، عند: ١)\n");
        assert_eq!(it.output, vec!["4", "6", "9", "0.3333", "2"]);
        let it = eval_src(
            "د(س) = س²\n\
             ارسم ص = س² بلون أزرق\n\
             ارسم مماس(د، عند: ١) بلون أحمر\n\
             ارسم مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢).مستطيلات(٨) بلون برتقالي\n");
        assert_eq!(it.scene.drawn.len(), 3);
        for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
            let sh = scene_shader(&it.scene, lang).unwrap();
            assert!(sh.contains("rw"), "مستطيلات ريمان في الشيدر: {}", sh);
        }
    }

    #[test]
    fn algebra_vectors_matrices_complex() {
        let it = eval_src(
            "الزوايا بالدرجات\nاطبع ضرب_قياسي((١، ٢)، (٣، ٤))\n\
             اطبع الضرب_الاتجاهي((١، ٠، ٠)، (٠، ١، ٠))\n\
             اطبع زاوية_بين((١، ٠)، (٠، ١))\n\
             اطبع محدد([[١، ٢]، [٣، ٤]])\n\
             اطبع معكوس([[١، ٢]، [٣، ٤]])\n\
             اطبع منقولة([[١، ٢]، [٣، ٤]])\n\
             اطبع [[١، ٢]، [٣، ٤]] × (١، ١)\n\
             ع١ = ٣ + ٤ت\n\
             اطبع ع١\nاطبع مقياس(ع١)\nاطبع مرافق(ع١)\n\
             اطبع جزء_حقيقي(ع١)\nاطبع جزء_تخيلي(ع١)\n\
             اطبع (١ + ٢ت) × (٣ + ٤ت)\n\
             اطبع صورة_مثلثية(١ + ١ت)\n");
        assert_eq!(it.output[0], "11");
        assert_eq!(it.output[1], "(0، 0، 1)");
        assert_eq!(it.output[2], "90");
        assert_eq!(it.output[3], "-2");
        assert_eq!(it.output[4], "[[-2، 1]، [1.5، -0.5]]");
        assert_eq!(it.output[5], "[[1، 3]، [2، 4]]");
        assert_eq!(it.output[6], "(3، 7)");
        assert_eq!(it.output[7], "3 + 4ت");
        assert_eq!(it.output[8], "5");
        assert_eq!(it.output[9], "3 - 4ت");
        assert_eq!(it.output[10], "3");
        assert_eq!(it.output[11], "4");
        assert_eq!(it.output[12], "-5 + 10ت");
        assert!(it.output[13].contains("جتا 45"), "{}", it.output[13]);
        // رسم العدد المركب على مستوى أرجاند
        let it = eval_src("ارسم ٣ + ٤ت بلون أحمر\n");
        assert_eq!(it.scene.drawn.len(), 2);
    }

    #[test]
    fn statistics_library() {
        let it = eval_src(
            "درجات = [٢، ٤، ٤، ٤، ٥، ٥، ٧، ٩]\n\
             اطبع الوسط_الحسابي(درجات)\n\
             اطبع وسيط([٣، ١، ٢])\n\
             اطبع منوال([١، ٢، ٢، ٣])\n\
             اطبع تباين(درجات)\n\
             اطبع انحراف_معياري(درجات)\n\
             اطبع مدى(درجات)\n\
             اطبع معامل_الارتباط([١، ٢، ٣]، [٢، ٤، ٦])\n");
        assert_eq!(it.output, vec!["5", "2", "2", "4", "2", "7", "1"]);
        let it = eval_src(
            "ارسم شكل_انتشاري([١، ٢، ٣]، [١، ٤، ٩]) بلون أخضر\n\
             ارسم خط_الانحدار([١، ٢، ٣]، [٢، ٤، ٦]) بلون بنفسجي\n");
        assert_eq!(it.scene.drawn.len(), 2);
    }

    #[test]
    fn scientific_color_gradients() {
        for (name, mode) in [("حراري", "1.0"), ("طبوغرافي", "2.0"), ("بحري", "3.0")] {
            let it = eval_src(&format!("ارسم ع = جا(س) × جتا(ص) بلون {}\n", name));
            assert!(matches!(it.scene.drawn[0],
                Drawn::Surface { gradient: Some(_), .. }));
            for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
                let sh = scene_shader(&it.scene, lang).unwrap();
                assert!(sh.contains(&format!("heightColorMode(f, {})", mode)),
                    "{}", sh);
            }
        }
        // بلا لون: تدرج الارتفاع الافتراضي كما كان
        let it = eval_src("ارسم ع = س² - ص²\n");
        let gl = scene_glsl(&it.scene).unwrap();
        assert!(gl.contains("heightColor(f)"), "{}", gl);
        // طريقة لوّن على معادلة مخزنة
        let it = eval_src("سطح = معادلة ع = جا(س) × جتا(ص)\nارسم سطح.لوّن(حراري)\n");
        assert!(matches!(it.scene.drawn[0],
            Drawn::Surface { gradient: Some(Gradient::Thermal), .. }));
    }

    #[test]
    fn egyptian_terms_phase2() {
        // قائمة مصطلحات المنهج المصري: جبر وهندسة وتفاضل وإحصاء
        let it = eval_src(
            "اطبع عاملي(٥)\n\
             اطبع حل_معادلة_تربيعية(١، -٥، ٦)\n\
             اطبع القانون_العام(١، ٠، ١)\n\
             اطبع مميز(١، -٥، ٦)\n\
             اطبع حد_متتالية_حسابية(٢، ٣، ٤)\n\
             اطبع مجموع_متتالية_حسابية(٢، ٣، ١٠)\n\
             اطبع حد_متتالية_هندسية(٣، ٢، ٤)\n\
             اطبع مجموع_متتالية_هندسية(١، ٢، ٥)\n\
             اطبع مساحة(مستطيل(٤، ٣))\n\
             اطبع مساحة(متوازي_أضلاع(٥، ٢))\n\
             اطبع مساحة(معين(٦، ٤))\n\
             اطبع مساحة(شبه_منحرف(٦، ٤، ٢))\n\
             اطبع حجم(متوازي_مستطيلات(٢، ٣، ٤))\n\
             اطبع المساحة_السطحية(مكعب(٢))\n");
        assert_eq!(it.output[0], "120");
        assert_eq!(it.output[1], "(3، 2)");
        assert!(it.output[2].contains('ت'), "{}", it.output[2]);
        assert_eq!(it.output[3], "1");
        assert_eq!(it.output[4], "11");
        assert_eq!(it.output[5], "155");
        assert_eq!(it.output[6], "24");
        assert_eq!(it.output[7], "31");
        assert_eq!(it.output[8], "12");
        assert_eq!(it.output[9], "10");
        assert_eq!(it.output[10], "12");
        assert_eq!(it.output[11], "10");
        assert_eq!(it.output[12], "24");
        assert_eq!(it.output[13], "24");
    }


    #[test]
    fn lateral_total_area_and_farq_alias() {
        // لقطتا محمد: مساحة_جانبية كانت غير معرّفة، و«فرق» غير معرّف
        let it = eval_src(
            "اطبع مساحة_جانبية(أسطوانة(نق: ٣، ارتفاع: ٥))\n\
             اطبع مساحة_كلية(أسطوانة(٣، ٥))\n\
             اطبع المساحة_الجانبية(مخروط(٣، ٤))\n\
             اطبع مساحة_كلية(مخروط(٣، ٤))\n\
             اطبع مساحة_جانبية(متوازي_مستطيلات(٤، ٢، ٣))\n\
             اطبع مساحة_كلية(متوازي_مستطيلات(٤، ٢، ٣))\n\
             اطبع أسطوانة(٢، ٥).مساحة_جانبية()\n\
             ارسم ص = قا(س) + مقياس(س)\n\
             ارسم متوازي_مستطيلات(طول: ٤، عرض: ٢، ارتفاع: ٣) فرق حلقة(٤، ١)\n");
        let pi = std::f64::consts::PI;
        let num = |i: usize| it.output[i].parse::<f64>().unwrap();
        assert!((num(0) - 2.0 * pi * 3.0 * 5.0).abs() < 1e-3, "{}", it.output[0]);
        assert!((num(1) - 2.0 * pi * 3.0 * 8.0).abs() < 1e-3);
        // مخروط نق=٣ ع=٤ => الراسم ل=٥: جانبية ١٥ط، كلية ٢٤ط
        assert!((num(2) - 15.0 * pi).abs() < 1e-3);
        assert!((num(3) - 24.0 * pi).abs() < 1e-3);
        assert_eq!(it.output[4], "36"); // ٢(٤+٢)×٣
        assert_eq!(it.output[5], "52"); // ٢(٨+٦+١٢)
        assert!((num(6) - 2.0 * pi * 2.0 * 5.0).abs() < 1e-3);
        assert_eq!(it.scene.drawn.len(), 2);
        // فرق = طرح في الشيدرين أيضًا (بوليان واحد)
        assert!(scene_glsl(&it.scene).unwrap().contains("max("));
        // لا مساحة جانبية للكرة: رسالة عربية لا رقم مخترع
        let err = run_source("اطبع مساحة_جانبية(كرة(٣))\n").err().unwrap();
        assert!(err.contains("لا مساحة جانبية"), "{}", err);
    }

    #[test]
    fn export_stl_binary_and_svg() {
        // STL ثنائي: مكعب مطروح منه كرة (فرق) — ترويسة وعدد وحجم سليم
        let it = eval_src("ارسم مكعب(٤) فرق كرة(٢٫٦)\n");
        let stl = scene_stl_bytes(&it.scene).unwrap();
        assert!(!stl.starts_with(b"solid"), "Binary لا ASCII");
        let count = u32::from_le_bytes([stl[80], stl[81], stl[82], stl[83]]) as usize;
        assert!(count > 500, "مثلثات كافية: {}", count);
        assert_eq!(stl.len(), 84 + count * 50);
        // كل الناظمات وحدوية تقريبًا وكل الإحداثيات منتهية داخل الحدود
        for i in 0..count {
            let base = 84 + i * 50;
            let f = |o: usize| f32::from_le_bytes(
                [stl[base + o], stl[base + o + 1], stl[base + o + 2],
                 stl[base + o + 3]]);
            let nlen = (f(0).powi(2) + f(4).powi(2) + f(8).powi(2)).sqrt();
            assert!((nlen - 1.0).abs() < 0.01, "ناظم {}", nlen);
            for o in (12..48).step_by(4) {
                assert!(f(o).is_finite() && f(o).abs() < 3.0);
            }
        }
        // اتجاه المثلثات للخارج: الحجم الموقّع موجب (مادة المكعب ناقص الكرة)
        let mut signed_vol = 0.0f64;
        for i in 0..count {
            let base = 84 + i * 50;
            let v: Vec<[f64; 3]> = (0..3).map(|j| {
                let o = base + 12 + j * 12;
                [0, 4, 8].map(|k| f32::from_le_bytes(
                    [stl[o + k], stl[o + k + 1], stl[o + k + 2],
                     stl[o + k + 3]]) as f64)
            }).collect();
            signed_vol += (v[0][0] * (v[1][1] * v[2][2] - v[1][2] * v[2][1])
                - v[0][1] * (v[1][0] * v[2][2] - v[1][2] * v[2][0])
                + v[0][2] * (v[1][0] * v[2][1] - v[1][1] * v[2][0])) / 6.0;
        }
        assert!(signed_vol > 5.0 && signed_vol < 64.0,
                "حجم موقّع {}", signed_vol);
        // سطح وحده يصدَّر شبكة مثلثات
        let it = eval_src("ارسم ع = جا(س) × جتا(ص)\n");
        assert!(scene_stl_bytes(&it.scene).unwrap().len() > 84);
        // لا مجسّم => خطأ عربي واضح
        let it = eval_src("ارسم ص = س²\n");
        assert!(scene_stl_bytes(&it.scene).err().unwrap().contains("STL"));

        // SVG: منحنى ودائرة ضمنية وشكل، محاور س/ص وأرقام عربية
        let it = eval_src(
            "ارسم ص = س² بلون أزرق\nارسم س² + ص² = ٢٥\n\
             ارسم مثلث((-٣، -٢)، (٣، -٢)، (٠، ٣)) بلون أخضر\n");
        let svg = scene_svg(&it.scene).unwrap();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("polyline") && svg.contains("<path"));
        assert!(svg.contains("<polygon"));
        assert!(svg.contains(">س<") && svg.contains(">ص<"));
        assert!(svg.contains('٥'), "أرقام تدريج عربية");
        // لا رسم ثنائي => خطأ عربي واضح
        let it = eval_src("ارسم كرة(٢)\n");
        assert!(scene_svg(&it.scene).err().unwrap().contains("SVG"));
    }

    #[test]
    fn arabic_error_for_undefined() {
        let err = run_source("اطبع مجهول\n").err().unwrap();
        assert!(err.contains("غير معرّف"));
    }
    #[test]
    fn qa_audit_curriculum_aliases() {
        // تدقيق QA: مرادفات منهج مصر التي كانت مكسورة فعليًا
        let it = eval_src("اطبع باي\nاطبع π\nاطبع هـ\nاطبع معكوس_جا(١)\nاطبع جا⁻¹(١)\nاطبع |-٥|\nاطبع وسط_حسابي([١، ٢، ٣])\nاطبع وسط([١، ٢، ٣])\nارسم مستوى\nارسم مستوٍ\nارسم مستوي\nد(س) = س²\nاطبع نها(د، عند: ٢)\nاطبع جا((ط÷٦) دائري)\n");
        assert_eq!(it.output[0], it.output[1]);
        assert!(it.output[3].starts_with("1.5708"));
        assert_eq!(it.output[5], "5");
        assert_eq!(it.output[6], "2");
        assert_eq!(it.scene.drawn.len(), 3);
        assert!(run_source("اطبع جذر(-١)\n").is_err());
        assert!(run_source("اطبع لو(٠)\n").is_err());
        assert_eq!(drawn_count_text(0), "لم يُرسم أي عنصر");
    }

    #[test]
    fn drawing_accuracy_split_gradient_and_circle() {
        // المنقسم: المنحنى لا يدخل SDF لوحة 3D (لا أنابيب منقطة فوق المجسمات)
        let it = eval_src("ارسم ص = س² بلون أزرق\nارسم كرة(٢) بلون أخضر\n");
        assert_eq!(scene_view(&it.scene), "split");
        let on_curve = [2.0, 4.0, 0.0];
        assert!(scene_sdf(&it.scene, on_curve, true).0 < 0.0, "أنبوب في 3D اليدوي");
        assert!(scene_sdf(&it.scene, on_curve, false).0 > 0.5, "لا تسرب في المنقسم");
        for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
            let split = scene_shader_view(&it.scene, lang, ViewKind::Split).unwrap();
            assert!(!split.contains("0.045"), "لا أنبوب منحنى في شيدر المنقسم");
            let three = scene_shader_view(&it.scene, lang, ViewKind::ThreeD).unwrap();
            assert!(three.contains("0.045"), "المنحنى أنبوب في 3D اليدوي");
        }
        // سطح وضمني ثلاثي: مسافة مقسومة على التدرج في الشيدرين
        let it = eval_src("ارسم ع = جا(س) × جتا(ص)\nارسم س² + ص² + ع² = ٤\nارسم مخروط(٢، ٣)\n");
        for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
            let sh = scene_shader(&it.scene, lang).unwrap();
            assert!(sh.contains("sqrt(1.0 + gfx*gfx + gfy*gfy)"), "تدرج السطح");
            assert!(sh.contains("sqrt(gx*gx + gy*gy + gz*gz)"), "تدرج الضمني");
            assert!(sh.contains("sdCone"), "مخروط دقيق");
            assert!(!sh.contains("0.15 - 0.02"), "لا معامل مسافة ثابت");
        }
        // مخروط برمجي: على السطح الجانبي صفر، وداخله سالب، وفوق قمته موجب
        let cone = Solid::Cone(Dyn::Const(2.0), Dyn::Const(3.0));
        assert!(sdf_solid(&cone, [1.0, 0.0, 0.0], [0, 0, 0]).0.abs() < 1e-9);
        assert!(sdf_solid(&cone, [0.0, 0.0, 0.0], [0, 0, 0]).0 < 0.0);
        assert!(sdf_solid(&cone, [0.0, 0.0, 2.5], [0, 0, 0]).0 > 0.9);
        // دائرة ضمنية في لوحة غير مربعة: قطراها متساويان (مقياس موحد)
        let it = eval_src("ارسم س² + ص² = ٢٥ بلون أحمر\n");
        let mut cv = Canvas::new(640, 760, [255, 255, 255]);
        render_2d(&mut cv, &it.scene, 0, 0, 640, 760);
        let red: Vec<(usize, usize)> = (0..760).flat_map(|y| (0..640).map(move |x| (x, y)))
            .filter(|&(x, y)| cv.px[y * 640 + x] == [220, 50, 47]).collect();
        let w = red.iter().map(|p| p.0).max().unwrap() - red.iter().map(|p| p.0).min().unwrap();
        let h = red.iter().map(|p| p.1).max().unwrap() - red.iter().map(|p| p.1).min().unwrap();
        assert!((w as i32 - h as i32).abs() <= 3, "الدائرة دائرة: {}×{}", w, h);
    }

}
