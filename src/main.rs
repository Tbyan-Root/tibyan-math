// تبيان (Tibyan) — لغة برمجة عربية لتعليم الرياضيات والعرض ثلاثي الأبعاد
// امتداد الملفات: .tbn — الكتل بالمسافة البادئة — المتغيرات الافتراضية: س ص ع
// النموذج الأول: Lexer + Parser + مفسر + محرك رسم برمجي (SDF) يصدّر PNG.
// Rust std فقط، بلا مكتبات خارجية: نواة محمولة للينكس وويندوز والموبايل.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::process::exit;

include!("axis_font.rs");

// ============================== Lexer ==============================

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    /// عدد حرفي دقيق (صحيح أو عشري منتهٍ) بسطًا ومقامًا مختصرين
    Rat(i64, i64),
    /// عشري حرفي دقيق (١٢٣٫٥) يُعرض عشريًا كما كُتب لا كسرًا
    Dec(i64, i64),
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
    "حراري", "طبوغرافي", "بحري", "جذور", "قيم_قصوي", "قيم_عظمي", "قيم_صغري",
    "نقط_انقلاب", "حل_نظام", "اشتقاق", "تبسيط", "كسر",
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
                let mut digits: Vec<u32> = Vec::new();
                while i < chars.len() {
                    if let Some(d) = digit_val(chars[i]) {
                        val = val * 10.0 + d as f64;
                        digits.push(d);
                        i += 1;
                    } else { break; }
                }
                let mut frac_len = 0usize;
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
                            digits.push(d);
                            frac_len += 1;
                            i += 1;
                        } else { break; }
                    }
                }
                // الحرفي الصحيح/العشري المنتهي كسر دقيق ما دام بسطه ومقامه
                // داخل i64 (٠٫١ = ١/١٠ تمامًا)؛ الأضخم يترقى إلى f64.
                let exact = if digits.len() <= 18 {
                    let mut num: i128 = 0;
                    for d in &digits { num = num * 10 + *d as i128; }
                    let den = 10i128.pow(frac_len as u32);
                    rational_pair(num, den)
                } else { None };
                toks.push(Token { tok: match exact {
                    Some((n, d)) if frac_len > 0 => Tok::Dec(n, d),
                    Some((n, d)) => Tok::Rat(n, d),
                    None => Tok::Num(val),
                }, line });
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
                if ["..", "+=", "-=", "*=", "==", "!=", "<=", ">=", "≠", "≤", "≥"].contains(&two.as_str()) {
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
    /// كسر دقيق حرفي/رمزي مختصر، مقامه موجب دائمًا
    Rational(i64, i64),
    /// عشري حرفي دقيق مختصر، عرضه عشري (١٢٣٫٥ لا ٢٤٧/٢)
    Decimal(i64, i64),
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
    /// متباينة قيمة قائمة بذاتها: معادلة ص <= س² (تُظلَّل عند رسمها)
    Inequality(Box<Expr>, Box<Expr>, String),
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
    Inequality { lhs: Expr, rhs: Expr, op: String, color: Option<Expr> },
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
        Expr::Equation(a, b) | Expr::Inequality(a, b, _) => { vars_used(a, out); vars_used(b, out); }
        _ => {}
    }
}

// ============================== حدود الأمان ==============================

/// أقصى عمق تعشيش في المحلل النحوي (أقواس/تعابير متداخلة)
const MAX_PARSE_DEPTH: usize = 128;
/// أقصى عدد عناصر في المشهد — يحمي ذاكرة الموبايل من شيدرات عملاقة
const MAX_SCENE_ITEMS: usize = 2_000;

/// تحقق موحد من عدد/تكرار قبل أي تحويل `as usize` أو تخصيص ذاكرة:
/// يرفض غير المنتهي والسالب وخارج النطاق وغير الصحيح برسالة عربية.
fn checked_count(val: f64, min: usize, max: usize, name: &str) -> Result<usize, String> {
    if !val.is_finite() {
        return Err(format!("«{name}» تحتاج عددًا منتهيًا صحيحًا"));
    }
    if val < min as f64 || val > max as f64 {
        return Err(format!(
            "«{name}» تقبل عددًا بين {min} و{max} فقط (وصل {val})"));
    }
    if val.fract() != 0.0 {
        return Err(format!("«{name}» تحتاج عددًا صحيحًا (وصل {val})"));
    }
    Ok(val as usize)
}

// ============================== Parser ==============================

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    depth: usize,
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
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            self.depth -= 1;
            return Err(format!(
                "خطأ في السطر {}: تعشيش الكتل أعمق من الحد المسموح ({})",
                self.line(), MAX_PARSE_DEPTH));
        }
        let out = self.parse_block_inner();
        self.depth -= 1;
        out
    }
    fn parse_block_inner(&mut self) -> Result<Vec<Stmt>, String> {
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
        // ارسم ص <= س² — المتباينة تُظلَّل منطقتها، وحدّها خط متصل إن
        // كانت غير صارمة (<=/>=) وخفيف إن كانت صارمة (</>)
        let item = if let Expr::Binary(op, a, b) = &lhs {
            if ["<", ">", "≤", "≥"].contains(&op.as_str()) {
                DrawItem::Inequality { lhs: (**a).clone(), rhs: (**b).clone(),
                                       op: op.clone(), color: None }
            } else if self.is_sym("=") {
                self.bump();
                let rhs = self.parse_expr()?;
                DrawItem::Equation { lhs, rhs, color: None }
            } else {
                DrawItem::Value { expr: lhs, color: None, at: None }
            }
        } else if self.is_sym("=") {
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
            DrawItem::Inequality { lhs, rhs, op, .. } =>
                DrawItem::Inequality { lhs, rhs, op, color },
            DrawItem::Value { expr, .. } => DrawItem::Value { expr, color, at },
        })
    }

    // أولويات: أو < و < مقارنة < بوليان مجسمات < جمع < ضرب/ضمني < أس < أحادي
    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            self.depth -= 1;
            return Err(format!(
                "خطأ في السطر {}: تعشيش الأقواس والتعابير أعمق من الحد المسموح ({})",
                self.line(), MAX_PARSE_DEPTH));
        }
        let out = self.parse_or();
        self.depth -= 1;
        out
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
            // <= و>= و!= صور أسكية مقبولة توحَّد إلى ≤ و≥ و≠
            Tok::Sym(s) if s == "<=" => Some("≤".to_string()),
            Tok::Sym(s) if s == ">=" => Some("≥".to_string()),
            Tok::Sym(s) if s == "!=" => Some("≠".to_string()),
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
            self.depth += 1;
            if self.depth > MAX_PARSE_DEPTH {
                self.depth -= 1;
                return Err(format!(
                    "خطأ في السطر {}: تعشيش الأسس أعمق من الحد المسموح ({})",
                    self.line(), MAX_PARSE_DEPTH));
            }
            let rhs = self.parse_pow();
            self.depth -= 1;
            return Ok(Expr::Binary("^".into(), Box::new(lhs), Box::new(rhs?)));
        }
        Ok(lhs)
    }
    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.is_sym("-") || self.is_kw("ليس") {
            let op = if self.is_sym("-") { "-" } else { "ليس" };
            self.bump();
            self.depth += 1;
            if self.depth > MAX_PARSE_DEPTH {
                self.depth -= 1;
                return Err(format!(
                    "خطأ في السطر {}: تعشيش التعابير أعمق من الحد المسموح ({})",
                    self.line(), MAX_PARSE_DEPTH));
            }
            let inner = self.parse_unary();
            self.depth -= 1;
            return Ok(Expr::Unary(op.into(), Box::new(inner?)));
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
            Tok::Rat(n, d) => Ok(Expr::Rational(n, d)),
            Tok::Dec(n, d) => Ok(Expr::Decimal(n, d)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(name) => {
                // دائرة = معادلة س² + ص² = ٢٥ — معادلة قيمة تُخزَّن ثم تُرسم
                if name == "معادله" {
                    let lhs = self.parse_expr()?;
                    if let Expr::Binary(op, a, b) = &lhs {
                        if ["<", ">", "≤", "≥"].contains(&op.as_str()) {
                            return Ok(Expr::Inequality(
                                a.clone(), b.clone(), op.clone()));
                        }
                    }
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
                // بوابة الرسم: الكسر الدقيق يتحول f64 هنا فقط
                Ok(v) => v.as_num().ok().filter(|n| n.is_finite()).unwrap_or(0.0),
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
    /// كسر دقيق مختصر (بسط، مقام موجب): ١÷٣ يبقى 1/3 لا 0.3333.
    /// يعيش في المفسر والعرض فقط؛ عند الرسم/الشيدر/الحلّال يتحول f64.
    Rational(i64, i64),
    /// عشري حرفي دقيق: حسابه كالكسر وعرضه كما كُتب
    Decimal(i64, i64),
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
    /// متباينة مخزَّنة مع بيئتها: منطقة = معادلة ص <= س²
    Inequality(Expr, Expr, String, HashMap<String, Value>),
    /// تعبير رمزي مبسّط قابل للطباعة والرسم: ناتج اشتقاق/تبسيط
    Symbolic(Expr, HashMap<String, Value>),
    Nil,
}


// ================= الكسور الدقيقة (Rational) =================
// قاعدة خارطة الطريق: الدقة داخل المفسر والعرض، وf64 عند بوابة
// الرسم/الشيدر/الحلّال العددي فقط. كل عملية مختصرة بـGCD، ووسيط
// i128 مُتحقق منه؛ فإن خرج الناتج المختصر عن i64 ترقّى إلى f64
// بسلاسة — لا panic ولا التفاف صامت أبدًا.

/// عرض عشري دقيق لكسر مقامه من عوامل ٢ و٥ فقط (عشري منتهٍ)
fn decimal_display(n: i64, d: i64) -> String {
    if d == 1 { return format!("{}", n); }
    let sign = if n < 0 { "-" } else { "" };
    let (mut rem, den) = ((n as i128).unsigned_abs(), d as u128);
    let int = rem / den;
    rem %= den;
    let mut frac = String::new();
    while rem != 0 && frac.len() < 18 {
        rem *= 10;
        frac.push_str(&(rem / den).to_string());
        rem %= den;
    }
    format!("{}{}.{}", sign, int, frac.trim_end_matches('0'))
}

fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.unsigned_abs() as i128;
    b = b.unsigned_abs() as i128;
    while b != 0 { let r = a % b; a = b; b = r; }
    a
}

/// اختصار بسط/مقام وتوحيد إشارة المقام؛ None إن لم يسع i64.
fn rational_pair(num: i128, den: i128) -> Option<(i64, i64)> {
    if den == 0 { return None; }
    let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
    if num == 0 { return Some((0, 1)); }
    let g = gcd_i128(num, den).max(1);
    let (num, den) = (num / g, den / g);
    Some((i64::try_from(num).ok()?, i64::try_from(den).ok()?))
}
fn rational_value(num: i128, den: i128) -> Option<Value> {
    rational_pair(num, den).map(|(n, d)| Value::Rational(n, d))
}
/// الزوج الدقيق لقيمة إن كانت كسرًا أو عددًا صحيحًا ممثَّلًا تمامًا في f64
fn exact_pair(v: &Value) -> Option<(i64, i64)> {
    match v {
        Value::Rational(n, d) | Value::Decimal(n, d) => Some((*n, *d)),
        Value::Num(n) if n.is_finite() && n.fract() == 0.0
            && n.abs() <= 9_007_199_254_740_992.0 => Some((*n as i64, 1)),
        _ => None,
    }
}

/// عملية حسابية/مقارنة بين قيمتين: دقيقة إن أمكن، وإلا f64،
/// مع تمرير المركّب/المتجه/المصفوفة إلى binary_algebra.
fn arith_values(op: &str, l: &Value, r: &Value) -> Result<Value, String> {
    if let (Some((a, b)), Some((c, d))) = (exact_pair(l), exact_pair(r)) {
        let (a, b, c, d) = (a as i128, b as i128, c as i128, d as i128);
        let exact = match op {
            "+" => a.checked_mul(d).zip(b.checked_mul(d)).zip(c.checked_mul(b))
                .and_then(|((ad, bd), cb)| ad.checked_add(cb).map(|n| (n, bd))),
            "-" => a.checked_mul(d).zip(b.checked_mul(d)).zip(c.checked_mul(b))
                .and_then(|((ad, bd), cb)| ad.checked_sub(cb).map(|n| (n, bd))),
            "×" => a.checked_mul(c).zip(b.checked_mul(d)),
            "÷" => {
                if c == 0 { return Err("القسمة على صفر".into()); }
                a.checked_mul(d).zip(b.checked_mul(c))
            }
            "^" if d == 1 && (-64..=64).contains(&c) => {
                if a == 0 && c < 0 { return Err("القسمة على صفر".into()); }
                let e = c.unsigned_abs() as u32;
                match (a.checked_pow(e), b.checked_pow(e)) {
                    (Some(n), Some(m)) =>
                        Some(if c < 0 { (m, n) } else { (n, m) }),
                    _ => None,
                }
            }
            "==" => return Ok(Value::Bool(a * d == c * b)),
            "≠" => return Ok(Value::Bool(a * d != c * b)),
            "<" => return Ok(Value::Bool(a * d < c * b)),
            ">" => return Ok(Value::Bool(a * d > c * b)),
            "≤" => return Ok(Value::Bool(a * d <= c * b)),
            "≥" => return Ok(Value::Bool(a * d >= c * b)),
            _ => None,
        };
        if let Some((n, m)) = exact {
            if let Some(v) = rational_value(n, m) { return Ok(v); }
            // فيضان i64 بعد الاختصار: ترقية سلسة إلى f64 أدناه
        }
    }
    // كسر مع مركّب/متجه/مصفوفة: يتحول f64 عند هذه البوابة
    let demote = |v: &Value| match v {
        Value::Rational(n, d) | Value::Decimal(n, d) =>
            Value::Num(*n as f64 / *d as f64),
        other => other.clone(),
    };
    if let Some(v) = binary_algebra(op, &demote(l), &demote(r))? {
        return Ok(v);
    }
    let (x, y) = (l.as_num()?, r.as_num()?);
    Ok(match op {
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

impl Value {
    fn as_num(&self) -> Result<f64, String> {
        match self {
            Value::Num(n) => Ok(*n),
            Value::Rational(n, d) | Value::Decimal(n, d) =>
                Ok(*n as f64 / *d as f64),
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
            Value::Rational(n, _) | Value::Decimal(n, _) => *n != 0,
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
            Value::Rational(n, d) => if *d == 1 {
                format!("{}", n)
            } else {
                format!("{}/{}", n, d)
            },
            Value::Decimal(n, d) => decimal_display(*n, *d),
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
            Value::Inequality(lhs, rhs, op, _) => format!("{} {} {}",
                expr_to_string(lhs), op, expr_to_string(rhs)),
            Value::Symbolic(e, _) => expr_to_string(e),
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

/// لوحة ألوان افتراضية متباينة: كل عنصر بلا «بلون» يأخذ لونًا مختلفًا
/// عن سابقه، فلا يطابق المماس المنحنى ولا تختفي العناصر فوق بعضها.
const DEFAULT_PALETTE: [Rgb; 8] = [
    [38, 110, 220], [220, 50, 47], [22, 160, 90], [240, 130, 40],
    [150, 80, 200], [0, 150, 180], [212, 160, 32], [240, 100, 160],
];
fn darkened(c: Rgb, k: f64) -> Rgb {
    c.map(|v| (v as f64 * k).clamp(0.0, 255.0) as u8)
}

/// خطوة تدريج «لطيفة» ١/٢/٥×١٠^ن لشبكة المحاور عند أي تقريب.
fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 { return 1.0; }
    let pow = 10f64.powf(raw.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * pow >= raw { return m * pow; }
    }
    10.0 * pow
}

// ============================== المشهد ==============================

#[derive(Clone)]
enum Drawn {
    Curve2D { expr: Expr, env: HashMap<String, Value>, color: Rgb },          // ص = f(س)
    Implicit2D { expr: Expr, env: HashMap<String, Value>, color: Rgb },       // f(س,ص)=0
    /// منطقة متباينة مظللة: expr سالب داخل المنطقة (lhs-rhs أو عكسه)
    Inequality { expr: Expr, env: HashMap<String, Value>, color: Rgb, strict: bool },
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
    /// أرقام تدريج المحاور مشرقية (٠١٢٣) افتراضيًا كخصائص GeoGebra، أو غربية
    axis_eastern: bool,
    /// منظور يدوي من الواجهة: None تلقائي، وإلا 2D/3D/منقسم
    view_override: Option<ViewKind>,
}
impl Default for Scene {
    fn default() -> Self {
        Scene { drawn: Vec::new(), sliders: Vec::new(), show_axes: true, axis_eastern: true,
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
        | Drawn::Inequality { expr, .. }
        | Drawn::Polar { expr, .. } | Drawn::Surface { expr, .. }
        | Drawn::Implicit3D { expr, .. } => expr_uses(expr),
        Drawn::Solid(s, _) => solid_uses(s),
        Drawn::Shape(Shape2D::AreaUnder { expr, .. }, _) => expr_uses(expr),
        Drawn::Shape(..) => false,
    })
}

/// حدود رسم 2D للاحتواء التلقائي: (مركز س، مركز ص، نصف المدى).
/// المدى لا يقل عن الافتراضي ٦٫٥، ويتسع بهامش ١٠٪ إن خرج شكل/منحنى
/// عنه حتى لا تُقصّ الحواف على شاشة موبايل طولية.
fn scene_bounds_2d(scene: &Scene) -> (f64, f64, f64) {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    let mut grow = |x: f64, y: f64| {
        if x.is_finite() && y.is_finite() && x.abs() <= 60.0 && y.abs() <= 60.0 {
            lo[0] = lo[0].min(x); lo[1] = lo[1].min(y);
            hi[0] = hi[0].max(x); hi[1] = hi[1].max(y);
        }
    };
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Curve2D { expr, env, .. } => {
                for i in 0..=240 {
                    let x = -6.5 + 13.0 * i as f64 / 240.0;
                    let y = eval_at(expr, env, x, 0.0, 0.0);
                    // لا ندع فرعًا هاربًا لخط تقارب يبتلع المشهد كله:
                    // المنحنى غير المحدود يُقاس داخل نافذة العرض الافتراضية
                    if y.is_finite() && y.abs() <= 6.5 { grow(x, y); }
                }
            }
            Drawn::Polar { expr, env, .. } => {
                for i in 0..=240 {
                    let th = 2.0 * std::f64::consts::PI * i as f64 / 240.0;
                    let r = eval_at(expr, env, th, 0.0, 0.0);
                    if r.is_finite() && r.abs() <= 20.0 {
                        grow(r * th.cos(), r * th.sin());
                    }
                }
            }
            Drawn::Implicit2D { expr, env, .. } | Drawn::Inequality { expr, env, .. } => {
                // مسح إشارة خشن حتى ±٢٠: أين يعبر الحقل الصفر؟
                let n = 80usize;
                let mut prev_row: Vec<f64> = Vec::new();
                for j in 0..=n {
                    let y = 20.0 - 40.0 * j as f64 / n as f64;
                    let mut prev = f64::NAN;
                    for i in 0..=n {
                        let x = -20.0 + 40.0 * i as f64 / n as f64;
                        let v = eval_at(expr, env, x, y, 0.0);
                        if v.is_finite() {
                            if prev.is_finite() && (prev < 0.0) != (v < 0.0) {
                                grow(x, y);
                            }
                            if j > 0 && prev_row[i].is_finite()
                                && (prev_row[i] < 0.0) != (v < 0.0) {
                                grow(x, y);
                            }
                        }
                        prev = v;
                        if j == 0 { prev_row.push(v); } else { prev_row[i] = v; }
                    }
                }
            }
            Drawn::Shape(shape, _) => match shape {
                Shape2D::Segment(a, b) => { grow(a[0], a[1]); grow(b[0], b[1]); }
                Shape2D::Ray(a, _) => grow(a[0], a[1]),
                Shape2D::Polygon(pts, _) | Shape2D::Points(pts) => {
                    for q in pts { grow(q[0], q[1]); }
                }
                Shape2D::Circle(c, r) => {
                    grow(c[0] - r, c[1] - r); grow(c[0] + r, c[1] + r);
                }
                Shape2D::AreaUnder { expr, env, a, b, .. } => {
                    grow(*a, 0.0); grow(*b, 0.0);
                    for i in 0..=80 {
                        let x = a + (b - a) * i as f64 / 80.0;
                        let y = eval_at(expr, env, x, 0.0, 0.0);
                        if y.is_finite() && y.abs() <= 30.0 { grow(x, y); }
                    }
                }
            },
            _ => {}
        }
    }
    if !lo[0].is_finite() { return (0.0, 0.0, 6.5); }
    // احتواء الأصل دائمًا حتى تبقى المحاور ظاهرة
    lo[0] = lo[0].min(0.0); lo[1] = lo[1].min(0.0);
    hi[0] = hi[0].max(0.0); hi[1] = hi[1].max(0.0);
    let center = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let half = ((hi[0] - lo[0]) / 2.0).max((hi[1] - lo[1]) / 2.0);
    (center[0], center[1], (half * 1.10).max(6.5))
}

/// معلومات المشهد للواجهة (JSON): المنزلقات وهل يستخدم «زمن».
fn scene_info_json(interp: &Interp) -> String {
    let sliders: Vec<String> = interp.scene.sliders.iter().map(|s| format!(
        "{{\"name\":\"{}\",\"min\":{},\"max\":{},\"step\":{},\"value\":{}}}",
        s.name, s.min, s.max, s.step, s.value)).collect();
    let (bcx, bcy, brange) = scene_bounds_2d(&interp.scene);
    format!("{{\"sliders\":[{}],\"usesTime\":{},\"drawn\":{},\"view\":\"{}\",\
             \"bounds2d\":{{\"cx\":{},\"cy\":{},\"range\":{}}}}}",
        sliders.join(","), scene_uses_time(&interp.scene),
        interp.scene.drawn.len(), scene_view(&interp.scene), bcx, bcy, brange)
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
    color_cursor: usize,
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
                 call_depth: 0, digits_eastern: false, color_cursor: 0 }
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
            Stmt::DigitMode(eastern) => { self.digits_eastern = *eastern; self.scene.axis_eastern = *eastern; }
            Stmt::Assign(name, e) => {
                let v = self.eval(e)?;
                self.vars.insert(name.clone(), v);
            }
            Stmt::AugAssign(name, op, e) => {
                // الإسناد المركب يحفظ الدقة: كسر += كسر يبقى كسرًا
                let cur = self.vars.get(name).cloned()
                    .ok_or_else(|| format!("الاسم «{}» غير معرّف", name))?;
                let rhs = self.eval(e)?;
                let base = match op.as_str() {
                    "+=" => "+", "-=" => "-", "*=" => "×", _ => "+",
                };
                let v = arith_values(base, &cur, &rhs)?;
                self.vars.insert(name.clone(), v);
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

    /// لون افتراضي متباين عن آخر عنصر مرسوم (لوحة دوّارة)
    fn next_default_color(&mut self) -> Rgb {
        let last = self.scene.drawn.last().map(|d| match d {
            Drawn::Curve2D { color, .. } | Drawn::Implicit2D { color, .. }
            | Drawn::Inequality { color, .. }
            | Drawn::Polar { color, .. } | Drawn::Surface { color, .. }
            | Drawn::Implicit3D { color, .. } | Drawn::Solid(_, color)
            | Drawn::Shape(_, color) => *color,
        });
        for _ in 0..DEFAULT_PALETTE.len() {
            let c = DEFAULT_PALETTE[self.color_cursor % DEFAULT_PALETTE.len()];
            self.color_cursor += 1;
            if Some(c) != last { return c; }
        }
        DEFAULT_PALETTE[0]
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

    fn push_drawn(&mut self, drawn: Drawn) -> Result<(), String> {
        if self.scene.drawn.len() >= MAX_SCENE_ITEMS {
            return Err(format!(
                "تجاوز المشهد الحد الأقصى لعناصر الرسم ({MAX_SCENE_ITEMS} عنصرًا)؛ \
                 قلّل عدد العناصر لحماية ذاكرة الجهاز"));
        }
        self.scene.drawn.push(drawn);
        Ok(())
    }
    fn push_equation(&mut self, lhs0: &Expr, rhs0: &Expr,
                     env: HashMap<String, Value>, color: Rgb,
                     gradient: Option<Gradient>) -> Result<(), String> {
        // تضمين الدوال الرياضية المعرّفة من المستخدم في الـIR نفسه،
        // فتُترجم المعادلة إلى شيدر GPU بدل التراجع إلى PNG.
        let lhs_in = expand_symbolic_calls(
            &inline_math(lhs0, &self.math_funcs, 0),
            Some(&self.math_funcs), &env);
        let rhs_in = expand_symbolic_calls(
            &inline_math(rhs0, &self.math_funcs, 0),
            Some(&self.math_funcs), &env);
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
        self.push_drawn(drawn)
    }

    fn push_inequality(&mut self, lhs0: &Expr, rhs0: &Expr, op: &str,
                       env: HashMap<String, Value>, color: Rgb)
        -> Result<(), String> {
        let lhs = inline_math(lhs0, &self.math_funcs, 0);
        let rhs = inline_math(rhs0, &self.math_funcs, 0);
        // expr سالب داخل المنطقة دائمًا: <=/< تعني lhs-rhs<0، و>=/> عكسه
        let expr = if op == "<=" || op == "≤" || op == "<" {
            Expr::Binary("-".into(), Box::new(lhs), Box::new(rhs))
        } else {
            Expr::Binary("-".into(), Box::new(rhs), Box::new(lhs))
        };
        self.push_drawn(Drawn::Inequality {
            expr, env, color, strict: op == "<" || op == ">" })
    }

    fn exec_draw(&mut self, item: &DrawItem) -> Result<(), String> {
        match item {
            DrawItem::Equation { lhs, rhs, color } => {
                // سطح بلا لون محدد: تدرج الارتفاع؛ و«بلون حراري» يختار تدرجه
                let none_given = color.is_none();
                let fallback = if none_given { self.next_default_color() }
                    else { [38, 110, 220] };
                let (color, gradient) =
                    self.color_or_gradient(color, fallback)?;
                let gradient = gradient.or(
                    if none_given { Some(Gradient::Height) } else { None });
                let env = self.vars.clone();
                self.push_equation(lhs, rhs, env, color, gradient)?;
            }
            DrawItem::Inequality { lhs, rhs, op, color } => {
                let fallback = if color.is_none() { self.next_default_color() }
                    else { [38, 110, 220] };
                let (color, _) = self.color_or_gradient(color, fallback)?;
                let env = self.vars.clone();
                self.push_inequality(lhs, rhs, op, env, color)?;
            }
            DrawItem::Value { expr, color, at } => {
                let color_expr_none = color.is_none();
                let fallback = if color_expr_none { self.next_default_color() }
                    else { [212, 160, 32] };
                let (color, gradient) =
                    self.color_or_gradient(color, fallback)?;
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
                        self.push_drawn(Drawn::Solid(solid, color))?;
                    }
                    Value::Equation(lhs, rhs, env, stored) => {
                        let g = gradient.or(stored).or(
                            if color_expr_none { Some(Gradient::Height) } else { None });
                        self.push_equation(&lhs, &rhs, env, color, g)?;
                    }
                    Value::Shape(shape) => {
                        let c = color;
                        self.push_drawn(Drawn::Shape(*shape, c))?;
                    }
                    Value::Inequality(lhs, rhs, op, env) => {
                        self.push_inequality(&lhs, &rhs, &op, env, color)?;
                    }
                    // ناتج اشتقاق/تبسيط يُرسم منحنى ص = التعبير الرمزي
                    Value::Symbolic(expr, env) => {
                        self.push_drawn(Drawn::Curve2D { expr, env, color })?;
                    }
                    // العدد المركب على مستوى أرجاند: نقطة وقطعة من نقطة الأصل
                    Value::Complex(a, b) => {
                        let c = color;
                        self.push_drawn(Drawn::Shape(
                            Shape2D::Segment([0.0, 0.0], [a, b]), c))?;
                        self.push_drawn(Drawn::Shape(
                            Shape2D::Points(vec![[a, b]]), c))?;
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
        Expr::Inequality(a, b, op) => Expr::Inequality(
            Box::new(inline_math(a, funcs, depth + 1)),
            Box::new(inline_math(b, funcs, depth + 1)), op.clone()),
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
        Expr::Inequality(a, b, op) => Expr::Inequality(
            Box::new(subst(a, map)), Box::new(subst(b, map)), op.clone()),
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
        Expr::Rational(n, d) | Expr::Decimal(n, d) =>
            Dyn::Const(*n as f64 / *d as f64),
        _ => Dyn::Expr(match funcs {
            Some(f) => inline_math(e, f, 0),
            None => e.clone(),
        }, vars.clone()),
    }
}

// ================= مكتبات المرحلة 2 (هندسة/تحليل/جبر/إحصاء) =================
// كلها داخل نواة Rust std فقط، وبمصطلحات منهج الرياضيات المصري بالضبط.

/// التكامل المحدد عدديًا: سمبسون تكيفي (f64) يتعمق حيث ينحني المنحنى
/// حتى خطأ ~١e-١٠، بدل خطوة ثابتة تضيع الدقة عند القمم الحادة.
fn integral(expr: &Expr, env: &HashMap<String, Value>, a: f64, b: f64) -> f64 {
    fn simpson(fa: f64, fm: f64, fb: f64, a: f64, b: f64) -> f64 {
        (b - a) / 6.0 * (fa + 4.0 * fm + fb)
    }
    fn adapt(expr: &Expr, env: &HashMap<String, Value>, a: f64, b: f64,
             fa: f64, fm: f64, fb: f64, whole: f64, tol: f64, depth: usize) -> f64 {
        let m = (a + b) / 2.0;
        let lm = (a + m) / 2.0;
        let rm = (m + b) / 2.0;
        let flm = eval_at(expr, env, lm, 0.0, 0.0);
        let frm = eval_at(expr, env, rm, 0.0, 0.0);
        let left = simpson(fa, flm, fm, a, m);
        let right = simpson(fm, frm, fb, m, b);
        let err = left + right - whole;
        if depth == 0 || !err.is_finite() || err.abs() <= 15.0 * tol {
            // تصحيح ريتشاردسون: يرفع رتبة الدقة درجتين
            let v = left + right + err / 15.0;
            return if v.is_finite() { v } else { 0.0 };
        }
        adapt(expr, env, a, m, fa, flm, fm, left, tol / 2.0, depth - 1)
            + adapt(expr, env, m, b, fm, frm, fb, right, tol / 2.0, depth - 1)
    }
    if a == b { return 0.0; }
    let (a, b, sign) = if a < b { (a, b, 1.0) } else { (b, a, -1.0) };
    let m = (a + b) / 2.0;
    let fa = eval_at(expr, env, a, 0.0, 0.0);
    let fm = eval_at(expr, env, m, 0.0, 0.0);
    let fb = eval_at(expr, env, b, 0.0, 0.0);
    // عند تفرد طرفي (مثل ١/جذر س عند صفر) نبدأ من جوار صغير جدًا
    let fa = if fa.is_finite() { fa }
        else { eval_at(expr, env, a + (b - a) * 1e-9, 0.0, 0.0) };
    let fb = if fb.is_finite() { fb }
        else { eval_at(expr, env, b - (b - a) * 1e-9, 0.0, 0.0) };
    let whole = simpson(fa, fm, fb, a, b);
    sign * adapt(expr, env, a, b, fa, fm, fb, whole,
                 1e-10 * (1.0 + whole.abs()), 18)
}

/// المشتقة عدديًا عند نقطة (ميل المماس): فرق مركزي خماسي النقاط
/// بخطوة متكيفة مع مقدار س — دقة أعلى بكثير من فرق بسيط.
fn derivative_at(expr: &Expr, env: &HashMap<String, Value>, x: f64) -> f64 {
    let h = 1e-4 * (1.0 + x.abs());
    let f = |t: f64| eval_at(expr, env, t, 0.0, 0.0);
    (-f(x + 2.0 * h) + 8.0 * f(x + h) - 8.0 * f(x - h) + f(x - 2.0 * h))
        / (12.0 * h)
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


// ================= الحلّال العددي (برنت) =================
// مسح منتظم لالتقاط تغيّر الإشارة ثم طريقة برنت (استيفاء تربيعي عكسي/
// قاطع مع سقوط آمن إلى التنصيف). حارس خطوط التقارب: لا يُقبل «جذر»
// إلا إذا كانت |د(س)| صغيرة فعلًا قياسًا بمقياس الفترة، فلا تُحسب
// قفزة ١/س عند الصفر جذرًا رغم تغيّر الإشارة.

const MAX_SOLVER_SAMPLES: usize = 2_000;
const MAX_MATRIX_DIM: usize = 128;
const MAX_SYM_NODES: usize = 5_000;

fn brent_root<F: Fn(f64) -> f64>(f: &F, a0: f64, b0: f64,
                                 fa0: f64, fb0: f64) -> Option<f64> {
    if !fa0.is_finite() || !fb0.is_finite() { return None; }
    if fa0 == 0.0 { return Some(a0); }
    if fb0 == 0.0 { return Some(b0); }
    if (fa0 < 0.0) == (fb0 < 0.0) { return None; }
    let (mut a, mut b, mut c) = (a0, b0, b0);
    let (mut fa, mut fb, mut fc) = (fa0, fb0, fb0);
    let (mut d, mut e) = (b - a, b - a);
    for _ in 0..100 {
        if (fb > 0.0 && fc > 0.0) || (fb < 0.0 && fc < 0.0) {
            c = a; fc = fa; d = b - a; e = d;
        }
        if fc.abs() < fb.abs() {
            a = b; b = c; c = a;
            fa = fb; fb = fc; fc = fa;
        }
        let tol = 2.0 * f64::EPSILON * b.abs() + 1e-13;
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol || fb == 0.0 { return Some(b); }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * xm * s, 1.0 - s)
            } else {
                let q0 = fa / fc;
                let r = fb / fc;
                (s * (2.0 * xm * q0 * (q0 - r) - (b - a) * (r - 1.0)),
                 (q0 - 1.0) * (r - 1.0) * (s - 1.0))
            };
            if p > 0.0 { q = -q; }
            p = p.abs();
            let min1 = 3.0 * xm * q - (tol * q).abs();
            let min2 = (e * q).abs();
            if 2.0 * p < min1.min(min2) {
                e = d; d = p / q;
            } else {
                d = xm; e = d;
            }
        } else {
            d = xm; e = d;
        }
        a = b; fa = fb;
        b += if d.abs() > tol { d } else if xm > 0.0 { tol } else { -tol };
        fb = f(b);
        if !fb.is_finite() { return None; }
    }
    Some(b)
}

/// قبول الجذر: |د(س)| < ١e-٧، أو صغيرة قياسًا بقيم طرفي فترة الالتقاط
/// (دالة شديدة الميل جذرها دقيق رغم كبر |د| المطلق؛ وخط التقارب
/// قيمته عند «الجذر» المزعوم عملاقة قياسًا بالطرفين فيُرفض).
fn accept_root<F: Fn(f64) -> f64>(f: &F, x: f64, fa: f64, fb: f64) -> bool {
    let fx = f(x);
    fx.is_finite()
        && (fx.abs() <= 1e-7
            || fx.abs() <= 1e-6 * fa.abs().max(fb.abs()).max(1.0))
}

fn dedupe_sorted(mut xs: Vec<f64>) -> Vec<f64> {
    xs.sort_by(|a, b| a.total_cmp(b));
    let mut out: Vec<f64> = Vec::new();
    for x in xs {
        if x.is_finite()
            && out.last().map(|q: &f64| (x - q).abs() > 1e-7 * (1.0 + x.abs()))
                .unwrap_or(true) {
            out.push(x);
        }
    }
    out
}

/// كل جذور د في [من، إلى]: تغيّر إشارة (برنت) + جذور مماسية
/// (قاع محلي لـ|د| يقترب من الصفر، يُصفّى بالقسم الذهبي على د²).
fn find_roots<F: Fn(f64) -> f64>(f: &F, lo: f64, hi: f64)
    -> Result<Vec<f64>, String> {
    let n = MAX_SOLVER_SAMPLES;
    let step = (hi - lo) / n as f64;
    let xs: Vec<f64> = (0..=n).map(|i| lo + step * i as f64).collect();
    let fs: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
    if fs.iter().filter(|v| **v == 0.0).count() > n / 2 {
        return Err("الدالة صفرية في الفترة كلها، فجذورها لا نهائية".into());
    }
    let mut roots = Vec::new();
    for i in 0..=n {
        if fs[i] == 0.0 { roots.push(xs[i]); }
    }
    for i in 0..n {
        let (fa, fb) = (fs[i], fs[i + 1]);
        if fa.is_finite() && fb.is_finite() && fa != 0.0 && fb != 0.0
            && (fa < 0.0) != (fb < 0.0) {
            if let Some(x) = brent_root(f, xs[i], xs[i + 1], fa, fb) {
                if accept_root(f, x, fa, fb) { roots.push(x); }
            }
        }
    }
    // جذر مماسي لا يغيّر الإشارة: (س-١)²
    for i in 1..n {
        let (a, m, b) = (fs[i - 1].abs(), fs[i].abs(), fs[i + 1].abs());
        if !(a.is_finite() && m.is_finite() && b.is_finite()) { continue; }
        if m <= a && m <= b && m < 0.25 * a.max(b) && fs[i] != 0.0
            && (fs[i - 1] < 0.0) == (fs[i] < 0.0)
            && (fs[i] < 0.0) == (fs[i + 1] < 0.0) {
            let x = golden_extreme(&|t| { let v = f(t); v * v },
                                   xs[i - 1], xs[i + 1], false);
            if f(x).abs() <= 1e-10 { roots.push(x); }
        }
    }
    let roots = dedupe_sorted(roots);
    if roots.len() > 1_000 {
        return Err("جذور كثيرة جدًا في الفترة؛ ضيّق الفترة".into());
    }
    Ok(roots)
}

/// تصغير/تكبير بالقسم الذهبي على فترة صغيرة حول قيمة قصوى ممسوحة
fn golden_extreme<F: Fn(f64) -> f64>(f: &F, a0: f64, b0: f64, maximize: bool)
    -> f64 {
    let gr = (5.0f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (a0, b0);
    let mut c = b - gr * (b - a);
    let mut d = a + gr * (b - a);
    for _ in 0..90 {
        if b - a < 1e-13 * (1.0 + a.abs()) { break; }
        let (fc, fd) = (f(c), f(d));
        if !fc.is_finite() || !fd.is_finite() { break; }
        if (fc < fd) == maximize {
            a = c; c = d; d = a + gr * (b - a);
        } else {
            b = d; d = c; c = b - gr * (b - a);
        }
    }
    (a + b) / 2.0
}

/// القيم القصوى المحلية: (س، د(س)، +١ عظمى / -١ صغرى)
fn find_extrema<F: Fn(f64) -> f64>(f: &F, lo: f64, hi: f64)
    -> Vec<(f64, f64, i32)> {
    let n = 1_000usize;
    let step = (hi - lo) / n as f64;
    let xs: Vec<f64> = (0..=n).map(|i| lo + step * i as f64).collect();
    let fs: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
    let mut out: Vec<(f64, f64, i32)> = Vec::new();
    for i in 1..n {
        let (a, m, b) = (fs[i - 1], fs[i], fs[i + 1]);
        if !(a.is_finite() && m.is_finite() && b.is_finite()) { continue; }
        if (m - a).abs().max((m - b).abs()) < 1e-12 { continue; }
        let kind = if m >= a && m >= b && (m > a || m > b) { 1 }
            else if m <= a && m <= b && (m < a || m < b) { -1 }
            else { 0 };
        if kind == 0 { continue; }
        let x = golden_extreme(f, xs[i - 1], xs[i + 1], kind > 0);
        let y = f(x);
        if !y.is_finite() || x <= lo || x >= hi { continue; }
        if out.last().map(|(q, _, k)| (x - q).abs() > 1e-7 * (1.0 + x.abs())
                                      || *k != kind).unwrap_or(true) {
            out.push((x, y, kind));
        }
    }
    out
}

/// نقط الانقلاب: تغيّر إشارة المشتقة الثانية العددية (برنت عليها)
/// مع تحقق فعلي من انقلاب الإشارة حول النقطة.
fn find_inflections<F: Fn(f64) -> f64>(f: &F, lo: f64, hi: f64)
    -> Vec<(f64, f64)> {
    let second = |x: f64| {
        let h = 1e-3 * (1.0 + x.abs());
        (f(x + h) - 2.0 * f(x) + f(x - h)) / (h * h)
    };
    let n = 1_000usize;
    let step = (hi - lo) / n as f64;
    let xs: Vec<f64> = (0..=n).map(|i| lo + step * i as f64).collect();
    let gs: Vec<f64> = xs.iter().map(|x| second(*x)).collect();
    let mut pts = Vec::new();
    for i in 1..n {
        if gs[i] == 0.0 && gs[i - 1].is_finite() && gs[i + 1].is_finite()
            && gs[i - 1] != 0.0 && gs[i + 1] != 0.0
            && (gs[i - 1] < 0.0) != (gs[i + 1] < 0.0)
            && f(xs[i]).is_finite() {
            pts.push(xs[i]);
        }
    }
    for i in 0..n {
        let (ga, gb) = (gs[i], gs[i + 1]);
        if ga.is_finite() && gb.is_finite() && ga != 0.0 && gb != 0.0
            && (ga < 0.0) != (gb < 0.0) {
            if let Some(x) = brent_root(&second, xs[i], xs[i + 1], ga, gb) {
                let delta = (step / 2.0).max(1e-4);
                let (gl, gr) = (second(x - delta), second(x + delta));
                let y = f(x);
                if y.is_finite() && gl.is_finite() && gr.is_finite()
                    && (gl < 0.0) != (gr < 0.0) {
                    pts.push(x);
                }
            }
        }
    }
    dedupe_sorted(pts).into_iter().map(|x| (x, f(x))).collect()
}

// ================= المصفوفات العامة =================
// حذف جاوسي بارتكاز جزئي بسقف ١٢٨×١٢٨: حل نظام، معكوس، محدد —
// كلها O(n³) بدل فكّ محدد أسي.

fn check_square(m: &[Vec<f64>], what: &str) -> Result<usize, String> {
    let n = m.len();
    if n == 0 || m.iter().any(|r| r.len() != n) {
        return Err(format!("«{}» تحتاج مصفوفة مربعة", what));
    }
    if n > MAX_MATRIX_DIM {
        return Err(format!(
            "«{}» بسقف {}×{} لحماية ذاكرة الجهاز (وصلت {}×{})",
            what, MAX_MATRIX_DIM, MAX_MATRIX_DIM, n, n));
    }
    if m.iter().flatten().any(|v| !v.is_finite()) {
        return Err(format!("«{}» تحتاج عناصر منتهية", what));
    }
    Ok(n)
}
fn matrix_scale(m: &[Vec<f64>]) -> f64 {
    m.iter().flatten().map(|v| v.abs()).fold(0.0, f64::max)
}

/// حل أ س = ب بالحذف الجاوسي مع الارتكاز الجزئي
fn solve_linear(m: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, String> {
    let n = check_square(m, "حل_نظام")?;
    if b.len() != n {
        return Err(format!(
            "«حل_نظام»: المتجه {} مركبة والمصفوفة {}×{}",
            b.len(), n, n));
    }
    if b.iter().any(|v| !v.is_finite()) {
        return Err("«حل_نظام» يحتاج متجهًا منتهيًا".into());
    }
    let scale = matrix_scale(m).max(1e-300);
    let mut a: Vec<Vec<f64>> = m.iter().zip(b).map(|(row, bi)| {
        let mut r = row.clone(); r.push(*bi); r
    }).collect();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j|
            a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap();
        if a[piv][col].abs() <= 1e-12 * scale {
            return Err("المصفوفة منفردة (محددها صفر تقريبًا) فلا حل وحيد للنظام".into());
        }
        a.swap(col, piv);
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            if factor != 0.0 {
                for k in col..=n { a[row][k] -= factor * a[col][k]; }
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = a[i][n];
        for k in i + 1..n { sum -= a[i][k] * x[k]; }
        x[i] = sum / a[i][i];
    }
    Ok(x)
}

/// محدد مصفوفة مربعة بتحليل LU مع ارتكاز جزئي (حتى ١٢٨×١٢٨)
fn determinant(m: &[Vec<f64>]) -> Result<f64, String> {
    let n = check_square(m, "محدد")?;
    let scale = matrix_scale(m);
    if scale == 0.0 { return Ok(0.0); }
    let mut a = m.to_vec();
    let mut det = 1.0f64;
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j|
            a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap();
        if a[piv][col].abs() <= 1e-14 * scale { return Ok(0.0); }
        if piv != col { a.swap(col, piv); det = -det; }
        det *= a[col][col];
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            if factor != 0.0 {
                for k in col..n { a[row][k] -= factor * a[col][k]; }
            }
        }
    }
    Ok(det)
}

/// المعكوس الضربي بجاوس-جوردان مع ارتكاز جزئي (حتى ١٢٨×١٢٨)
fn matrix_inverse(m: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
    let n = check_square(m, "معكوس")?;
    let scale = matrix_scale(m).max(1e-300);
    let mut a: Vec<Vec<f64>> = m.iter().enumerate().map(|(i, row)| {
        let mut r = row.clone();
        r.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
        r
    }).collect();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j|
            a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap();
        if a[piv][col].abs() <= 1e-12 * scale {
            return Err("المصفوفة منفردة (محددها صفر) فلا معكوس ضربي لها".into());
        }
        a.swap(col, piv);
        let pivot = a[col][col];
        for k in 0..2 * n { a[col][k] /= pivot; }
        for row in 0..n {
            if row != col && a[row][col] != 0.0 {
                let factor = a[row][col];
                for k in 0..2 * n { a[row][k] -= factor * a[col][k]; }
            }
        }
    }
    Ok(a.into_iter().map(|r| r[n..].to_vec()).collect())
}

// ================= الاشتقاق والتبسيط الرمزي =================
// اشتقاق دقيق (سلسلة/ضرب/قسمة/قوى/مثلثية/أسية/لوغاريتمية) وتبسيط
// أساسي منضبط: طيّ ثوابت دقيق بالكسور، تجميع حدود متشابهة، اختصار
// قوى صفرية/واحدية، فك أقواس بسيطة — بسقف ٥٠٠٠ عقدة ضد الانتفاخ.
// لا تكامل رمزي عام (قرار خارطة الطريق)؛ التكامل عددي تكيفي.

fn expr_nodes(e: &Expr) -> usize {
    let mut count = 0usize;
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        count += 1;
        if count > MAX_SYM_NODES { return count; }
        match x {
            Expr::Unary(_, a) => stack.push(a),
            Expr::Binary(_, a, b) | Expr::Range(a, b)
            | Expr::Equation(a, b) | Expr::Inequality(a, b, _) => {
                stack.push(a); stack.push(b);
            }
            Expr::Call(_, args) => stack.extend(args.iter()),
            Expr::Method(o, _, args) => {
                stack.push(o); stack.extend(args.iter());
            }
            Expr::Vector(items) => stack.extend(items.iter()),
            _ => {}
        }
    }
    count
}
fn check_sym_nodes(e: &Expr) -> Result<(), String> {
    if expr_nodes(e) > MAX_SYM_NODES {
        Err(format!(
            "التعبير الرمزي تجاوز سقف {} عقدة (انتفاخ تعابير)؛ بسّطه أو قسّمه",
            MAX_SYM_NODES))
    } else { Ok(()) }
}

fn const_pair(e: &Expr) -> Option<(i64, i64)> {
    match e {
        Expr::Rational(n, d) | Expr::Decimal(n, d) => Some((*n, *d)),
        Expr::Num(n) if n.is_finite() && n.fract() == 0.0
            && n.abs() <= 9_007_199_254_740_992.0 => Some((*n as i64, 1)),
        _ => None,
    }
}
fn const_f64(e: &Expr) -> Option<f64> {
    match e {
        Expr::Rational(n, d) | Expr::Decimal(n, d) =>
            Some(*n as f64 / *d as f64),
        Expr::Num(n) => Some(*n),
        _ => None,
    }
}
fn const_expr_pair(n: i128, d: i128) -> Expr {
    match rational_pair(n, d) {
        Some((a, b)) => Expr::Rational(a, b),
        None => Expr::Num(n as f64 / d as f64),
    }
}
fn bin(op: &str, a: Expr, b: Expr) -> Expr {
    Expr::Binary(op.into(), Box::new(a), Box::new(b))
}
fn call1(name: &str, a: Expr) -> Expr {
    Expr::Call(name.into(), vec![a])
}

/// معامل حد: كسر دقيق إن أمكن وإلا f64
#[derive(Clone, Copy)]
struct Coeff { exact: Option<(i64, i64)>, val: f64 }
impl Coeff {
    fn one() -> Self { Coeff { exact: Some((1, 1)), val: 1.0 } }
    fn from_pair(p: (i64, i64)) -> Self {
        Coeff { exact: Some(p), val: p.0 as f64 / p.1 as f64 }
    }
    fn from_f64(v: f64) -> Self {
        let exact = if v.is_finite() && v.fract() == 0.0
            && v.abs() <= 9_007_199_254_740_992.0 {
            Some((v as i64, 1))
        } else { None };
        Coeff { exact, val: v }
    }
    fn is_zero(&self) -> bool { self.val == 0.0 }
    fn is_one(&self) -> bool { self.val == 1.0 }
    fn neg(self) -> Self {
        Coeff { exact: self.exact.and_then(|(n, d)| n.checked_neg().map(|m| (m, d))),
                val: -self.val }
    }
    fn add(self, o: Coeff) -> Self {
        let exact = match (self.exact, o.exact) {
            (Some((a, b)), Some((c, d))) =>
                rational_pair(a as i128 * d as i128 + c as i128 * b as i128,
                              b as i128 * d as i128),
            _ => None,
        };
        Coeff { exact, val: self.val + o.val }
    }
    fn mul(self, o: Coeff) -> Self {
        let exact = match (self.exact, o.exact) {
            (Some((a, b)), Some((c, d))) =>
                rational_pair(a as i128 * c as i128, b as i128 * d as i128),
            _ => None,
        };
        Coeff { exact, val: self.val * o.val }
    }
    fn div(self, o: Coeff) -> Self {
        let exact = match (self.exact, o.exact) {
            (Some((a, b)), Some((c, d))) if c != 0 =>
                rational_pair(a as i128 * d as i128, b as i128 * c as i128),
            _ => None,
        };
        Coeff { exact, val: self.val / o.val }
    }
    fn expr(&self) -> Expr {
        match self.exact {
            Some((n, d)) => Expr::Rational(n, d),
            None => Expr::Num(self.val),
        }
    }
}

/// فصل معامل حد عن باقيه: ٣س² -> (٣، س²)، س/٢ -> (١/٢، س)
fn split_coeff(e: &Expr) -> (Coeff, Option<Expr>) {
    if let Some(p) = const_pair(e) { return (Coeff::from_pair(p), None); }
    if let Some(v) = const_f64(e) { return (Coeff::from_f64(v), None); }
    match e {
        Expr::Unary(op, a) if op == "-" => {
            let (c, rest) = split_coeff(a);
            (c.neg(), rest)
        }
        Expr::Binary(op, a, b) if op == "×" => {
            let (ca, ra) = split_coeff(a);
            let (cb, rb) = split_coeff(b);
            let rest = match (ra, rb) {
                (None, None) => None,
                (Some(x), None) => Some(x),
                (None, Some(x)) => Some(x),
                (Some(x), Some(y)) => Some(bin("×", x, y)),
            };
            (ca.mul(cb), rest)
        }
        Expr::Binary(op, a, b) if op == "÷" => {
            if let Some(d) = const_f64(b) {
                if d != 0.0 {
                    let (c, rest) = split_coeff(a);
                    let dc = match const_pair(b) {
                        Some(p) => Coeff::from_pair(p),
                        None => Coeff::from_f64(d),
                    };
                    return (c.div(dc), rest);
                }
            }
            (Coeff::one(), Some(e.clone()))
        }
        _ => (Coeff::one(), Some(e.clone())),
    }
}
fn coeff_term(c: Coeff, rest: Option<Expr>) -> Expr {
    match rest {
        None => c.expr(),
        Some(r) if c.is_one() => r,
        Some(r) if c.val == -1.0 => Expr::Unary("-".into(), Box::new(r)),
        Some(r) => bin("×", c.expr(), r),
    }
}
fn flatten_add(e: &Expr, sign: f64, out: &mut Vec<(f64, Expr)>) {
    match e {
        Expr::Binary(op, a, b) if op == "+" => {
            flatten_add(a, sign, out); flatten_add(b, sign, out);
        }
        Expr::Binary(op, a, b) if op == "-" => {
            flatten_add(a, sign, out); flatten_add(b, -sign, out);
        }
        Expr::Unary(op, a) if op == "-" => flatten_add(a, -sign, out),
        _ => out.push((sign, e.clone())),
    }
}
fn flatten_mul(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Binary(op, a, b) if op == "×" => {
            flatten_mul(a, out); flatten_mul(b, out);
        }
        _ => out.push(e.clone()),
    }
}

fn simplify_expr(e: &Expr, degrees: bool) -> Expr {
    match e {
        Expr::Num(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Var(_) => e.clone(),
        Expr::Rational(n, d) => const_expr_pair(*n as i128, *d as i128),
        Expr::Decimal(n, d) => Expr::Decimal(*n, *d),
        Expr::Vector(items) => Expr::Vector(
            items.iter().map(|x| simplify_expr(x, degrees)).collect()),
        Expr::Range(a, b) => Expr::Range(
            Box::new(simplify_expr(a, degrees)),
            Box::new(simplify_expr(b, degrees))),
        Expr::Equation(a, b) => Expr::Equation(
            Box::new(simplify_expr(a, degrees)),
            Box::new(simplify_expr(b, degrees))),
        Expr::Inequality(a, b, op) => Expr::Inequality(
            Box::new(simplify_expr(a, degrees)),
            Box::new(simplify_expr(b, degrees)), op.clone()),
        Expr::Method(o, name, args) => Expr::Method(
            Box::new(simplify_expr(o, degrees)), name.clone(),
            args.iter().map(|x| simplify_expr(x, degrees)).collect()),
        Expr::Unary(op, a) => {
            let a = simplify_expr(a, degrees);
            match op.as_str() {
                "-" => {
                    if let Some(p) = const_pair(&a) {
                        return const_expr_pair(-(p.0 as i128), p.1 as i128);
                    }
                    if let Some(v) = const_f64(&a) { return Expr::Num(-v); }
                    if let Expr::Unary(o2, inner) = &a {
                        if o2 == "-" { return (**inner).clone(); }
                    }
                    // -(س+١) = -س-١ عبر تجميع الحدود
                    simplify_expr(&bin("-", Expr::Rational(0, 1), a), degrees)
                }
                "درجه" if !degrees => {
                    if let Some(v) = const_f64(&a) {
                        Expr::Num(v * std::f64::consts::PI / 180.0)
                    } else { Expr::Unary(op.clone(), Box::new(a)) }
                }
                "راديان" if degrees => {
                    if let Some(v) = const_f64(&a) {
                        Expr::Num(v * 180.0 / std::f64::consts::PI)
                    } else { Expr::Unary(op.clone(), Box::new(a)) }
                }
                "درجه" | "راديان" => a,
                _ => Expr::Unary(op.clone(), Box::new(a)),
            }
        }
        Expr::Binary(op, a, b) => {
            let a = simplify_expr(a, degrees);
            let b = simplify_expr(b, degrees);
            match op.as_str() {
                "+" | "-" => simplify_sum(&bin(op, a, b), degrees),
                "×" => simplify_product(&[a, b], degrees),
                "÷" => simplify_quotient(a, b, degrees),
                "^" => simplify_power(a, b, degrees),
                _ => bin(op, a, b),
            }
        }
        Expr::Call(name, args) => {
            let args: Vec<Expr> = args.iter()
                .map(|x| simplify_expr(x, degrees)).collect();
            if args.len() == 1 {
                let a = &args[0];
                // هويات أسية/لوغاريتمية آمنة المجال
                match (name.as_str(), a) {
                    ("لو_ه" | "ln", Expr::Call(n2, inner))
                        if ["اس", "اسي", "exp"].contains(&n2.as_str())
                            && inner.len() == 1 =>
                        return inner[0].clone(),
                    ("اس" | "اسي" | "exp", Expr::Call(n2, inner))
                        if ["لو_ه", "ln"].contains(&n2.as_str())
                            && inner.len() == 1 =>
                        return inner[0].clone(),
                    ("مقياس" | "مطلق" | "abs", Expr::Unary(o2, inner))
                        if o2 == "-" =>
                        return call1(name, (**inner).clone()),
                    _ => {}
                }
                if let Some(v) = const_f64(a) {
                    let rad = if degrees { v * std::f64::consts::PI / 180.0 }
                        else { v };
                    let folded = match name.as_str() {
                        "جا" | "sin" => Some(rad.sin()),
                        "جتا" | "cos" => Some(rad.cos()),
                        "ظا" | "tan" => Some(rad.tan()),
                        "قا" => Some(1.0 / rad.cos()),
                        "قتا" => Some(1.0 / rad.sin()),
                        "ظتا" => Some(1.0 / rad.tan()),
                        "جذر" | "sqrt" if v >= 0.0 => {
                            if let Some((n, d)) = const_pair(a) {
                                let (sn, sd) = ((n as f64).sqrt(), (d as f64).sqrt());
                                if sn.fract() == 0.0 && sd.fract() == 0.0 && n >= 0 {
                                    return const_expr_pair(sn as i128, sd as i128);
                                }
                            }
                            Some(v.sqrt())
                        }
                        "لو" | "log" if v > 0.0 => Some(v.log10()),
                        "لو_ه" | "ln" if v > 0.0 => Some(v.ln()),
                        "اس" | "اسي" | "exp" => Some(v.exp()),
                        "مقياس" | "مطلق" | "abs" => {
                            if let Some((n, d)) = const_pair(a) {
                                return const_expr_pair((n as i128).abs(), d as i128);
                            }
                            Some(v.abs())
                        }
                        _ => None,
                    };
                    if let Some(v) = folded {
                        if v.is_finite() {
                            // قيم خاصة دقيقة: جا(٠)=٠، لو_ه(١)=٠، اس(٠)=١
                            if v == 0.0 { return Expr::Rational(0, 1); }
                            if v == 1.0 { return Expr::Rational(1, 1); }
                            if v == -1.0 { return Expr::Rational(-1, 1); }
                            return Expr::Num(v);
                        }
                    }
                }
            }
            Expr::Call(name.clone(), args)
        }
    }
}

fn simplify_sum(e: &Expr, degrees: bool) -> Expr {
    let mut flat = Vec::new();
    flatten_add(e, 1.0, &mut flat);
    // تجميع الحدود المتشابهة مع حفظ ترتيب أول ظهور
    let mut terms: Vec<(Coeff, Option<Expr>)> = Vec::new();
    let mut work = std::collections::VecDeque::from(flat);
    while let Some((sign, term0)) = work.pop_front() {
        let term = simplify_expr(&term0, degrees);
        // حدّ فُكّ قوسه إلى مجموع: أعد إدخال حدوده لتتجمع المتشابهات
        if matches!(&term, Expr::Binary(op, ..) if op == "+" || op == "-") {
            let mut sub = Vec::new();
            flatten_add(&term, sign, &mut sub);
            for item in sub.into_iter().rev() { work.push_front(item); }
            continue;
        }
        let (mut c, rest) = split_coeff(&term);
        if sign < 0.0 { c = c.neg(); }
        let key = rest.as_ref().map(|r| format!("{:?}", r));
        if let Some(slot) = terms.iter_mut().find(|(_, r)|
            r.as_ref().map(|x| format!("{:?}", x)) == key) {
            slot.0 = slot.0.add(c);
        } else {
            terms.push((c, rest));
        }
    }
    terms.retain(|(c, _)| !c.is_zero());
    if terms.is_empty() { return Expr::Rational(0, 1); }
    // الثابت أخيرًا كعادة كتابة كثيرات الحدود
    terms.sort_by_key(|(_, rest)| rest.is_none());
    let mut out: Option<Expr> = None;
    for (c, rest) in terms {
        let term = coeff_term(
            if c.val < 0.0 { c.neg() } else { c }, rest);
        out = Some(match out {
            None => if c.val < 0.0 {
                match term {
                    Expr::Unary(_, inner) => Expr::Unary("-".into(), inner),
                    t => Expr::Unary("-".into(), Box::new(t)),
                }
            } else { term },
            Some(acc) => bin(if c.val < 0.0 { "-" } else { "+" }, acc, term),
        });
    }
    out.unwrap_or(Expr::Rational(0, 1))
}

fn simplify_product(factors0: &[Expr], degrees: bool) -> Expr {
    let mut flat = Vec::new();
    for f in factors0 { flatten_mul(f, &mut flat); }
    let factors: Vec<Expr> = flat.iter()
        .map(|f| simplify_expr(f, degrees)).collect();
    if factors.iter().any(|f| const_f64(f) == Some(0.0)) {
        return Expr::Rational(0, 1);
    }
    // فك قوس بسيط: عامل مجموع × باقٍ صغير (بسقف يمنع الانتفاخ)
    if let Some(pos) = factors.iter().position(|f|
        matches!(f, Expr::Binary(op, ..) if op == "+" || op == "-")) {
        let mut terms = Vec::new();
        flatten_add(&factors[pos], 1.0, &mut terms);
        let rest: Vec<Expr> = factors.iter().enumerate()
            .filter(|(i, _)| *i != pos).map(|(_, f)| f.clone()).collect();
        let rest_nodes: usize = rest.iter().map(expr_nodes).sum();
        if terms.len() <= 4 && rest_nodes <= 60 {
            let expanded: Vec<Expr> = terms.iter().map(|(sign, t)| {
                let mut fs = rest.clone();
                fs.push(if *sign < 0.0 {
                    Expr::Unary("-".into(), Box::new(t.clone()))
                } else { t.clone() });
                simplify_product(&fs, degrees)
            }).collect();
            let sum = expanded.into_iter().reduce(|a, b| bin("+", a, b))
                .unwrap_or(Expr::Rational(0, 1));
            return simplify_sum(&sum, degrees);
        }
    }
    let mut coeff = Coeff::one();
    // تجميع قوى الأساس نفسه: س × س² = س³
    let mut powers: Vec<(Expr, Coeff)> = Vec::new();
    for f in &factors {
        if let Some(p) = const_pair(f) {
            coeff = coeff.mul(Coeff::from_pair(p));
            continue;
        }
        if let Some(v) = const_f64(f) {
            coeff = coeff.mul(Coeff::from_f64(v));
            continue;
        }
        let (base, exp) = match f {
            Expr::Binary(op, a, b) if op == "^" && const_f64(b).is_some() => {
                let e = match const_pair(b) {
                    Some(p) => Coeff::from_pair(p),
                    None => Coeff::from_f64(const_f64(b).unwrap()),
                };
                ((**a).clone(), e)
            }
            Expr::Unary(op, a) if op == "-" => {
                coeff = coeff.neg();
                ((**a).clone(), Coeff::one())
            }
            _ => (f.clone(), Coeff::one()),
        };
        if let Some(slot) = powers.iter_mut()
            .find(|(b, _)| format!("{:?}", b) == format!("{:?}", base)) {
            slot.1 = slot.1.add(exp);
        } else {
            powers.push((base, exp));
        }
    }
    if coeff.is_zero() { return Expr::Rational(0, 1); }
    powers.retain(|(_, e)| !e.is_zero());
    if powers.is_empty() { return coeff.expr(); }
    let mut parts: Vec<Expr> = Vec::new();
    if !coeff.is_one() && coeff.val != -1.0 { parts.push(coeff.expr()); }
    for (base, exp) in powers {
        parts.push(if exp.is_one() { base }
                   else { bin("^", base, exp.expr()) });
    }
    let product = parts.into_iter().reduce(|a, b| bin("×", a, b))
        .unwrap_or(Expr::Rational(1, 1));
    if coeff.val == -1.0 {
        Expr::Unary("-".into(), Box::new(product))
    } else { product }
}

fn simplify_quotient(a: Expr, b: Expr, degrees: bool) -> Expr {
    if const_f64(&a) == Some(0.0) { return Expr::Rational(0, 1); }
    if const_f64(&b) == Some(1.0) { return a; }
    if let (Some((n1, d1)), Some((n2, d2))) = (const_pair(&a), const_pair(&b)) {
        if n2 != 0 {
            return const_expr_pair(n1 as i128 * d2 as i128,
                                   d1 as i128 * n2 as i128);
        }
    }
    if let (Some(x), Some(y)) = (const_f64(&a), const_f64(&b)) {
        if y != 0.0 { return Expr::Num(x / y); }
    }
    // اختصار المعاملات: (٢س)/(٤ص) = س/(٢ص)
    let (ca, ra) = split_coeff(&a);
    let (cb, rb) = split_coeff(&b);
    if cb.val != 0.0 {
        let power_of = |e: &Option<Expr>| -> Option<(Expr, Coeff)> {
            match e {
                Some(Expr::Binary(op, base, exp)) if op == "^"
                    && const_f64(exp).is_some() => Some(((**base).clone(),
                        match const_pair(exp) {
                            Some(p) => Coeff::from_pair(p),
                            None => Coeff::from_f64(const_f64(exp).unwrap()),
                        })),
                Some(other) => Some((other.clone(), Coeff::one())),
                None => None,
            }
        };
        if let (Some((ba, ea)), Some((bb, eb))) =
            (power_of(&ra), power_of(&rb)) {
            if format!("{:?}", ba) == format!("{:?}", bb) {
                let c = ca.div(cb);
                let e = ea.add(eb.neg());
                if e.is_zero() { return c.expr(); }
                if e.val < 0.0 {
                    let pos = e.neg();
                    let den = if pos.is_one() { ba }
                        else { bin("^", ba, pos.expr()) };
                    return bin("÷", c.expr(), den);
                }
                let base = if e.is_one() { ba }
                    else { bin("^", ba, e.expr()) };
                return coeff_term(c, Some(base));
            }
        }
    }
    if cb.val != 0.0 && (!ca.is_one() || !cb.is_one()) {
        let c = ca.div(cb);
        let num = coeff_term(c, ra);
        return match rb {
            None => num,
            // بلا إعادة تبسيط: المعاملات استُخرجت أصلًا (منع دوران)
            Some(den) => { let _ = degrees; bin("÷", num, den) }
        };
    }
    bin("÷", a, b)
}

fn simplify_power(a: Expr, b: Expr, degrees: bool) -> Expr {
    if const_f64(&b) == Some(0.0) { return Expr::Rational(1, 1); }
    if const_f64(&b) == Some(1.0) { return a; }
    if const_f64(&a) == Some(0.0) {
        if const_f64(&b).map(|v| v > 0.0).unwrap_or(false) {
            return Expr::Rational(0, 1);
        }
    }
    if const_f64(&a) == Some(1.0) { return Expr::Rational(1, 1); }
    if let (Some((n, d)), Some((en, ed))) = (const_pair(&a), const_pair(&b)) {
        if ed == 1 && (-64..=64).contains(&en) {
            let e = en.unsigned_abs() as u32;
            if let (Some(pn), Some(pd)) =
                ((n as i128).checked_pow(e), (d as i128).checked_pow(e)) {
                return if en < 0 { const_expr_pair(pd, pn) }
                       else { const_expr_pair(pn, pd) };
            }
        }
    }
    if let (Some(x), Some(y)) = (const_f64(&a), const_f64(&b)) {
        let v = x.powf(y);
        if v.is_finite() { return Expr::Num(v); }
    }
    // (س²)³ = س⁶ للأسس الصحيحة
    if let Expr::Binary(op, inner, e1) = &a {
        if op == "^" {
            if let (Some(p), Some(q)) = (const_pair(e1), const_pair(&b)) {
                if p.1 == 1 && q.1 == 1 {
                    return simplify_power((**inner).clone(),
                        const_expr_pair(p.0 as i128 * q.0 as i128, 1), degrees);
                }
            }
        }
    }
    // فك (س+١)²..⁴ فقط
    if let Some((en, 1)) = const_pair(&b) {
        if (2..=4).contains(&en)
            && matches!(&a, Expr::Binary(op, ..) if op == "+" || op == "-") {
            let factors: Vec<Expr> = (0..en).map(|_| a.clone()).collect();
            return simplify_product(&factors, degrees);
        }
        // (٢س)² = ٤س² و(س/٢)² = س²/٤
        if (-8..=8).contains(&en) && en != 0 {
            if let Expr::Binary(op, x, y) = &a {
                if op == "×" || op == "÷" {
                    let px = simplify_power((**x).clone(), b.clone(), degrees);
                    let py = simplify_power((**y).clone(), b.clone(), degrees);
                    return simplify_expr(&bin(op, px, py), degrees);
                }
            }
        }
    }
    bin("^", a, b)
}

/// متغير الاشتقاق: س إن وُجدت، وإلا θ، وإلا س
fn derivative_var(e: &Expr) -> &'static str {
    let mut used = HashSet::new();
    vars_used(e, &mut used);
    if used.contains("س") || !used.contains("θ") { "س" } else { "θ" }
}

fn derivative_expr(e: &Expr, var: &str, degrees: bool)
    -> Result<Expr, String> {
    let d = |x: &Expr| derivative_expr(x, var, degrees);
    let one = || Expr::Rational(1, 1);
    let zero = || Expr::Rational(0, 1);
    // عامل تحويل الدرجات في مشتقات المثلثية
    let deg_factor = if degrees {
        Expr::Num(std::f64::consts::PI / 180.0)
    } else { one() };
    let inv_deg_factor = if degrees {
        Expr::Num(180.0 / std::f64::consts::PI)
    } else { one() };
    Ok(match e {
        Expr::Num(_) | Expr::Rational(..) | Expr::Decimal(..)
        | Expr::Str(_) | Expr::Bool(_) =>
            zero(),
        Expr::Var(name) => if name == var { one() } else { zero() },
        Expr::Unary(op, a) => match op.as_str() {
            "-" => Expr::Unary("-".into(), Box::new(d(a)?)),
            "درجه" => {
                let f = if degrees { one() }
                    else { Expr::Num(std::f64::consts::PI / 180.0) };
                bin("×", f, d(a)?)
            }
            "راديان" => {
                let f = if degrees {
                    Expr::Num(180.0 / std::f64::consts::PI)
                } else { one() };
                bin("×", f, d(a)?)
            }
            _ => return Err(format!("لا اشتقاق رمزي لعامل «{}»", op)),
        },
        Expr::Binary(op, a, b) => match op.as_str() {
            "+" | "-" => bin(op, d(a)?, d(b)?),
            "×" => bin("+",
                bin("×", d(a)?, (**b).clone()),
                bin("×", (**a).clone(), d(b)?)),
            "÷" => bin("÷",
                bin("-",
                    bin("×", d(a)?, (**b).clone()),
                    bin("×", (**a).clone(), d(b)?)),
                bin("^", (**b).clone(), Expr::Rational(2, 1))),
            "^" => {
                if let Some(v) = const_f64(b) {
                    // قاعدة القوة: ن × أ^(ن-١) × أ'
                    let coeff = match const_pair(b) {
                        Some((n, dd)) => const_expr_pair(n as i128, dd as i128),
                        None => Expr::Num(v),
                    };
                    let exp = match const_pair(b) {
                        Some((n, dd)) =>
                            const_expr_pair(n as i128 - dd as i128, dd as i128),
                        None => Expr::Num(v - 1.0),
                    };
                    bin("×", bin("×", coeff, bin("^", (**a).clone(), exp)), d(a)?)
                } else if let Some(u) = const_f64(a) {
                    if u <= 0.0 {
                        return Err("اشتقاق أساس ثابت يحتاج أساسًا موجبًا".into());
                    }
                    bin("×", bin("×", e.clone(), Expr::Num(u.ln())), d(b)?)
                } else {
                    // أ^ب العامة: أ^ب × (ب' لو_هـ(أ) + ب أ'/أ)
                    bin("×", e.clone(), bin("+",
                        bin("×", d(b)?, call1("لو_ه", (**a).clone())),
                        bin("÷", bin("×", (**b).clone(), d(a)?),
                            (**a).clone())))
                }
            }
            _ => return Err(format!(
                "لا اشتقاق رمزي لعملية «{}»؛ الاشتقاق لتعابير عددية في {}", op, var)),
        },
        Expr::Call(name, args) => {
            if args.len() != 1 {
                return Err(format!("«{}» في الاشتقاق الرمزي بمعامل واحد", name));
            }
            let u = &args[0];
            let du = d(u)?;
            let chain = |core: Expr| bin("×", core, du.clone());
            match name.as_str() {
                "جا" | "sin" => chain(bin("×", deg_factor, call1("جتا", u.clone()))),
                "جتا" | "cos" => chain(bin("×", deg_factor,
                    Expr::Unary("-".into(), Box::new(call1("جا", u.clone()))))),
                "ظا" | "tan" => chain(bin("×", deg_factor,
                    bin("^", call1("قا", u.clone()), Expr::Rational(2, 1)))),
                "قا" => chain(bin("×", deg_factor,
                    bin("×", call1("قا", u.clone()), call1("ظا", u.clone())))),
                "قتا" => chain(bin("×", deg_factor,
                    Expr::Unary("-".into(), Box::new(
                        bin("×", call1("قتا", u.clone()),
                            call1("ظتا", u.clone())))))),
                "ظتا" => chain(bin("×", deg_factor,
                    Expr::Unary("-".into(), Box::new(
                        bin("^", call1("قتا", u.clone()),
                            Expr::Rational(2, 1)))))),
                "معكوس_جا" | "قوس_جا" | "جا_عكسيه" => chain(bin("×",
                    inv_deg_factor,
                    bin("÷", one(), call1("جذر",
                        bin("-", one(),
                            bin("^", u.clone(), Expr::Rational(2, 1))))))),
                "معكوس_جتا" | "قوس_جتا" | "جتا_عكسيه" => chain(bin("×",
                    inv_deg_factor,
                    Expr::Unary("-".into(), Box::new(
                        bin("÷", one(), call1("جذر",
                            bin("-", one(),
                                bin("^", u.clone(), Expr::Rational(2, 1))))))))),
                "معكوس_ظا" | "قوس_ظا" | "ظا_عكسيه" => chain(bin("×",
                    inv_deg_factor,
                    bin("÷", one(),
                        bin("+", one(),
                            bin("^", u.clone(), Expr::Rational(2, 1)))))),
                "جذر" | "sqrt" => bin("÷", du,
                    bin("×", Expr::Rational(2, 1), call1("جذر", u.clone()))),
                "لو_ه" | "ln" => bin("÷", du, u.clone()),
                "لو" | "log" => bin("÷", du,
                    bin("×", u.clone(),
                        Expr::Num(std::f64::consts::LN_10))),
                "اس" | "اسي" | "exp" => chain(call1("اس", u.clone())),
                "مقياس" | "مطلق" | "abs" =>
                    bin("×", bin("÷", u.clone(), call1("مقياس", u.clone())), du),
                _ => return Err(format!(
                    "لا قاعدة اشتقاق رمزي للدالة «{}» بعد", name)),
            }
        }
        _ => return Err("الاشتقاق الرمزي لتعابير عددية في س فقط".into()),
    })
}

/// اشتقاق + تبسيط مع سقف العقد قبلًا وبعدًا
fn symbolic_derivative(e: &Expr, degrees: bool) -> Result<Expr, String> {
    check_sym_nodes(e)?;
    let var = derivative_var(e);
    let raw = derivative_expr(e, var, degrees)?;
    check_sym_nodes(&raw)?;
    let out = simplify_expr(&raw, degrees);
    check_sym_nodes(&out)?;
    Ok(out)
}
fn symbolic_simplify(e: &Expr, degrees: bool) -> Result<Expr, String> {
    check_sym_nodes(e)?;
    let out = simplify_expr(e, degrees);
    check_sym_nodes(&out)?;
    Ok(out)
}

// ---------- طباعة تعبير رمزي ----------
fn expr_prec(e: &Expr) -> u8 {
    match e {
        Expr::Binary(op, ..) => match op.as_str() {
            "+" | "-" => 1,
            "×" | "÷" => 2,
            "^" => 4,
            _ => 0,
        },
        Expr::Unary(..) => 3,
        _ => 5,
    }
}
fn superscript(n: i64) -> Option<String> {
    if !(-9..=99).contains(&n) { return None; }
    let map = |d: char| match d {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
        '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', _ => '⁹',
    };
    Some(n.to_string().chars()
        .map(|c| if c == '-' { '⁻' } else { map(c) }).collect())
}
fn expr_to_string(e: &Expr) -> String { expr_fmt(e, 0) }
fn expr_fmt(e: &Expr, parent_prec: u8) -> String {
    let s = match e {
        Expr::Num(n) => Value::Num(*n).display(),
        Expr::Rational(n, d) => Value::Rational(*n, *d).display(),
        Expr::Decimal(n, d) => decimal_display(*n, *d),
        Expr::Str(s) => format!("\"{}\"", s),
        Expr::Bool(b) => if *b { "صح".into() } else { "خطأ".into() },
        Expr::Var(name) => name.clone(),
        Expr::Vector(items) => format!("[{}]", items.iter()
            .map(expr_to_string).collect::<Vec<_>>().join("، ")),
        Expr::Range(a, b) => format!("{}..{}", expr_to_string(a), expr_to_string(b)),
        Expr::Equation(a, b) => format!("{} = {}",
            expr_to_string(a), expr_to_string(b)),
        Expr::Inequality(a, b, op) => format!("{} {} {}",
            expr_to_string(a), op, expr_to_string(b)),
        Expr::Unary(op, a) => match op.as_str() {
            "-" => format!("-{}", expr_fmt(a, 3)),
            "درجه" => format!("{} درجة", expr_fmt(a, 3)),
            "راديان" => format!("{} راديان", expr_fmt(a, 3)),
            _ => format!("{} {}", op, expr_fmt(a, 3)),
        },
        Expr::Binary(op, a, b) => {
            let prec = expr_prec(e);
            match op.as_str() {
                "^" => {
                    if let Some((n, 1)) = const_pair(b) {
                        if let Some(sup) = superscript(n) {
                            return format!("{}{}", expr_fmt(a, 5), sup);
                        }
                    }
                    format!("{}^{}", expr_fmt(a, 5), expr_fmt(b, 4))
                }
                "×" => {
                    // معامل عددي يلتصق بالمتغير/الدالة: 3س² لا 3×س²
                    let implicit = const_f64(a).is_some()
                        && (matches!(&**b, Expr::Var(_) | Expr::Call(..))
                            || matches!(&**b, Expr::Binary(o2, ..) if o2 == "^"));
                    if implicit {
                        format!("{}{}", expr_fmt(a, prec), expr_fmt(b, prec))
                    } else {
                        format!("{}×{}", expr_fmt(a, prec), expr_fmt(b, prec + 1))
                    }
                }
                "÷" => format!("{}÷{}", expr_fmt(a, prec), expr_fmt(b, prec + 1)),
                "+" => format!("{} + {}", expr_fmt(a, prec), expr_fmt(b, prec)),
                "-" => format!("{} - {}", expr_fmt(a, prec), expr_fmt(b, prec + 1)),
                _ => format!("{} {} {}", expr_fmt(a, prec + 1), op,
                             expr_fmt(b, prec + 1)),
            }
        }
        Expr::Call(name, args) => {
            let inner = args.iter().map(expr_to_string)
                .collect::<Vec<_>>().join("، ");
            match name.as_str() {
                "لو_ه" => format!("لو_هـ({})", inner),
                "اس" | "اسي" | "exp" => {
                    if args.len() == 1 && expr_prec(&args[0]) >= 5 {
                        format!("هـ^{}", inner)
                    } else {
                        format!("هـ^({})", inner)
                    }
                }
                "مقياس" | "مطلق" => format!("|{}|", inner),
                "معكوس_جا" => format!("جا⁻¹({})", inner),
                "معكوس_جتا" => format!("جتا⁻¹({})", inner),
                "معكوس_ظا" => format!("ظا⁻¹({})", inner),
                _ => format!("{}({})", name, inner),
            }
        }
        Expr::Method(o, name, args) => format!("{}.{}({})",
            expr_to_string(o), name,
            args.iter().map(expr_to_string).collect::<Vec<_>>().join("، ")),
    };
    if expr_prec(e) < parent_prec { format!("({})", s) } else { s }
}

/// حلّ معامل دالة: اسم دالة رياضية معرّفة، أو تعبير في س،
/// مع توسيع اشتقاق/تبسيط متداخلين وتضمين دوال المستخدم.
fn resolve_func_expr(arg: &Expr,
                     funcs: Option<&HashMap<String, (Vec<String>, Expr)>>,
                     vars: &HashMap<String, Value>) -> Result<Expr, String> {
    let expr = match arg {
        Expr::Var(fname) if fname != "س" && fname != "θ" => {
            match funcs.and_then(|f| f.get(fname)) {
                Some((params, body)) if params.len() == 1 => {
                    let var_s = Expr::Var("س".into());
                    let map: HashMap<&str, &Expr> =
                        [(params[0].as_str(), &var_s)].into_iter().collect();
                    subst(body, &map)
                }
                _ => return Err(format!(
                    "الدالة «{}» غير معرّفة — عرّفها أولًا مثل: {}(س) = س²",
                    fname, fname)),
            }
        }
        other => match funcs {
            Some(f) => inline_math(other, f, 0),
            None => other.clone(),
        },
    };
    Ok(expand_symbolic_calls(&expr, funcs, vars))
}

/// معامل اشتقاق/تبسيط: دالة معرّفة، تعبير في س، أو اشتقاق متداخل
fn symbolic_arg(arg: &Expr,
                funcs: Option<&HashMap<String, (Vec<String>, Expr)>>,
                vars: &HashMap<String, Value>, degrees: bool)
    -> Result<Expr, String> {
    match arg {
        Expr::Call(name, inner) if name == "اشتقاق" && inner.len() == 1 => {
            let e = symbolic_arg(&inner[0], funcs, vars, degrees)?;
            symbolic_derivative(&e, degrees)
        }
        Expr::Call(name, inner) if name == "تبسيط" && inner.len() == 1 => {
            let e = symbolic_arg(&inner[0], funcs, vars, degrees)?;
            symbolic_simplify(&e, degrees)
        }
        Expr::Var(fname) => {
            if let Some((params, body)) = funcs.and_then(|f| f.get(fname)) {
                if params.len() == 1 {
                    let var_s = Expr::Var("س".into());
                    let map: HashMap<&str, &Expr> =
                        [(params[0].as_str(), &var_s)].into_iter().collect();
                    return Ok(expand_symbolic_calls(
                        &subst(body, &map), funcs, vars));
                }
            }
            if fname == "د" || fname == "ه" {
                return Err(format!(
                    "الدالة «{}» غير معرّفة — عرّفها أولًا مثل: {}(س) = س²",
                    fname, fname));
            }
            if let Some(v) = vars.get(fname) {
                if let Some(p) = exact_pair(v) {
                    return Ok(Expr::Rational(p.0, p.1));
                }
                if let Ok(n) = v.as_num() {
                    if fname != "س" && fname != "θ" && fname != "ص"
                        && fname != "ع" {
                        return Ok(Expr::Num(n));
                    }
                }
            }
            Ok(Expr::Var(fname.clone()))
        }
        other => {
            let inlined = match funcs {
                Some(f) => inline_math(other, f, 0),
                None => other.clone(),
            };
            Ok(expand_symbolic_calls(&inlined, funcs, vars))
        }
    }
}

/// توسيع اشتقاق(...)/تبسيط(...) داخل تعبير يُرسم أو يُحلّ عدديًا،
/// حتى يصل الشيدر والحلّال تعبيرًا عاديًا في س/ص.
fn expand_symbolic_calls(e: &Expr,
                         funcs: Option<&HashMap<String, (Vec<String>, Expr)>>,
                         vars: &HashMap<String, Value>) -> Expr {
    let degrees = angles_degrees(vars);
    match e {
        Expr::Call(name, args) if (name == "اشتقاق" || name == "تبسيط")
            && args.len() == 1 => {
            if let Ok(inner) = symbolic_arg(&args[0], funcs, vars, degrees) {
                let out = if name == "اشتقاق" {
                    symbolic_derivative(&inner, degrees)
                } else {
                    symbolic_simplify(&inner, degrees)
                };
                if let Ok(expr) = out { return expr; }
            }
            e.clone()
        }
        Expr::Unary(op, a) => Expr::Unary(op.clone(),
            Box::new(expand_symbolic_calls(a, funcs, vars))),
        Expr::Binary(op, a, b) => Expr::Binary(op.clone(),
            Box::new(expand_symbolic_calls(a, funcs, vars)),
            Box::new(expand_symbolic_calls(b, funcs, vars))),
        Expr::Call(name, args) => Expr::Call(name.clone(),
            args.iter().map(|a| expand_symbolic_calls(a, funcs, vars)).collect()),
        Expr::Method(o, name, args) => Expr::Method(
            Box::new(expand_symbolic_calls(o, funcs, vars)), name.clone(),
            args.iter().map(|a| expand_symbolic_calls(a, funcs, vars)).collect()),
        Expr::Vector(items) => Expr::Vector(
            items.iter().map(|a| expand_symbolic_calls(a, funcs, vars)).collect()),
        Expr::Equation(a, b) => Expr::Equation(
            Box::new(expand_symbolic_calls(a, funcs, vars)),
            Box::new(expand_symbolic_calls(b, funcs, vars))),
        Expr::Inequality(a, b, op) => Expr::Inequality(
            Box::new(expand_symbolic_calls(a, funcs, vars)),
            Box::new(expand_symbolic_calls(b, funcs, vars)), op.clone()),
        _ => e.clone(),
    }
}

/// عمليات مكتبة «جبر» بين قيمتين؛ None تعني أكمل كأعداد عادية
fn binary_algebra(op: &str, l: &Value, r: &Value)
    -> Result<Option<Value>, String> {
    let complex = |v: &Value| match v {
        Value::Complex(a, b) => Some((*a, *b)),
        Value::Num(n) => Some((*n, 0.0)),
        Value::Rational(n, d) | Value::Decimal(n, d) =>
            Some((*n as f64 / *d as f64, 0.0)),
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
        Expr::Rational(n, d) => Ok(Value::Rational(*n, *d)),
        Expr::Decimal(n, d) => Ok(Value::Decimal(*n, *d)),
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
        Expr::Inequality(lhs, rhs, op) => Ok(Value::Inequality(
            (**lhs).clone(), (**rhs).clone(), op.clone(), vars.clone())),
        Expr::Unary(op, a) => {
            let v = eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?;
            match op.as_str() {
                "-" => Ok(match v {
                    Value::Complex(x, y) => Value::Complex(-x, -y),
                    Value::Vector(v) => Value::Vector(v.iter().map(|n| -n).collect()),
                    Value::Matrix(m) => Value::Matrix(m.iter()
                        .map(|r| r.iter().map(|n| -n).collect()).collect()),
                    Value::Rational(n, d) => match n.checked_neg() {
                        Some(m) => Value::Rational(m, d),
                        None => Value::Num(-(n as f64 / d as f64)),
                    },
                    Value::Decimal(n, d) => match n.checked_neg() {
                        Some(m) => Value::Decimal(m, d),
                        None => Value::Num(-(n as f64 / d as f64)),
                    },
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
                    // دقيق بالكسور إن أمكن، وإلا f64/مركّب/متجه/مصفوفة
                    arith_values(op, &l, &r)
                }
            }
        }
        Expr::Call(name, args) => {
            let funcs = interp.as_ref().map(|i| i.math_funcs.clone());
            // الحلّال العددي والاشتقاق/التبسيط الرمزي: المعامل الأول
            // دالة/تعبير لا قيمة، فتُعالج قبل تقييم المعاملات.
            // جذور(د، من: -٥، إلى: ٥)، تقاطع(د، هـ، -٥، ٥)،
            // قيم_قصوى/عظمى/صغرى(د، من، إلى)، نقط_انقلاب(د، من، إلى)،
            // اشتقاق(د) / اشتقاق(تعبير) / اشتقاق(د، عند: ٢)، تبسيط(تعبير)
            let solver_names = ["جذور", "تقاطع", "قيم_قصوي", "قيم_عظمي",
                "قيم_صغري", "عظمي", "صغري", "نقط_انقلاب", "اشتقاق", "تبسيط"];
            let user_defined_early = interp.as_ref().map(|i|
                i.math_funcs.contains_key(name) || i.funcs.contains_key(name))
                .unwrap_or(false);
            if solver_names.contains(&name.as_str()) && !user_defined_early {
                if args.is_empty() {
                    return Err(format!("«{}» تحتاج دالة أو تعبيرًا", name));
                }
                let degrees = angles_degrees(vars);
                if name == "اشتقاق" || name == "تبسيط" {
                    let expr = symbolic_arg(&args[0], funcs.as_ref(),
                                            vars, degrees)?;
                    let out = if name == "اشتقاق" {
                        symbolic_derivative(&expr, degrees)?
                    } else {
                        symbolic_simplify(&expr, degrees)?
                    };
                    // اشتقاق(د، عند: ٢): قيمة المشتقة عند نقطة،
                    // دقيقة بالكسور إن كانت النقطة والتعبير دقيقين
                    if name == "اشتقاق" && args.len() >= 2 {
                        let at = eval_expr_xyz(&args[1], vars,
                            interp.as_deref_mut(), xyz)?;
                        let mut env = vars.clone();
                        env.insert("س".to_string(), at);
                        return eval_expr_xyz(&out, &env, None, None);
                    }
                    return Ok(Value::Symbolic(out, vars.clone()));
                }
                // حدود الفترة: افتراضيًا [-١٠، ١٠]
                let mut nums = Vec::new();
                let num_from = if name == "تقاطع" { 2 } else { 1 };
                for a in args.iter().skip(num_from) {
                    nums.push(eval_expr_xyz(a, vars,
                        interp.as_deref_mut(), xyz)?.as_num()?);
                }
                let (lo, hi) = match nums.len() {
                    0 => (-10.0, 10.0),
                    1 => return Err(format!(
                        "«{}» تحتاج حدين: من، إلى", name)),
                    _ => (nums[0], nums[1]),
                };
                if !lo.is_finite() || !hi.is_finite() || !(lo < hi) {
                    return Err(format!(
                        "«{}»: الفترة تحتاج من < إلى وحدين منتهيين", name));
                }
                if hi - lo > 1e6 {
                    return Err(format!(
                        "«{}»: الفترة واسعة جدًا؛ ضيّقها حتى لا تضيع الجذور بين العينات",
                        name));
                }
                let f_expr = resolve_func_expr(&args[0], funcs.as_ref(), vars)?;
                let f = |x: f64| eval_at(&f_expr, vars, x, 0.0, 0.0);
                return Ok(match name.as_str() {
                    "جذور" => Value::Vector(find_roots(&f, lo, hi)?),
                    "تقاطع" => {
                        if args.len() < 2 {
                            return Err("«تقاطع» يحتاج دالتين: تقاطع(د، هـ، من، إلى)".into());
                        }
                        let g_expr = resolve_func_expr(
                            &args[1], funcs.as_ref(), vars)?;
                        let diff = |x: f64|
                            eval_at(&f_expr, vars, x, 0.0, 0.0)
                                - eval_at(&g_expr, vars, x, 0.0, 0.0);
                        Value::Matrix(find_roots(&diff, lo, hi)?.into_iter()
                            .map(|x| vec![x, (f(x)
                                + eval_at(&g_expr, vars, x, 0.0, 0.0)) / 2.0])
                            .collect())
                    }
                    "نقط_انقلاب" => Value::Matrix(
                        find_inflections(&f, lo, hi).into_iter()
                            .map(|(x, y)| vec![x, y]).collect()),
                    _ => {
                        let want = match name.as_str() {
                            "قيم_عظمي" | "عظمي" => 1,
                            "قيم_صغري" | "صغري" => -1,
                            _ => 0,
                        };
                        Value::Matrix(find_extrema(&f, lo, hi).into_iter()
                            .filter(|(_, _, k)| want == 0 || *k == want)
                            .map(|(x, y, _)| vec![x, y]).collect())
                    }
                });
            }

            // مكتبة «تحليل»: المعامل الأول دالة (اسمها أو تعبير في س) لا قيمة،
            // فتُعالج قبل تقييم المعاملات: مماس(د، عند: ١)،
            // مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢، مستطيلات: ١٠)
            if ["مماس", "ميل_المماس", "مشتقه", "مساحه_تحت_المنحني",
                "تكامل_محدد", "نهايه", "نها"].contains(&name.as_str()) {
                if args.len() < 2 {
                    return Err(format!("«{}» تحتاج دالة وقيمة", name));
                }
                let f_expr = resolve_func_expr(&args[0], funcs.as_ref(), vars)?;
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
                            riemann: match nums.get(2) {
                                Some(n) => Some(checked_count(*n, 1, 2_000, "مستطيلات")?),
                                None => None,
                            },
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
                "مطلق" | "مقياس" | "معيار" | "abs" => match vals.first() {
                    Some(Value::Rational(n, d)) =>
                        Ok(Value::Rational(n.checked_abs().unwrap_or(*n), *d)),
                    _ => Ok(Value::Num(match vals.first() {
                    Some(Value::Complex(a, b)) => (a * a + b * b).sqrt(),
                    Some(Value::Vector(v)) =>
                        v.iter().map(|x| x * x).sum::<f64>().sqrt(),
                    _ => { need(1)?; nums[0].abs() }
                }))},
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
                    let n = checked_count(nums[0], 3, 10_000, "مضلع_منتظم")?;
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
                    let r0 = vals.first().and_then(|v| v.as_num().ok());
                    let r1 = vals.get(1).and_then(|v| v.as_num().ok());
                    let (center, r) = match (r0, r1, vals.len()) {
                        (Some(r), _, n) if n >= 2 =>
                            (point2(&vals, 1).unwrap_or([0.0, 0.0]), r),
                        (None, Some(r), _) => (point2(&vals, 0)?, r),
                        (Some(r), None, 1) => ([0.0, 0.0], r),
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
                    Some(Value::Rational(n, d)) => {
                        if *n == 0 { return Err("القسمة على صفر".into()); }
                        Ok(rational_value(*d as i128, *n as i128)
                            .unwrap_or(Value::Num(*d as f64 / *n as f64)))
                    }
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
                // حل نظام خطي أ س = ب (حذف جاوسي بارتكاز جزئي، سقف ١٢٨)
                // أو مصفوفة موسعة واحدة [أ | ب]
                "حل_نظام" => {
                    match (vals.first(), vals.get(1)) {
                        (Some(Value::Matrix(m)), Some(Value::Vector(b))) =>
                            Ok(Value::Vector(solve_linear(m, b)?)),
                        (Some(Value::Matrix(m)), None)
                            if !m.is_empty() && m[0].len() == m.len() + 1 => {
                            let a: Vec<Vec<f64>> = m.iter()
                                .map(|r| r[..m.len()].to_vec()).collect();
                            let b: Vec<f64> = m.iter()
                                .map(|r| *r.last().unwrap()).collect();
                            Ok(Value::Vector(solve_linear(&a, &b)?))
                        }
                        _ => Err("«حل_نظام» يحتاج مصفوفة ومتجهًا: \
                                  حل_نظام([[٢، ١]، [١، ٣]]، [٥، ١٠])".into()),
                    }
                }
                // منشئ كسر دقيق صريح: كسر(١، ٣)
                "كسر" => {
                    need(2)?;
                    match (vals.first().and_then(exact_pair),
                           vals.get(1).and_then(exact_pair)) {
                        (Some((n, 1)), Some((d, 1))) => {
                            if d == 0 { return Err("القسمة على صفر".into()); }
                            Ok(rational_value(n as i128, d as i128)
                                .unwrap_or(Value::Num(n as f64 / d as f64)))
                        }
                        _ => {
                            if nums[1] == 0.0 {
                                return Err("القسمة على صفر".into());
                            }
                            Ok(Value::Num(nums[0] / nums[1]))
                        }
                    }
                }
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
                    Some(v @ Value::Rational(..)) => Ok(v.clone()),
                    Some(Value::Num(n)) => Ok(Value::Num(*n)),
                    _ => Err("«جزء_حقيقي» يعمل على عدد مركب".into()),
                },
                "جزء_تخيلي" => match vals.first() {
                    Some(Value::Complex(_, b)) => Ok(Value::Num(*b)),
                    Some(Value::Rational(..)) | Some(Value::Num(_)) =>
                        Ok(Value::Num(0.0)),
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
                    if data.iter().any(|v| !v.is_finite()) {
                        return Err("البيانات الإحصائية تحتاج أعدادًا منتهية؛ \
                                    وُجدت قيمة غير معرّفة أو لا نهائية".into());
                    }
                    let mean = data.iter().sum::<f64>() / data.len() as f64;
                    Ok(match name.as_str() {
                        "متوسط" | "الوسط_الحسابي" | "وسط_حسابي" | "وسط" => Value::Num(mean),
                        "وسيط" => {
                            data.sort_by(|a, b| a.total_cmp(b));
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
                    let n = checked_count(nums[0], 0, 170, "عاملي")?;
                    Ok(Value::Num((1..=n as u64)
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
                        Some(a) => checked_count(
                            eval_expr_xyz(a, vars, interp.as_deref_mut(), xyz)?
                                .as_num()?, 1, 2_000, "مستطيلات")?,
                        None => return Err("«مستطيلات» تحتاج عددًا".into()),
                    };
                    return Ok(match &**s {
                        Shape2D::AreaUnder { expr, env, a, b, .. } =>
                            Value::Shape(Box::new(Shape2D::AreaUnder {
                                expr: expr.clone(), env: env.clone(),
                                a: *a, b: *b, riemann: Some(n) })),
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
        if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r < 0.0 {
            return;
        }
        // قصّ على حدود اللوحة قبل التكرار: دائرة عملاقة لا تدور ملايين المرات
        let x_min = ((cx - r).floor() as i64).clamp(0, self.w as i64 - 1);
        let x_max = ((cx + r).ceil() as i64).clamp(0, self.w as i64 - 1);
        let y_min = ((cy - r).floor() as i64).clamp(0, self.h as i64 - 1);
        let y_max = ((cy + r).ceil() as i64).clamp(0, self.h as i64 - 1);
        if cx + r < 0.0 || cx - r > self.w as f64
            || cy + r < 0.0 || cy - r > self.h as f64 { return; }
        for py in y_min..=y_max {
            for px in x_min..=x_max {
                let (dx, dy) = (px as f64 - cx, py as f64 - cy);
                if dx * dx + dy * dy <= r * r {
                    self.set(px as i32, py as i32, c);
                }
            }
        }
    }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: Rgb, thick: f64) {
        // قصّ Liang-Barsky على مستطيل اللوحة قبل حلقة الرسم
        let (mut ax, mut ay, mut bx, mut by) = (x0, y0, x1, y1);
        let (dx, dy) = (bx - ax, by - ay);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(-dx, ax), (dx, self.w as f64 - ax),
                       (-dy, ay), (dy, self.h as f64 - ay)] {
            if p.abs() < 1e-12 {
                if q < 0.0 { return; }
            } else {
                let t = q / p;
                if p < 0.0 { t0 = t0.max(t); } else { t1 = t1.min(t); }
                if t0 > t1 { return; }
            }
        }
        bx = ax + dx * t1; by = ay + dy * t1;
        ax += dx * t0; ay += dy * t0;
        let steps = (((bx - ax).abs().max((by - ay).abs())) * 2.0).ceil() as i32;
        if steps <= 0 { self.disc(ax, ay, thick, c); return; }
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            self.disc(ax + (bx - ax) * t, ay + (by - ay) * t, thick, c);
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: Rgb, alpha: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            for k in 0..3 {
                self.px[i][k] = (self.px[i][k] as f64 * (1.0 - alpha)
                    + c[k] as f64 * alpha + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
    /// مزج بتغطية بكسل فرعية (Subpixel AA): الحافة تتدرج بدل التعرج
    fn blend_aa(&mut self, x: i32, y: i32, c: Rgb, alpha: f64) {
        let a = alpha.clamp(0.0, 1.0);
        if a <= 0.0 { return; }
        // تنعيم smoothstep حول الحافة
        self.blend(x, y, c, a * a * (3.0 - 2.0 * a));
    }
    fn disc_aa(&mut self, cx: f64, cy: f64, r: f64, c: Rgb) {
        if !cx.is_finite() || !cy.is_finite() || !r.is_finite() { return; }
        let x_min = ((cx - r - 1.0).floor() as i64).clamp(0, self.w as i64 - 1);
        let x_max = ((cx + r + 1.0).ceil() as i64).clamp(0, self.w as i64 - 1);
        let y_min = ((cy - r - 1.0).floor() as i64).clamp(0, self.h as i64 - 1);
        let y_max = ((cy + r + 1.0).ceil() as i64).clamp(0, self.h as i64 - 1);
        for py64 in y_min..=y_max {
            for px64 in x_min..=x_max {
                let px = px64 as i32;
                let py = py64 as i32;
                let d = ((px as f64 + 0.5 - cx).powi(2)
                    + (py as f64 + 0.5 - cy).powi(2)).sqrt();
                self.blend_aa(px, py, c, r + 0.5 - d);
            }
        }
    }
    /// خط منعم الحواف: تغطية كل بكسل من مسافته إلى القطعة
    fn line_aa(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: Rgb, radius: f64) {
        let pad = radius + 1.0;
        // قصّ صندوق الخط على اللوحة: خط بطول مليار لا يدور إلا على بكسلاتها
        let (min_x, max_x) = (((x0.min(x1) - pad).floor() as i64)
                                  .clamp(0, self.w as i64 - 1) as i32,
                              ((x0.max(x1) + pad).ceil() as i64)
                                  .clamp(0, self.w as i64 - 1) as i32);
        let (min_y, max_y) = (((y0.min(y1) - pad).floor() as i64)
                                  .clamp(0, self.h as i64 - 1) as i32,
                              ((y0.max(y1) + pad).ceil() as i64)
                                  .clamp(0, self.h as i64 - 1) as i32);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-12);
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let (qx, qy) = (px as f64 + 0.5, py as f64 + 0.5);
                let t = (((qx - x0) * dx + (qy - y0) * dy) / len2).clamp(0.0, 1.0);
                let d = ((qx - x0 - dx * t).powi(2)
                    + (qy - y0 - dy * t).powi(2)).sqrt();
                self.blend_aa(px, py, c, radius + 0.5 - d);
            }
        }
    }
    /// عرض نص المحاور بوحدات بكسل وفق تقدم الحروف في الخط الحقيقي.
    fn digit_width(text: &str) -> i32 {
        let scale = 0.015; // ~15px em كأرقام GeoGebra، لا 30px
        text.chars().map(|ch| AXIS_FONT.iter().find(|g| g.0 == ch)
            .map(|g| (g.1 as f64 * scale).ceil() as i32).unwrap_or(0)).sum()
    }
    /// أرقام تدريج PNG بمخططات Noto Sans Arabic Bold الحقيقية
    /// (١٢٣٤٥٦٧٨٩٠)، مملوءة بقاعدة اللف غير الصفري وتنعيم ٤×٤.
    fn digit(&mut self, x: i32, y: i32, text: &str, c: Rgb) {
        let scale = 0.015; // ~15px em كأرقام GeoGebra، لا 30px
        let baseline = y as f64 + 10.0;
        let mut cx = x as f64;
        for ch in text.chars() {
            let Some(glyph) = AXIS_FONT.iter().find(|g| g.0 == ch) else { continue };
            let contours: Vec<Vec<(f64, f64)>> = glyph.2.iter().map(|contour|
                contour.iter().map(|&(gx, gy)|
                    (cx + gx as f64 * scale, baseline - gy as f64 * scale)).collect()).collect();
            let (mut min_x, mut min_y, mut max_x, mut max_y) =
                (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for contour in &contours { for &(px, py) in contour {
                min_x = min_x.min(px); min_y = min_y.min(py);
                max_x = max_x.max(px); max_y = max_y.max(py);
            }}
            if min_x <= max_x {
                for py in min_y.floor() as i32..=max_y.ceil() as i32 {
                    for px in min_x.floor() as i32..=max_x.ceil() as i32 {
                        let mut covered = 0;
                        for sy in 0..4 { for sx in 0..4 {
                            let (qx, qy) = (px as f64 + (sx as f64 + 0.5) / 4.0,
                                            py as f64 + (sy as f64 + 0.5) / 4.0);
                            let mut winding = 0i32;
                            for contour in &contours {
                                for i in 0..contour.len() {
                                    let (x0, y0) = contour[i];
                                    let (x1, y1) = contour[(i + 1) % contour.len()];
                                    let cross = (x1 - x0) * (qy - y0) - (qx - x0) * (y1 - y0);
                                    if y0 <= qy && y1 > qy && cross > 0.0 { winding += 1; }
                                    if y0 > qy && y1 <= qy && cross < 0.0 { winding -= 1; }
                                }
                            }
                            if winding != 0 { covered += 1; }
                        }}
                        if covered > 0 {
                            self.blend(px, py, c, covered as f64 / 16.0 * 0.98);
                        }
                    }
                }
            }
            cx += glyph.1 as f64 * scale;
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
        // بوابة الرسم/الحلّال: الكسر الدقيق يتحول f64 هنا
        Ok(v) => v.as_num().ok().filter(|n| n.is_finite())
            .unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}


/// عينات متكيفة مع الانحناء: تقسيم متكرر حتى ينحرف وسط القطعة عن
/// الوتر أقل من tol، وقطع صريح عند خطوط التقارب (قفزة/لانهاية)
/// فلا يصل خط وهمي بين فرعي ظا أو ١/س. الناتج قطع منفصلة.
fn adaptive_segments<F: Fn(f64) -> Option<(f64, f64)>>(
    f: &F, a: f64, b: f64, tol: f64, max_jump: f64) -> Vec<Vec<(f64, f64)>> {
    fn rec<F: Fn(f64) -> Option<(f64, f64)>>(
        f: &F, a: f64, pa: Option<(f64, f64)>, b: f64, pb: Option<(f64, f64)>,
        tol: f64, max_jump: f64, depth: usize,
        out: &mut Vec<Option<(f64, f64)>>) {
        let m = (a + b) / 2.0;
        let pm = f(m);
        let need = match (pa, pm, pb) {
            (Some(pa), Some(pm), Some(pb)) => {
                let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-12);
                let dev = ((pm.0 - pa.0) * dy - (pm.1 - pa.1) * dx).abs() / len;
                dev > tol || len > max_jump
            }
            _ => true,
        };
        if need && depth > 0 {
            rec(f, a, pa, m, pm, tol, max_jump, depth - 1, out);
            rec(f, m, pm, b, pb, tol, max_jump, depth - 1, out);
            return;
        }
        // عند أعمق تقسيم: قفزة كبيرة = خط تقارب، اقطع ولا تصل الفرعين
        if let (Some(pa), Some(pb)) = (pa, pb) {
            let jump = ((pb.0 - pa.0).powi(2) + (pb.1 - pa.1).powi(2)).sqrt();
            if jump > max_jump { out.push(None); }
        }
        out.push(pb);
    }
    let mut seq: Vec<Option<(f64, f64)>> = vec![f(a)];
    rec(f, a, f(a), b, f(b), tol, max_jump, 14, &mut seq);
    let mut segs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    for pt in seq {
        match pt {
            Some(p) => {
                if cur.last().map(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() > 1e-12)
                    .unwrap_or(true) {
                    cur.push(p);
                }
            }
            None => {
                if cur.len() >= 2 { segs.push(std::mem::take(&mut cur)); }
                else { cur.clear(); }
            }
        }
    }
    if cur.len() >= 2 { segs.push(cur); }
    segs
}

/// Marching Squares بدقة عالية وحسم الخلية السرجية بإشارة المركز:
/// قطع مستقيمة على منحنى f(س،ص)=٠ داخل مربع المركز±المدى.
fn marching_squares(expr: &Expr, env: &HashMap<String, Value>,
                    center: (f64, f64), range: f64, n: usize)
    -> Vec<((f64, f64), (f64, f64))> {
    let mut grid = vec![0.0f64; (n + 1) * (n + 1)];
    for j in 0..=n {
        for i in 0..=n {
            let x = center.0 - range + 2.0 * range * i as f64 / n as f64;
            let y = center.1 + range - 2.0 * range * j as f64 / n as f64;
            grid[j * (n + 1) + i] = eval_at(expr, env, x, y, 0.0);
        }
    }
    let pt = |i: usize, j: usize| -> (f64, f64) {
        (center.0 - range + 2.0 * range * i as f64 / n as f64,
         center.1 + range - 2.0 * range * j as f64 / n as f64)
    };
    let mut out = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let vals: Vec<f64> = corners.iter()
                .map(|&(x, y)| grid[y * (n + 1) + x]).collect();
            if vals.iter().any(|v| !v.is_finite()) { continue; }
            let mut crossings: Vec<Option<(f64, f64)>> = vec![None; 4];
            for k in 0..4 {
                let (x0, y0) = corners[k];
                let (x1, y1) = corners[(k + 1) % 4];
                let (v0, v1) = (vals[k], vals[(k + 1) % 4]);
                if (v0 < 0.0) != (v1 < 0.0) {
                    let t = v0 / (v0 - v1);
                    let (a, b) = (pt(x0, y0), pt(x1, y1));
                    crossings[k] = Some((a.0 + (b.0 - a.0) * t,
                                         a.1 + (b.1 - a.1) * t));
                }
            }
            let present: Vec<usize> = (0..4).filter(|&k| crossings[k].is_some()).collect();
            match present.len() {
                2 => out.push((crossings[present[0]].unwrap(),
                               crossings[present[1]].unwrap())),
                4 => {
                    // خلية سرجية: إشارة المركز تحسم أي القطرين متصل
                    let (mx, my) = ((pt(i, j).0 + pt(i + 1, j).0) / 2.0,
                                    (pt(i, j).1 + pt(i, j + 1).1) / 2.0);
                    let vc = eval_at(expr, env, mx, my, 0.0);
                    let pairs = if (vc < 0.0) == (vals[0] < 0.0) {
                        [(0, 1), (2, 3)]
                    } else {
                        [(3, 0), (1, 2)]
                    };
                    for (a, b) in pairs {
                        out.push((crossings[a].unwrap(), crossings[b].unwrap()));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// لوحة ثنائية الأبعاد: محاور س/ص، منحنيات صريحة وقطبية وضمنية (Marching Squares).
fn render_2d(cv: &mut Canvas, scene: &Scene, ox: usize, oy: usize, w: usize, h: usize) {
    cv.rect(ox, oy, ox + w, oy + h, [250, 250, 247]);
    let (bcx, bcy, range) = scene_bounds_2d(scene);
    // مقياس موحّد للمحورين حتى تبقى الدائرة دائرة، واحتواء تلقائي بهامش
    let scale = (w.min(h) as f64) / (2.0 * range);
    let cx = ox as f64 + w as f64 / 2.0;
    let cy = oy as f64 + h as f64 / 2.0;
    let half_x = range * w as f64 / w.min(h) as f64;
    let half_y = range * h as f64 / w.min(h) as f64;
    let to_px = |s: f64, p: f64| -> (f64, f64) {
        (cx + (s - bcx) * scale, cy - (p - bcy) * scale)
    };
    let major = if range <= 7.5 { 1.0 } else { nice_step(range / 5.0) };
    let minor = major / 5.0;
    if scene.show_axes {
        // شبكة فرعية خافتة ثم رئيسية، بخطوط منعمّة الحواف
        let draw_grid = |cv: &mut Canvas, step: f64, color: Rgb, radius: f64| {
            let mut v = ((bcx - half_x) / step).ceil() * step;
            while v <= bcx + half_x {
                if v.abs() > step * 0.01 {
                    let (x, _) = to_px(v, 0.0);
                    cv.line_aa(x, oy as f64, x, (oy + h) as f64, color, radius);
                }
                v += step;
            }
            let mut v = ((bcy - half_y) / step).ceil() * step;
            while v <= bcy + half_y {
                if v.abs() > step * 0.01 {
                    let (_, y) = to_px(0.0, v);
                    cv.line_aa(ox as f64, y, (ox + w) as f64, y, color, radius);
                }
                v += step;
            }
        };
        draw_grid(cv, minor, [238, 240, 243], 0.45);
        draw_grid(cv, major, [218, 222, 229], 0.55);
        // محورا السينات والصادات مع أسهم وشرطات تدريج
        let (x0, y0) = to_px(0.0, 0.0);
        let axis_c = [70, 76, 90];
        if y0 >= oy as f64 && y0 <= (oy + h) as f64 {
            cv.line_aa(ox as f64, y0, (ox + w) as f64, y0, axis_c, 1.0);
            // سهم محور السينات عند الطرف الأيمن
            let ex = (ox + w) as f64 - 2.0;
            cv.line_aa(ex, y0, ex - 11.0, y0 - 5.0, axis_c, 1.0);
            cv.line_aa(ex, y0, ex - 11.0, y0 + 5.0, axis_c, 1.0);
            let mut v = ((bcx - half_x) / major).ceil() * major;
            while v <= bcx + half_x {
                if v.abs() > major * 0.01 {
                    let (x, _) = to_px(v, 0.0);
                    cv.line_aa(x, y0 - 5.0, x, y0 + 5.0, axis_c, 0.9);
                }
                v += major;
            }
        }
        if x0 >= ox as f64 && x0 <= (ox + w) as f64 {
            cv.line_aa(x0, oy as f64, x0, (oy + h) as f64, axis_c, 1.0);
            let ey = oy as f64 + 2.0;
            cv.line_aa(x0, ey, x0 - 5.0, ey + 11.0, axis_c, 1.0);
            cv.line_aa(x0, ey, x0 + 5.0, ey + 11.0, axis_c, 1.0);
            let mut v = ((bcy - half_y) / major).ceil() * major;
            while v <= bcy + half_y {
                if v.abs() > major * 0.01 {
                    let (_, y) = to_px(0.0, v);
                    cv.line_aa(x0 - 5.0, y, x0 + 5.0, y, axis_c, 0.9);
                }
                v += major;
            }
        }
    }
    let tol = 0.35 / scale; // انحراف أقل من ثلث بكسل
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Curve2D { expr, env, color } => {
                let f = |x: f64| {
                    let y = eval_at(expr, env, x, 0.0, 0.0);
                    if y.is_finite() && (y - bcy).abs() <= half_y * 1.05 {
                        Some((x, y))
                    } else { None }
                };
                for seg in adaptive_segments(&f, bcx - half_x, bcx + half_x,
                                             tol, half_y * 0.9) {
                    for pair in seg.windows(2) {
                        let a = to_px(pair[0].0, pair[0].1);
                        let b = to_px(pair[1].0, pair[1].1);
                        cv.line_aa(a.0, a.1, b.0, b.1, *color, 1.15);
                    }
                }
            }
            Drawn::Polar { expr, env, color } => {
                let f = |th: f64| {
                    let r = eval_at(expr, env, th, 0.0, 0.0);
                    if r.is_finite() && r.abs() <= range * 1.6 {
                        Some((r * th.cos(), r * th.sin()))
                    } else { None }
                };
                for seg in adaptive_segments(&f, 0.0, 2.0 * std::f64::consts::PI,
                                             tol, range * 0.9) {
                    for pair in seg.windows(2) {
                        let a = to_px(pair[0].0, pair[0].1);
                        let b = to_px(pair[1].0, pair[1].1);
                        cv.line_aa(a.0, a.1, b.0, b.1, *color, 1.15);
                    }
                }
            }
            Drawn::Implicit2D { expr, env, color } => {
                for (a, b) in marching_squares(expr, env, (bcx, bcy),
                                               half_x.max(half_y), 320) {
                    let (pa, pb) = (to_px(a.0, a.1), to_px(b.0, b.1));
                    cv.line_aa(pa.0, pa.1, pb.0, pb.1, *color, 1.15);
                }
            }
            Drawn::Inequality { expr, env, color, strict } => {
                // تظليل منطقة الحل بكسلًا بكسلًا (expr سالب داخلها)
                for py in oy..oy + h {
                    let y = bcy - (py as f64 + 0.5 - cy) / scale;
                    for px in ox..ox + w {
                        let x = bcx + (px as f64 + 0.5 - cx) / scale;
                        let v = eval_at(expr, env, x, y, 0.0);
                        if v.is_finite() && (v < 0.0 || (v == 0.0 && !strict)) {
                            cv.blend(px as i32, py as i32, *color, 0.32);
                        }
                    }
                }
                // الحد: متصل لغير الصارمة، متقطع خفيف للصارمة
                let border = darkened(*color, if *strict { 0.75 } else { 0.55 });
                for (i, (a, b)) in marching_squares(
                    expr, env, (bcx, bcy), half_x.max(half_y), 320)
                    .into_iter().enumerate() {
                    if *strict && i % 2 == 1 { continue; }
                    let (pa, pb) = (to_px(a.0, a.1), to_px(b.0, b.1));
                    cv.line_aa(pa.0, pa.1, pb.0, pb.1, border, 1.15);
                }
            }
            Drawn::Shape(shape, color) => {
                let seg = |cv: &mut Canvas, a: [f64; 2], b: [f64; 2], c: Rgb| {
                    let (x0, y0) = to_px(a[0], a[1]);
                    let (x1, y1) = to_px(b[0], b[1]);
                    cv.line_aa(x0, y0, x1, y1, c, 1.15);
                };
                match shape {
                    Shape2D::Segment(a, b) => {
                        seg(cv, *a, *b, *color);
                        for p in [a, b] {
                            let (x, y) = to_px(p[0], p[1]);
                            cv.disc_aa(x, y, 4.0, *color);
                        }
                    }
                    Shape2D::Ray(a, dir) => {
                        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-9);
                        let end = [a[0] + dir[0] / len * range * 1.8,
                                   a[1] + dir[1] / len * range * 1.8];
                        seg(cv, *a, end, *color);
                        let (x, y) = to_px(a[0], a[1]);
                        cv.disc_aa(x, y, 4.0, *color);
                    }
                    Shape2D::Polygon(pts, filled) => {
                        if *filled && pts.len() >= 3 {
                            let min_x = pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
                            let max_x = pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
                            let min_y = pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
                            let max_y = pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
                            let (px0, py1) = to_px(min_x, min_y);
                            let (px1, py0) = to_px(max_x, max_y);
                            for py in (py0 as i32).max(oy as i32)..=(py1 as i32).min((oy + h - 1) as i32) {
                                for px in (px0 as i32).max(ox as i32)..=(px1 as i32).min((ox + w - 1) as i32) {
                                    // عينتان فرعيتان أفقيًا لتنعيم حافة التعبئة
                                    let mut hits = 0;
                                    for sub in [0.25, 0.75] {
                                        let s = bcx + (px as f64 + sub - cx) / scale;
                                        let p = bcy - (py as f64 + 0.5 - cy) / scale;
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
                                        if inside { hits += 1; }
                                    }
                                    if hits > 0 {
                                        cv.blend(px, py, *color, 0.35 * hits as f64 / 2.0);
                                    }
                                }
                            }
                        }
                        let border = if *filled { darkened(*color, 0.55) } else { *color };
                        for i in 0..pts.len() {
                            seg(cv, pts[i], pts[(i + 1) % pts.len()], border);
                        }
                    }
                    Shape2D::Points(pts) => {
                        for p in pts {
                            let (x, y) = to_px(p[0], p[1]);
                            cv.disc_aa(x, y, 5.0, *color);
                        }
                    }
                    Shape2D::Circle(center, r) => {
                        let n = ((2.0 * std::f64::consts::PI * r * scale / 2.0) as usize)
                            .clamp(180, 1440);
                        let mut prev: Option<(f64, f64)> = None;
                        for i in 0..=n {
                            let th = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
                            let pt = to_px(center[0] + r * th.cos(),
                                           center[1] + r * th.sin());
                            if let Some(q) = prev {
                                cv.line_aa(q.0, q.1, pt.0, pt.1, *color, 1.15);
                            }
                            prev = Some(pt);
                        }
                    }
                    Shape2D::AreaUnder { expr, env, a, b, riemann } => {
                        // تعبئة شفافة ٠٫٣٨ عمودًا لكل بكسل، فلا تحجب المنحنى
                        let (px_a, _) = to_px(*a, 0.0);
                        let (px_b, _) = to_px(*b, 0.0);
                        let (lo_px, hi_px) = (px_a.min(px_b), px_a.max(px_b));
                        for px in (lo_px.floor() as i32).max(ox as i32)
                            ..=(hi_px.ceil() as i32).min((ox + w - 1) as i32) {
                            let x = bcx + (px as f64 + 0.5 - cx) / scale;
                            if x < a.min(*b) || x > a.max(*b) { continue; }
                            let fx = match riemann {
                                Some(n) => {
                                    let rw = (b - a) / *n as f64;
                                    let mid = a + ((x - a) / rw).floor()
                                        .clamp(0.0, (*n - 1) as f64) * rw + rw / 2.0;
                                    eval_at(expr, env, mid, 0.0, 0.0)
                                }
                                None => eval_at(expr, env, x, 0.0, 0.0),
                            };
                            if !fx.is_finite() { continue; }
                            let (_, py_top) = to_px(x, fx.max(0.0));
                            let (_, py_bot) = to_px(x, fx.min(0.0));
                            for py in (py_top.floor() as i32).max(oy as i32)
                                ..=(py_bot.ceil() as i32).min((oy + h - 1) as i32) {
                                // تغطية جزئية عند الحافة العليا/السفلى
                                let cov = (py_bot.min(py as f64 + 1.0)
                                    - py_top.max(py as f64)).clamp(0.0, 1.0);
                                if cov > 0.0 {
                                    cv.blend(px, py, *color, 0.38 * cov);
                                }
                            }
                        }
                        let border = darkened(*color, 0.5);
                        if let Some(n) = riemann {
                            let rw = (b - a) / *n as f64;
                            for i in 0..*n {
                                let x0 = a + rw * i as f64;
                                let fx = eval_at(expr, env, x0 + rw / 2.0, 0.0, 0.0);
                                if !fx.is_finite() { continue; }
                                seg(cv, [x0, 0.0], [x0, fx], border);
                                seg(cv, [x0, fx], [x0 + rw, fx], border);
                                seg(cv, [x0 + rw, fx], [x0 + rw, 0.0], border);
                            }
                        } else {
                            // حد المنحنى نفسه فوق التظليل بلون داكن رفيع
                            let f = |x: f64| {
                                let y = eval_at(expr, env, x, 0.0, 0.0);
                                if y.is_finite() { Some((x, y)) } else { None }
                            };
                            for sgm in adaptive_segments(&f, *a, *b, tol, half_y) {
                                for pair in sgm.windows(2) {
                                    let pa = to_px(pair[0].0, pair[0].1);
                                    let pb = to_px(pair[1].0, pair[1].1);
                                    cv.line_aa(pa.0, pa.1, pb.0, pb.1, border, 1.0);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if scene.show_axes {
        // أرقام تدريج كاملة على المحورين وصفر عند نقطة الأصل
        let label_c = [45, 52, 70];
        let (x0, y0) = to_px(0.0, 0.0);
        let eastern = scene.axis_eastern;
        let fmt = |v: f64| -> String {
            let raw = if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) }
                else { format!("{:.2}", v).trim_end_matches('0').trim_end_matches('.').to_string() };
            localize_digits(&raw, eastern)
        };
        let mut v = ((bcx - half_x) / major).ceil() * major;
        while v <= bcx + half_x {
            if v.abs() > major * 0.01 {
                let (x, _) = to_px(v, 0.0);
                let t = fmt(v);
                let tw = Canvas::digit_width(&t);
                // فجوة واضحة تحت المحور وشرطته (كـGeoGebra): قمة الرقم
                // أسفل نهاية الشرطة (+٥) بأربع بكسلات، لا لاصقة بالمحور
                let ly = (y0 as i32 + 9).clamp(oy as i32 + 2, (oy + h) as i32 - 13);
                cv.digit((x as i32 - tw / 2).clamp(ox as i32 + 2, (ox + w) as i32 - tw - 2),
                         ly, &t, label_c);
            }
            v += major;
        }
        let mut v = ((bcy - half_y) / major).ceil() * major;
        while v <= bcy + half_y {
            if v.abs() > major * 0.01 {
                let (_, y) = to_px(0.0, v);
                let t = fmt(v);
                let tw = Canvas::digit_width(&t);
                let lx = (x0 as i32 + 11).clamp(ox as i32 + 2, (ox + w) as i32 - tw - 2);
                cv.digit(lx, (y as i32 - 5).clamp(oy as i32 + 2, (oy + h) as i32 - 13),
                         &t, label_c);
            }
            v += major;
        }
        cv.digit((x0 as i32 - 9).clamp(ox as i32 + 2, (ox + w) as i32 - 8),
                 (y0 as i32 + 9).clamp(oy as i32 + 2, (oy + h) as i32 - 13),
                 if eastern { "٠" } else { "0" }, label_c);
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

/// مسافة نقطة إلى مثلث في الفراغ (أقرب نقطة على الوجه/الحافة/الرأس)
fn point_triangle_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let sub = |u: [f64; 3], v: [f64; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 { return dot(ap, ap).sqrt(); }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 { return dot(bp, bp).sqrt(); }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let q = [a[0] + ab[0] * v, a[1] + ab[1] * v, a[2] + ab[2] * v];
        return dot(sub(p, q), sub(p, q)).sqrt();
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 { return dot(cp, cp).sqrt(); }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let q = [a[0] + ac[0] * w, a[1] + ac[1] * w, a[2] + ac[2] * w];
        return dot(sub(p, q), sub(p, q)).sqrt();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [b[0] + (c[0] - b[0]) * w, b[1] + (c[1] - b[1]) * w,
                 b[2] + (c[2] - b[2]) * w];
        return dot(sub(p, q), sub(p, q)).sqrt();
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    let q = [a[0] + ab[0] * v + ac[0] * w, a[1] + ab[1] * v + ac[1] * w,
             a[2] + ab[2] * v + ac[2] * w];
    dot(sub(p, q), sub(p, q)).sqrt()
}

/// رؤوس قاعدة مضلع منتظم بنفس اتجاه sdPoly (وجه عمودي على +ص)
fn regular_vertices(n: usize, r: f64, z: f64) -> Vec<[f64; 3]> {
    let an = std::f64::consts::PI / n as f64;
    (0..n).map(|k| {
        let phi = (2 * k + 1) as f64 * an;
        [r * phi.sin(), r * phi.cos(), z]
    }).collect()
}

/// SDF إقليدي دقيق لهرم منتظم محدب: مسافة لأقرب وجه مثلثي،
/// والإشارة من مستويات الأوجه (داخل = سالب بقدر أقرب وجه).
fn sd_pyramid_exact(p: [f64; 3], n: usize, r: f64, h: f64) -> f64 {
    let base = regular_vertices(n, r, -h / 2.0);
    let apex = [0.0, 0.0, h / 2.0];
    let mut dist = f64::INFINITY;
    for k in 0..n {
        dist = dist.min(point_triangle_dist(p, base[k], base[(k + 1) % n], apex));
    }
    for k in 1..n.saturating_sub(1) {
        dist = dist.min(point_triangle_dist(p, base[0], base[k], base[k + 1]));
    }
    // داخل؟ كل مستويات الأوجه الجانبية والقاعدة
    let centroid = [0.0, 0.0, -h / 6.0];
    let mut inside = p[2] >= -h / 2.0;
    for k in 0..n {
        let (a, b) = (base[k], base[(k + 1) % n]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [apex[0] - a[0], apex[1] - a[1], apex[2] - a[2]];
        let mut normal = [u[1] * v[2] - u[2] * v[1],
                          u[2] * v[0] - u[0] * v[2],
                          u[0] * v[1] - u[1] * v[0]];
        let face_c = [(a[0] + b[0] + apex[0]) / 3.0,
                      (a[1] + b[1] + apex[1]) / 3.0,
                      (a[2] + b[2] + apex[2]) / 3.0];
        if (face_c[0] - centroid[0]) * normal[0]
            + (face_c[1] - centroid[1]) * normal[1]
            + (face_c[2] - centroid[2]) * normal[2] < 0.0 {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        let plane = ((p[0] - a[0]) * normal[0] + (p[1] - a[1]) * normal[1]
            + (p[2] - a[2]) * normal[2])
            / (normal[0].powi(2) + normal[1].powi(2) + normal[2].powi(2)).sqrt();
        if plane > 0.0 { inside = false; }
    }
    if inside { -dist } else { dist }
}

/// SDF دقيق لسهم: كبسولة للساق + مخروط مقطوع للرأس (اتحاد دقيق الصفر)
fn sd_arrow_exact(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (ba[0].powi(2) + ba[1].powi(2) + ba[2].powi(2)).sqrt().max(1e-9);
    let u = [ba[0] / len, ba[1] / len, ba[2] / len];
    // الساق: كبسولة من a إلى ٧٥٪
    let pa = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let t = (pa[0] * u[0] + pa[1] * u[1] + pa[2] * u[2]).clamp(0.0, len * 0.75);
    let shaft = ((pa[0] - u[0] * t).powi(2) + (pa[1] - u[1] * t).powi(2)
        + (pa[2] - u[2] * t).powi(2)).sqrt() - 0.07;
    // الرأس: مخروط قاعدته نصف قطرها ٠٫٢٦ عند ٧٥٪ وقمته b
    let base = [a[0] + ba[0] * 0.75, a[1] + ba[1] * 0.75, a[2] + ba[2] * 0.75];
    let rel = [p[0] - base[0], p[1] - base[1], p[2] - base[2]];
    let z = rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
    let radial = ((rel[0] - u[0] * z).powi(2) + (rel[1] - u[1] * z).powi(2)
        + (rel[2] - u[2] * z).powi(2)).sqrt();
    let head_len = len * 0.25;
    // مسافة في مستوى (نصف القطر، المحور) إلى مثلث المقطع
    let profile = [(0.0, 0.0), (0.26, 0.0), (0.0, head_len)];
    let seg2 = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| -> f64 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy)
            / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        ((p.0 - a.0 - dx * t).powi(2) + (p.1 - a.1 - dy * t).powi(2)).sqrt()
    };
    let q = (radial, z);
    // المحور نفسه ليس سطحًا في الفراغ، فلا يدخل في المسافة
    let d_head = seg2(q, profile[0], profile[1])
        .min(seg2(q, profile[1], profile[2]));
    let inside_head = z >= 0.0 && z <= head_len
        && radial <= 0.26 * (1.0 - z / head_len);
    let head = if inside_head { -d_head } else { d_head };
    shaft.min(head)
}

/// صندوق احتواء AABB لمجسّم — لتخطي حساب SDF البعيد عن الشعاع.
/// static_only=true للشيدر: لا صندوق إن كان معامل حيًّا (زمن/منزلق).
fn solid_bounds(s: &Solid, static_only: bool) -> Option<([f64; 3], [f64; 3])> {
    fn val(d: &Dyn, static_only: bool) -> Option<f64> {
        match d {
            Dyn::Const(n) => Some(*n),
            Dyn::Expr(..) if static_only => None,
            _ => Some(d.val()),
        }
    }
    let cube = |r: [f64; 3]| Some(([-r[0], -r[1], -r[2]], r));
    match s {
        Solid::Sphere(r) => { let r = val(r, static_only)?.abs(); cube([r, r, r]) }
        Solid::Cube(x, y, z) => cube([val(x, static_only)?.abs() / 2.0,
                                      val(y, static_only)?.abs() / 2.0,
                                      val(z, static_only)?.abs() / 2.0]),
        Solid::Cylinder(r, h) | Solid::Cone(r, h) => {
            let (r, h) = (val(r, static_only)?.abs(), val(h, static_only)?.abs());
            cube([r, r, h / 2.0])
        }
        Solid::Torus(big, small) => {
            let (b, sm) = (val(big, static_only)?.abs(), val(small, static_only)?.abs());
            cube([b + sm, b + sm, sm])
        }
        Solid::Prism(_, r, h) | Solid::Pyramid(_, r, h) => {
            let (r, h) = (val(r, static_only)?.abs(), val(h, static_only)?.abs());
            cube([r, r, h / 2.0])
        }
        Solid::Arrow(a, b) => Some((
            [a[0].min(b[0]) - 0.3, a[1].min(b[1]) - 0.3, a[2].min(b[2]) - 0.3],
            [a[0].max(b[0]) + 0.3, a[1].max(b[1]) + 0.3, a[2].max(b[2]) + 0.3])),
        Solid::Translate(c, t) => {
            let (lo, hi) = solid_bounds(c, static_only)?;
            let t = [val(&t[0], static_only)?, val(&t[1], static_only)?,
                     val(&t[2], static_only)?];
            Some(([lo[0] + t[0], lo[1] + t[1], lo[2] + t[2]],
                  [hi[0] + t[0], hi[1] + t[1], hi[2] + t[2]]))
        }
        Solid::Rotate(c, axis, angle) => {
            let (lo, hi) = solid_bounds(c, static_only)?;
            let a = val(angle, static_only)?;
            let (co, si) = (a.cos(), a.sin());
            let (mut nlo, mut nhi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for mask in 0..8 {
                let q = [if mask & 1 == 0 { lo[0] } else { hi[0] },
                         if mask & 2 == 0 { lo[1] } else { hi[1] },
                         if mask & 4 == 0 { lo[2] } else { hi[2] }];
                // الدوران الأمامي عكس تحويل SDF العكسي
                let r = match axis {
                    0 => [q[0], co * q[1] - si * q[2], si * q[1] + co * q[2]],
                    1 => [co * q[0] + si * q[2], q[1], -si * q[0] + co * q[2]],
                    _ => [co * q[0] - si * q[1], si * q[0] + co * q[1], q[2]],
                };
                for i in 0..3 { nlo[i] = nlo[i].min(r[i]); nhi[i] = nhi[i].max(r[i]); }
            }
            Some((nlo, nhi))
        }
        Solid::Scale(c, f) => {
            let (lo, hi) = solid_bounds(c, static_only)?;
            let f = val(f, static_only)?;
            let mut nlo = [0.0; 3];
            let mut nhi = [0.0; 3];
            for i in 0..3 {
                nlo[i] = (lo[i] * f).min(hi[i] * f);
                nhi[i] = (lo[i] * f).max(hi[i] * f);
            }
            Some((nlo, nhi))
        }
        Solid::Colored(c, _) | Solid::Transparent(c, _) => solid_bounds(c, static_only),
        Solid::Reflect(c, axis) => {
            let (mut lo, mut hi) = solid_bounds(c, static_only)?;
            std::mem::swap(&mut lo[*axis], &mut hi[*axis]);
            lo[*axis] = -lo[*axis]; hi[*axis] = -hi[*axis];
            Some((lo, hi))
        }
        Solid::Section(c, axis, at) => {
            let (lo, mut hi) = solid_bounds(c, static_only)?;
            hi[*axis] = hi[*axis].min(val(at, static_only)?);
            Some((lo, hi))
        }
        Solid::Boolean(op, a, b) => {
            let (alo, ahi) = solid_bounds(a, static_only)?;
            let (blo, bhi) = solid_bounds(b, static_only)?;
            match op.as_str() {
                "اتحاد" => Some(([alo[0].min(blo[0]), alo[1].min(blo[1]), alo[2].min(blo[2])],
                                 [ahi[0].max(bhi[0]), ahi[1].max(bhi[1]), ahi[2].max(bhi[2])])),
                "تقاطع" => Some(([alo[0].max(blo[0]), alo[1].max(blo[1]), alo[2].max(blo[2])],
                                  [ahi[0].min(bhi[0]), ahi[1].min(bhi[1]), ahi[2].min(bhi[2])])),
                _ => Some((alo, ahi)), // طرح: داخل a حتمًا
            }
        }
    }
}
fn aabb_dist(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let d = [(lo[0] - p[0]).max(p[0] - hi[0]),
             (lo[1] - p[1]).max(p[1] - hi[1]),
             (lo[2] - p[2]).max(p[2] - hi[2])];
    let outside = (d[0].max(0.0).powi(2) + d[1].max(0.0).powi(2)
        + d[2].max(0.0).powi(2)).sqrt();
    outside + d[0].max(d[1]).max(d[2]).min(0.0)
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
            (sd_pyramid_exact(p, *n, r.val(), h.val()), base_color)
        }
        Solid::Arrow(a, b) => (sd_arrow_exact(p, *a, *b), base_color),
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
        // تخطي AABB: إن كان صندوق المجسّم أبعد من أفضل مسافة حالية
        // فلن يغيّر النتيجة — توفير كبير في المشاهد متعددة المجسمات
        if let Drawn::Solid(solid, _) = drawn {
            if let Some((lo, hi)) = solid_bounds(solid, false) {
                if aabb_dist(p, lo, hi) >= best.0 { continue; }
            }
        }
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
            Drawn::Inequality { expr, env, color, .. } => {
                // صفيحة منطقة الحل على مستوي ع=0 في مشهد ثلاثي
                let f = eval_at(expr, env, p[0], p[1], 0.0);
                if f.is_nan() { (f64::INFINITY, *color) }
                else {
                    let e = 0.02;
                    let gx = (eval_at(expr, env, p[0] + e, p[1], 0.0) - f) / e;
                    let gy = (eval_at(expr, env, p[0], p[1] + e, 0.0) - f) / e;
                    let d2 = f / (gx * gx + gy * gy).sqrt().max(1e-6);
                    (d2.max(p[2].abs() - 0.02), *color)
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
    // تظليل نقطة سطح: إضاءة + ظل ناعم + انسداد محيطي (AO)
    let shade = |p: [f64; 3], base: Rgb| -> [f64; 3] {
        let e = 0.002;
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
        // ظل ناعم: مسيرة نحو الضوء، القرب من عائق يخفت الضوء تدريجيًا
        let mut shadow = 1.0f64;
        if diffuse > 0.0 {
            let origin = [p[0] + n[0] * 0.03, p[1] + n[1] * 0.03, p[2] + n[2] * 0.03];
            let mut t = 0.05f64;
            for _ in 0..20 {
                let q = [origin[0] + light[0] * t, origin[1] + light[1] * t,
                         origin[2] + light[2] * t];
                let d = scene_sdf(scene, q, include_2d).0;
                if d < 0.002 { shadow = 0.0; break; }
                shadow = shadow.min(10.0 * d / t);
                t += (d * 0.85).clamp(0.02, 0.6);
                if t > 14.0 { break; }
            }
            shadow = shadow.clamp(0.0, 1.0);
        }
        // انسداد محيطي: عينات على اتجاه الناظم
        let mut occ = 0.0f64;
        let mut weight = 1.0f64;
        for i in 1..=4 {
            let hh = 0.04 + 0.11 * i as f64;
            let q = [p[0] + n[0] * hh, p[1] + n[1] * hh, p[2] + n[2] * hh];
            let d = scene_sdf(scene, q, include_2d).0;
            occ += (hh - d).max(0.0) * weight;
            weight *= 0.72;
        }
        let ao = (1.0 - 1.6 * occ).clamp(0.25, 1.0);
        let view = normalize3([eye[0]-p[0], eye[1]-p[1], eye[2]-p[2]]);
        let half = normalize3([light[0]+view[0], light[1]+view[1], light[2]+view[2]]);
        let spec = (n[0]*half[0] + n[1]*half[1] + n[2]*half[2])
            .max(0.0).powf(48.0) * 0.55 * shadow;
        let fres = (1.0 - (n[0]*view[0] + n[1]*view[1] + n[2]*view[2]).max(0.0))
            .powi(3) * 0.18;
        let shade_k = (0.24 + 0.88 * diffuse * shadow) * ao;
        [base[0] as f64 * shade_k + 255.0 * (spec + fres),
         base[1] as f64 * shade_k + 255.0 * (spec + fres),
         base[2] as f64 * shade_k + 255.0 * (spec + fres)]
    };
    // رسم متوازٍ على شرائط صفوف (std فقط) — PNG الاحتياطي لا يجمّد الجهاز
    let render_band = |py0: usize, py1: usize| -> Vec<Rgb> {
        let mut out = Vec::with_capacity((py1 - py0) * w);
        for py in py0..py1 {
        for px in 0..w {
            let u = (2.0 * (px as f64 + 0.5) / w as f64 - 1.0) * aspect * 0.62;
            let v = (1.0 - 2.0 * (py as f64 + 0.5) / h as f64) * 0.62;
            let dir = normalize3([
                fwd[0] + right[0] * u + up[0] * v,
                fwd[1] + right[1] * u + up[1] * v,
                fwd[2] + right[2] * u + up[2] * v,
            ]);
            let t_bg = py as f64 / h as f64;
            let mut col = [
                18.0 + 26.0 * t_bg,
                24.0 + 30.0 * t_bg,
                44.0 + 40.0 * t_bg,
            ];
            let oc = eye;
            let b = oc[0]*dir[0] + oc[1]*dir[1] + oc[2]*dir[2];
            let c0 = oc[0]*oc[0] + oc[1]*oc[1] + oc[2]*oc[2] - 8.5 * 8.5;
            let disc = b * b - c0;
            if disc >= 0.0 {
                let mut t = (-b - disc.sqrt()).max(0.0);
                let mut prev_t = t;
                let mut hit: Option<([f64; 3], Rgb)> = None;
                let (mut min_d, mut min_t, mut min_c) = (f64::INFINITY, t, [200, 200, 200]);
                for _ in 0..160 {
                    let p = [eye[0] + dir[0]*t, eye[1] + dir[1]*t, eye[2] + dir[2]*t];
                    let (d, c) = scene_sdf(scene, p, include_2d);
                    if d < min_d { min_d = d; min_t = t; min_c = c; }
                    let eps = 0.0015 + 0.0004 * t;
                    if d < eps {
                        // بحث ثنائي بين آخر نقطة خارجة ونقطة الاصطدام:
                        // حد حاد مستقر حتى للجدران الرقيقة والأسطح المنحدرة
                        let (mut lo, mut hi) = (prev_t, t);
                        let mut hit_c = c;
                        for _ in 0..6 {
                            let mid = (lo + hi) / 2.0;
                            let q = [eye[0] + dir[0]*mid, eye[1] + dir[1]*mid,
                                     eye[2] + dir[2]*mid];
                            let (md, mc) = scene_sdf(scene, q, include_2d);
                            if md < eps { hi = mid; hit_c = mc; } else { lo = mid; }
                        }
                        t = hi;
                        hit = Some(([eye[0] + dir[0]*t, eye[1] + dir[1]*t,
                                     eye[2] + dir[2]*t], hit_c));
                        break;
                    }
                    prev_t = t;
                    t += (d * 0.85).max(0.003);
                    if t > 40.0 { break; }
                }
                match hit {
                    Some((p, base)) => { col = shade(p, base); }
                    None => {
                        // تنعيم حافة الصورة الظلية: شعاع مرّ بجوار السطح
                        // بأقل من بكسل يمزج لونه مع الخلفية بتغطية جزئية
                        let px_world = min_t * 1.24 / h as f64;
                        if min_d < px_world * 1.4 {
                            let p = [eye[0] + dir[0]*min_t, eye[1] + dir[1]*min_t,
                                     eye[2] + dir[2]*min_t];
                            let cov = (1.0 - (min_d - px_world * 0.4)
                                / (px_world * 1.0)).clamp(0.0, 1.0);
                            let cov = cov * cov * (3.0 - 2.0 * cov);
                            let sc = shade(p, min_c);
                            for k in 0..3 {
                                col[k] = col[k] * (1.0 - cov) + sc[k] * cov;
                            }
                        }
                    }
                }
            }
            out.push(col.map(|v| v.clamp(0.0, 255.0) as u8));
        }
        }
        out
    };
    let bands = if cfg!(target_arch = "wasm32") { 1 } else {
        std::thread::available_parallelism()
            .map(|n| n.get()).unwrap_or(1).clamp(1, 8)
    };
    let rows_per = h.div_ceil(bands).max(1);
    let results: Vec<(usize, Vec<Rgb>)> = if bands == 1 {
        vec![(0, render_band(0, h))]
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..bands).map(|band| {
                let py0 = band * rows_per;
                let py1 = ((band + 1) * rows_per).min(h);
                scope.spawn(move || (py0, render_band(py0, py1)))
            }).collect();
            handles.into_iter().map(|hd| hd.join().unwrap()).collect()
        })
    };
    for (py0, band) in results {
        for (i, px) in band.into_iter().enumerate() {
            let (py, px_x) = (py0 + i / w, i % w);
            cv.px[(oy + py) * cv.w + (ox + px_x)] = px;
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
#[derive(Debug)]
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
        Expr::Rational(n, d) | Expr::Decimal(n, d) =>
            glsl_num(*n as f64 / *d as f64),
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
                Some(Value::Rational(n, d)) | Some(Value::Decimal(n, d)) =>
                    glsl_num(*n as f64 / *d as f64),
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
            Solid::Pyramid(n, r, h) => format!(
                "return {};",
                v4(&format!("sdPyramid(p, {}, {}, {}), {}",
                    r.shader(lang, sliders)?, h.shader(lang, sliders)?,
                    glsl_num(*n as f64), col))),
            Solid::Arrow(a, b) => {
                let (va, vb) = (v3(&format!("{},{},{}",
                        glsl_num(a[0]), glsl_num(a[1]), glsl_num(a[2]))),
                    v3(&format!("{},{},{}",
                        glsl_num(b[0]), glsl_num(b[1]), glsl_num(b[2]))));
                format!("return {};",
                    v4(&format!("sdArrow(p, {}, {}), {}", va, vb, col)))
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
                // تخطي AABB في الشيدر: صندوق أبعد من أفضل مسافة لا يُحسب
                match solid_bounds(solid, true) {
                    Some((lo, hi)) => {
                        let v3 = |v: [f64; 3]| lang.vec(3, &format!("{},{},{}",
                            glsl_num(v[0]), glsl_num(v[1]), glsl_num(v[2])));
                        sdf_terms.push(format!(
                            "if (aabbDist(P, {}, {}) < best.x) {{ \
                             best = nearer(best, {}(P)); }}",
                            v3(lo), v3(hi), f));
                    }
                    None => sdf_terms.push(format!("best = nearer(best, {}(P));", f)),
                }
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
            | Drawn::Inequality { .. } | Drawn::Shape(..) => {
                // جسم دالة المنحنى f(q): صفرها هو المنحنى نفسه،
                // وللأشكال المملوءة/المتباينات سالبها داخل المنطقة
                let filled = matches!(drawn, Drawn::Inequality { .. })
                    || matches!(drawn, Drawn::Shape(
                    Shape2D::Polygon(_, true) | Shape2D::Points(_)
                    | Shape2D::AreaUnder { .. }, _));
                let strict = matches!(drawn,
                    Drawn::Inequality { strict: true, .. });
                let (body, color) = match drawn {
                    Drawn::Inequality { expr, env, color, .. } => (format!(
                        "{d3} P = {p}; return {e};",
                        d3 = lang.decl("vec3", false), p = v3("q, 0.0"),
                        e = expr_shader(expr, env, lang, &scene.sliders)?), *color),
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
                            let bk = if strict { "0.85" } else { "0.55" };
                            curve_lines.push(format!(
                                "{{ float f = {name}(q); \
                                 float a = 1.0 - smoothstep(-fwidth(f), fwidth(f), f); \
                                 col = mix(col, {c}, a * 0.38); \
                                 col = blendCurve(col, f, {c} * {bk}); }}"));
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
                            let bk = if strict { "0.85" } else { "0.55" };
                            curve_lines.push(format!(
                                "{{ let f = {name}(q); \
                                 let g = vec2<f32>({name}(q + vec2<f32>(dq, 0.0)) - f, \
                                                    {name}(q + vec2<f32>(0.0, dq)) - f); \
                                 let fw = length(g); \
                                 let a = 1.0 - smoothstep(-fw, fw, f); \
                                 col = mix(col, {c}, a * 0.38); \
                                 col = blendCurve(col, f, fw, {c} * {bk}); }}"));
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
uniform vec2 uScale;
uniform float uLight;
uniform float uQuality;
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
float aabbDist(vec3 p, vec3 lo, vec3 hi) {{
    vec3 d = max(lo - p, p - hi);
    return length(max(d, vec3(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0);
}}
float sdTriangle(vec3 p, vec3 a, vec3 b, vec3 c) {{
    vec3 ab = b - a; vec3 ac = c - a; vec3 ap = p - a;
    float d1 = dot(ab, ap); float d2 = dot(ac, ap);
    if (d1 <= 0.0 && d2 <= 0.0) return length(ap);
    vec3 bp = p - b;
    float d3 = dot(ab, bp); float d4 = dot(ac, bp);
    if (d3 >= 0.0 && d4 <= d3) return length(bp);
    float vc = d1 * d4 - d3 * d2;
    if (vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0) {{
        return length(ap - ab * (d1 / (d1 - d3)));
    }}
    vec3 cp = p - c;
    float d5 = dot(ab, cp); float d6 = dot(ac, cp);
    if (d6 >= 0.0 && d5 <= d6) return length(cp);
    float vb = d5 * d2 - d1 * d6;
    if (vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0) {{
        return length(ap - ac * (d2 / (d2 - d6)));
    }}
    float va = d3 * d6 - d5 * d4;
    if (va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0) {{
        float w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return length(p - (b + (c - b) * w));
    }}
    float denom = 1.0 / (va + vb + vc);
    return length(ap - ab * (vb * denom) - ac * (vc * denom));
}}
vec3 pyrVertex(float k, float n, float r, float h) {{
    float phi = (2.0 * k + 1.0) * 3.14159265359 / n;
    return vec3(r * sin(phi), r * cos(phi), -h / 2.0);
}}
float sdPyramid(vec3 p, float r, float h, float n) {{
    vec3 apex = vec3(0.0, 0.0, h / 2.0);
    float dist = 1e9;
    bool inside = p.z >= -h / 2.0;
    vec3 pyrCenter = vec3(0.0, 0.0, -h / 6.0);
    for (int k = 0; k < 64; k++) {{
        if (float(k) >= n) break;
        vec3 a = pyrVertex(float(k), n, r, h);
        vec3 b = pyrVertex(mod(float(k) + 1.0, n), n, r, h);
        dist = min(dist, sdTriangle(p, a, b, apex));
        vec3 normal = cross(b - a, apex - a);
        vec3 faceC = (a + b + apex) / 3.0;
        if (dot(faceC - pyrCenter, normal) < 0.0) normal = -normal;
        if (dot(p - a, normal) / max(length(normal), 1e-9) > 0.0) inside = false;
        if (k >= 1 && float(k) < n - 1.0) {{
            dist = min(dist, sdTriangle(p, pyrVertex(0.0, n, r, h), a, b));
        }}
    }}
    return inside ? -dist : dist;
}}
float sdArrow(vec3 p, vec3 a, vec3 b) {{
    vec3 ba = b - a;
    float len = max(length(ba), 1e-9);
    vec3 u = ba / len;
    vec3 pa = p - a;
    float t = clamp(dot(pa, u), 0.0, len * 0.75);
    float shaft = length(pa - u * t) - 0.07;
    vec3 base = a + ba * 0.75;
    vec3 rel = p - base;
    float z = dot(rel, u);
    float radial = length(rel - u * z);
    float headLen = len * 0.25;
    vec2 q = vec2(radial, z);
    float dHead = min(segDist(q, vec2(0.0, 0.0), vec2(0.26, 0.0)),
                      segDist(q, vec2(0.26, 0.0), vec2(0.0, headLen)));
    bool insideHead = z >= 0.0 && z <= headLen
        && radial <= 0.26 * (1.0 - z / headLen);
    return min(shaft, insideHead ? -dHead : dHead);
}}
float niceStep(float raw) {{
    float base = pow(10.0, floor(log(raw) / log(10.0)));
    float m = raw / base;
    return base * (m <= 1.0 ? 1.0 : m <= 2.0 ? 2.0 : m <= 5.0 ? 5.0 : 10.0);
}}
float gridLine(vec2 q, vec2 step, vec2 dq) {{
    vec2 g = abs(fract(q / step - 0.5) - 0.5) / (dq / step);
    return 1.0 - min(min(g.x, g.y), 1.0);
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

float softShadow(vec3 p, vec3 n, vec3 light) {{
    if (uQuality < 0.5) return 1.0;
    vec3 origin = p + n * 0.03;
    float res = 1.0;
    float t = 0.05;
    int steps = uQuality < 1.5 ? 16 : 28;
    for (int i = 0; i < 28; i++) {{
        if (i >= steps) break;
        float d = sceneSDF(origin + light * t).x;
        if (d < 0.002) return 0.0;
        res = min(res, 10.0 * d / t);
        t += clamp(d * 0.85, 0.02, 0.6);
        if (t > 14.0) break;
    }}
    return clamp(res, 0.0, 1.0);
}}
float ambientOcclusion(vec3 p, vec3 n) {{
    if (uQuality < 0.5) return 1.0;
    float occ = 0.0;
    float weight = 1.0;
    for (int i = 1; i <= 5; i++) {{
        float hh = 0.04 + 0.09 * float(i);
        float d = sceneSDF(p + n * hh).x;
        occ += max(hh - d, 0.0) * weight;
        weight *= 0.72;
    }}
    return clamp(1.0 - 1.6 * occ, 0.25, 1.0);
}}
vec3 shade3D(vec3 p, vec3 base, vec3 eye) {{
    vec3 n = sceneNormal(p);
    vec3 light = normalize(vec3(0.6, -0.4, 0.9));
    float diffuse = max(dot(n, light), 0.0);
    float shadow = diffuse > 0.0 ? softShadow(p, n, light) : 1.0;
    float ao = ambientOcclusion(p, n);
    vec3 viewDir = normalize(eye - p);
    vec3 halfv = normalize(light + viewDir);
    float spec = pow(max(dot(n, halfv), 0.0), 48.0) * 0.55 * shadow;
    float fres = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.18;
    float shade = (0.24 + 0.88 * diffuse * shadow) * ao;
    return base * shade + vec3(spec + fres);
}}
vec3 blendCurve(vec3 col, float f, vec3 c) {{
    float px = abs(f) / max(fwidth(f), 1e-9);
    float a = 1.0 - smoothstep(0.9, 1.8, px);
    return mix(col, c, a);
}}
vec3 render2D(vec2 frag, vec2 panelSize) {{
    vec2 q = (frag - panelSize * 0.5) / min(panelSize.x, panelSize.y) * uScale + uPan;
    vec2 dq = uScale / min(panelSize.x, panelSize.y);
    vec3 col = mix(vec3(0.063, 0.078, 0.137), vec3(0.980, 0.980, 0.969), uLight);
    if (uAxes > 0.5) {{
        vec2 major = vec2(niceStep(dq.x * 50.0), niceStep(dq.y * 50.0));
        vec2 minor = major / 5.0;
        vec3 gridCol = mix(vec3(0.16, 0.20, 0.34), vec3(0.882, 0.894, 0.910), uLight);
        col = mix(col, gridCol, gridLine(q, minor, dq) * 0.35);
        col = mix(col, gridCol * 0.82, gridLine(q, major, dq) * 0.85);
        vec2 ax = abs(q) / dq;
        float axis = 1.0 - min(min(ax.x, ax.y), 1.0);
        col = mix(col, mix(vec3(0.75), vec3(0.30), uLight), axis);
        // شرطات تدريج على المحورين عند كل خطوة رئيسية
        float axisX = panelSize.x * 0.5 - uPan.x / dq.x;
        float axisY = panelSize.y * 0.5 - uPan.y / dq.y;
        float tickX = abs(fract(q.x / major.x + 0.5) - 0.5) * major.x / dq.x;
        float tickY = abs(fract(q.y / major.y + 0.5) - 0.5) * major.y / dq.y;
        float ticks = max(
            (1.0 - smoothstep(0.8, 1.8, tickX)) * (1.0 - smoothstep(5.0, 7.0, abs(frag.y - axisY))),
            (1.0 - smoothstep(0.8, 1.8, tickY)) * (1.0 - smoothstep(5.0, 7.0, abs(frag.x - axisX))));
        col = mix(col, mix(vec3(0.75), vec3(0.30), uLight), ticks);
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
        // جودة تدريجية: ٠ سريعة أثناء التفاعل، ١ متوازنة، ٢ فائقة عند السكون
        int maxSteps = uQuality < 0.5 ? 48 : uQuality < 1.5 ? 96 : 160;
        int bisectSteps = uQuality < 0.5 ? 0 : uQuality < 1.5 ? 3 : 6;
        float t = max(-b - sqrt(disc), 0.0);
        float prevT = t;
        vec4 hit = vec4(1e9, vec3(0.8));
        vec3 p = eye;
        bool found = false;
        float minD = 1e9;
        float minT = t;
        vec4 minHit = hit;
        for (int i = 0; i < 160; i++) {{
            if (i >= maxSteps) break;
            p = eye + dir * t;
            hit = sceneSDF(p);
            if (hit.x < minD) {{ minD = hit.x; minT = t; minHit = hit; }}
            float eps = 0.0015 + 0.0004 * t;
            if (hit.x < eps) {{
                float lo = prevT;
                float hi = t;
                for (int j = 0; j < 6; j++) {{
                    if (j >= bisectSteps) break;
                    float mid = (lo + hi) * 0.5;
                    vec4 mh = sceneSDF(eye + dir * mid);
                    if (mh.x < eps) {{ hi = mid; hit = mh; }} else {{ lo = mid; }}
                }}
                t = hi;
                p = eye + dir * t;
                found = true;
                break;
            }}
            prevT = t;
            t += max(hit.x * 0.85, 0.003);
            if (t > 45.0) break;
        }}
        if (found) {{
            col = shade3D(p, hit.yzw, eye);
        }} else {{
            float pxWorld = minT * 1.24 / panelSize.y;
            if (minD < pxWorld * 1.4) {{
                float cov = clamp(1.0 - (minD - pxWorld * 0.4) / pxWorld, 0.0, 1.0);
                cov = cov * cov * (3.0 - 2.0 * cov);
                col = mix(col, shade3D(eye + dir * minT, minHit.yzw, eye), cov);
            }}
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
    pan: vec2<f32>, scale: vec2<f32>, light: f32, quality: f32,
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
fn aabbDist(p: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> f32 {{
    let d = max(lo - p, p - hi);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0);
}}
fn sdTriangle(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {{
    let ab = b - a; let ac = c - a; let ap = p - a;
    let d1 = dot(ab, ap); let d2 = dot(ac, ap);
    if (d1 <= 0.0 && d2 <= 0.0) {{ return length(ap); }}
    let bp = p - b;
    let d3 = dot(ab, bp); let d4 = dot(ac, bp);
    if (d3 >= 0.0 && d4 <= d3) {{ return length(bp); }}
    let vc = d1 * d4 - d3 * d2;
    if (vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0) {{
        return length(ap - ab * (d1 / (d1 - d3)));
    }}
    let cp = p - c;
    let d5 = dot(ab, cp); let d6 = dot(ac, cp);
    if (d6 >= 0.0 && d5 <= d6) {{ return length(cp); }}
    let vb = d5 * d2 - d1 * d6;
    if (vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0) {{
        return length(ap - ac * (d2 / (d2 - d6)));
    }}
    let va = d3 * d6 - d5 * d4;
    if (va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0) {{
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return length(p - (b + (c - b) * w));
    }}
    let denom = 1.0 / (va + vb + vc);
    return length(ap - ab * (vb * denom) - ac * (vc * denom));
}}
fn pyrVertex(k: f32, n: f32, r: f32, h: f32) -> vec3<f32> {{
    let phi = (2.0 * k + 1.0) * 3.14159265359 / n;
    return vec3<f32>(r * sin(phi), r * cos(phi), -h / 2.0);
}}
fn sdPyramid(p: vec3<f32>, r: f32, h: f32, n: f32) -> f32 {{
    let apex = vec3<f32>(0.0, 0.0, h / 2.0);
    var dist = 1e9;
    var inside = p.z >= -h / 2.0;
    let pyrCenter = vec3<f32>(0.0, 0.0, -h / 6.0);
    for (var k = 0; k < 64; k++) {{
        if (f32(k) >= n) {{ break; }}
        let a = pyrVertex(f32(k), n, r, h);
        let b = pyrVertex((f32(k) + 1.0) % n, n, r, h);
        dist = min(dist, sdTriangle(p, a, b, apex));
        var normal = cross(b - a, apex - a);
        let faceC = (a + b + apex) / 3.0;
        if (dot(faceC - pyrCenter, normal) < 0.0) {{ normal = -normal; }}
        if (dot(p - a, normal) / max(length(normal), 1e-9) > 0.0) {{ inside = false; }}
        if (k >= 1 && f32(k) < n - 1.0) {{
            dist = min(dist, sdTriangle(p, pyrVertex(0.0, n, r, h), a, b));
        }}
    }}
    return select(dist, -dist, inside);
}}
fn sdArrow(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {{
    let ba = b - a;
    let len = max(length(ba), 1e-9);
    let u = ba / len;
    let pa = p - a;
    let t = clamp(dot(pa, u), 0.0, len * 0.75);
    let shaft = length(pa - u * t) - 0.07;
    let base = a + ba * 0.75;
    let rel = p - base;
    let z = dot(rel, u);
    let radial = length(rel - u * z);
    let headLen = len * 0.25;
    let q = vec2<f32>(radial, z);
    let dHead = min(segDist(q, vec2<f32>(0.0, 0.0), vec2<f32>(0.26, 0.0)),
                    segDist(q, vec2<f32>(0.26, 0.0), vec2<f32>(0.0, headLen)));
    let insideHead = z >= 0.0 && z <= headLen
        && radial <= 0.26 * (1.0 - z / headLen);
    return min(shaft, select(dHead, -dHead, insideHead));
}}
fn niceStep(raw: f32) -> f32 {{
    let base = pow(10.0, floor(log(raw) / log(10.0)));
    let m = raw / base;
    var mult = 10.0;
    if (m <= 1.0) {{ mult = 1.0; }} else if (m <= 2.0) {{ mult = 2.0; }}
    else if (m <= 5.0) {{ mult = 5.0; }}
    return base * mult;
}}
fn gridLine(q: vec2<f32>, step: vec2<f32>, dq: vec2<f32>) -> f32 {{
    let g = abs(fract(q / step - vec2<f32>(0.5)) - vec2<f32>(0.5)) / (dq / step);
    return 1.0 - min(min(g.x, g.y), 1.0);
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

fn softShadow(p: vec3<f32>, n: vec3<f32>, light: vec3<f32>) -> f32 {{
    if (u.quality < 0.5) {{ return 1.0; }}
    let origin = p + n * 0.03;
    var res = 1.0;
    var t = 0.05;
    var steps = 28;
    if (u.quality < 1.5) {{ steps = 16; }}
    for (var i = 0; i < 28; i++) {{
        if (i >= steps) {{ break; }}
        let d = sceneSDF(origin + light * t).x;
        if (d < 0.002) {{ return 0.0; }}
        res = min(res, 10.0 * d / t);
        t += clamp(d * 0.85, 0.02, 0.6);
        if (t > 14.0) {{ break; }}
    }}
    return clamp(res, 0.0, 1.0);
}}
fn ambientOcclusion(p: vec3<f32>, n: vec3<f32>) -> f32 {{
    if (u.quality < 0.5) {{ return 1.0; }}
    var occ = 0.0;
    var weight = 1.0;
    for (var i = 1; i <= 5; i++) {{
        let hh = 0.04 + 0.09 * f32(i);
        let d = sceneSDF(p + n * hh).x;
        occ += max(hh - d, 0.0) * weight;
        weight *= 0.72;
    }}
    return clamp(1.0 - 1.6 * occ, 0.25, 1.0);
}}
fn shade3D(p: vec3<f32>, base: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {{
    let n = sceneNormal(p);
    let light = normalize(vec3<f32>(0.6, -0.4, 0.9));
    let diffuse = max(dot(n, light), 0.0);
    var shadow = 1.0;
    if (diffuse > 0.0) {{ shadow = softShadow(p, n, light); }}
    let ao = ambientOcclusion(p, n);
    let viewDir = normalize(eye - p);
    let halfv = normalize(light + viewDir);
    let spec = pow(max(dot(n, halfv), 0.0), 48.0) * 0.55 * shadow;
    let fres = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.18;
    let shade = (0.24 + 0.88 * diffuse * shadow) * ao;
    return base * shade + vec3<f32>(spec + fres);
}}
fn blendCurve(col: vec3<f32>, f: f32, fw: f32, c: vec3<f32>) -> vec3<f32> {{
    let px = abs(f) / max(fw, 1e-9);
    let a = 1.0 - smoothstep(0.9, 1.8, px);
    return mix(col, c, a);
}}
fn render2D(frag: vec2<f32>, panelSize: vec2<f32>) -> vec3<f32> {{
    let q = (frag - panelSize * 0.5) / min(panelSize.x, panelSize.y) * u.scale + u.pan;
    let dq = u.scale / min(panelSize.x, panelSize.y);
    var col = mix(vec3<f32>(0.063, 0.078, 0.137), vec3<f32>(0.980, 0.980, 0.969), u.light);
    if (u.axes > 0.5) {{
        let major = vec2<f32>(niceStep(dq.x * 50.0), niceStep(dq.y * 50.0));
        let minor = major / 5.0;
        let gridCol = mix(vec3<f32>(0.16, 0.20, 0.34), vec3<f32>(0.882, 0.894, 0.910), u.light);
        col = mix(col, gridCol, gridLine(q, minor, dq) * 0.35);
        col = mix(col, gridCol * 0.82, gridLine(q, major, dq) * 0.85);
        let ax = abs(q) / dq;
        let axis = 1.0 - min(min(ax.x, ax.y), 1.0);
        col = mix(col, mix(vec3<f32>(0.75), vec3<f32>(0.30), u.light), axis);
        let axisX = panelSize.x * 0.5 - u.pan.x / dq.x;
        let axisY = panelSize.y * 0.5 - u.pan.y / dq.y;
        let tickX = abs(fract(q.x / major.x + 0.5) - 0.5) * major.x / dq.x;
        let tickY = abs(fract(q.y / major.y + 0.5) - 0.5) * major.y / dq.y;
        let ticks = max(
            (1.0 - smoothstep(0.8, 1.8, tickX)) * (1.0 - smoothstep(5.0, 7.0, abs(frag.y - axisY))),
            (1.0 - smoothstep(0.8, 1.8, tickY)) * (1.0 - smoothstep(5.0, 7.0, abs(frag.x - axisX))));
        col = mix(col, mix(vec3<f32>(0.75), vec3<f32>(0.30), u.light), ticks);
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
        var maxSteps = 160;
        var bisectSteps = 6;
        if (u.quality < 0.5) {{ maxSteps = 48; bisectSteps = 0; }}
        else if (u.quality < 1.5) {{ maxSteps = 96; bisectSteps = 3; }}
        var t = max(-b - sqrt(disc), 0.0);
        var prevT = t;
        var hit = vec4<f32>(1e9, vec3<f32>(0.8));
        var p = eye;
        var found = false;
        var minD = 1e9;
        var minT = t;
        var minHit = hit;
        for (var i = 0; i < 160; i++) {{
            if (i >= maxSteps) {{ break; }}
            p = eye + dir * t;
            hit = sceneSDF(p);
            if (hit.x < minD) {{ minD = hit.x; minT = t; minHit = hit; }}
            let eps = 0.0015 + 0.0004 * t;
            if (hit.x < eps) {{
                var lo = prevT;
                var hi = t;
                for (var j = 0; j < 6; j++) {{
                    if (j >= bisectSteps) {{ break; }}
                    let mid = (lo + hi) * 0.5;
                    let mh = sceneSDF(eye + dir * mid);
                    if (mh.x < eps) {{ hi = mid; hit = mh; }} else {{ lo = mid; }}
                }}
                t = hi;
                p = eye + dir * t;
                found = true;
                break;
            }}
            prevT = t;
            t += max(hit.x * 0.85, 0.003);
            if (t > 45.0) {{ break; }}
        }}
        if (found) {{
            col = shade3D(p, hit.yzw, eye);
        }} else {{
            let pxWorld = minT * 1.24 / panelSize.y;
            if (minD < pxWorld * 1.4) {{
                var cov = clamp(1.0 - (minD - pxWorld * 0.4) / pxWorld, 0.0, 1.0);
                cov = cov * cov * (3.0 - 2.0 * cov);
                col = mix(col, shade3D(eye + dir * minT, minHit.yzw, eye), cov);
            }}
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
                // تخطي AABB: صندوق أبعد من أفضل مسافة لا يحتاج حسابًا كاملًا
                if let Some((lo, hi)) = solid_bounds(solid, true) {
                    if aabb_dist(p, lo, hi) >= d { continue; }
                }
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
fn marching_tetrahedra(scene: &Scene, lo: [f64; 3], hi: [f64; 3],
                       target_cell: f64, max_cells: usize) -> Vec<Tri> {
    let span = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let max_span = span[0].max(span[1]).max(span[2]).max(1e-9);
    // دقة الشبكة من حجم الخلية المستهدف (وحدة النموذج ≈ مم في المقطّع)
    // بسقف خلايا يحمي ذاكرة الموبايل في الوضع الهندسي الدقيق
    let along = (max_span / target_cell).ceil() as usize;
    let along = along.clamp(40, max_cells);
    let cells: [usize; 3] = [0, 1, 2].map(|a|
        ((along as f64 * span[a] / max_span).round() as usize).clamp(8, along));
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
        // إزاحة ضئيلة: رأس شبكة على السطح تمامًا لا يولّد مثلثات منحلة
        field[(k * ny + j) * nx + i] = scene_field_3d(scene, pos(i, j, k)) + 1e-7;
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
    // إسقاط نيوتن: كل رأس على السطح الحقيقي f(p)=0 بدل تقريب الحافة الخطي
    // p ← p − f(p)·∇f/|∇f|² (٣ خطوات، بقصّ طول الخطوة بحجم الخلية)
    // الرؤوس المشتركة تتحرك بنفس الحساب الحتمي فتبقى الشبكة مغلقة مانعة للتسرب
    let cell = step[0].min(step[1]).min(step[2]);
    let eps = cell * 0.25;
    for t in tris.iter_mut() {
        for v in t.iter_mut() {
            for _ in 0..3 {
                let f = scene_field_3d(scene, *v);
                if !f.is_finite() || f.abs() < 1e-9 { break; }
                let mut grad = [0.0; 3];
                for a in 0..3 {
                    let (mut plus, mut minus) = (*v, *v);
                    plus[a] += eps; minus[a] -= eps;
                    grad[a] = (scene_field_3d(scene, plus)
                        - scene_field_3d(scene, minus)) / (2.0 * eps);
                }
                let g2 = grad[0] * grad[0] + grad[1] * grad[1] + grad[2] * grad[2];
                if g2 < 1e-12 { break; }
                let mut delta = [f * grad[0] / g2, f * grad[1] / g2, f * grad[2] / g2];
                let dl = (delta[0] * delta[0] + delta[1] * delta[1]
                    + delta[2] * delta[2]).sqrt();
                if dl > cell {
                    for d in delta.iter_mut() { *d *= cell / dl; }
                }
                for a in 0..3 { v[a] -= delta[a]; }
            }
        }
    }
    // حذف المثلثات المنحلة صفرية المساحة بعد الإسقاط
    tris.retain(|t| {
        let n = tri_normal(t);
        n.iter().all(|v| v.is_finite())
            && (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]) > 0.5
    });
    tris
}

/// سطح ع = د(س، ص) كشبكة مثلثات (ورقة سطحية) لتصدير STL
fn surface_triangles(expr: &Expr, env: &HashMap<String, Value>,
                     precise: bool) -> Vec<Tri> {
    let (range, n) = (6.0f64, if precise { 160usize } else { 80usize });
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
    scene_stl_bytes_quality(scene, true)
}

/// جودتا STL: سريعة (خلية ٠٫٢) وهندسية دقيقة (خلية ٠٫٠٥ بسقف خلايا
/// يحمي الذاكرة) — وحدة النموذج نفسها، والمقطّعات تقرؤها ملليمترًا عادة.
fn scene_stl_bytes_quality(scene: &Scene, precise: bool) -> Result<Vec<u8>, String> {
    if !scene_has_3d_solid(scene) {
        return Err("لا مجسّم ثلاثي الأبعاد في المشهد لتصديره STL؛ \
                    ارسم كرة أو مكعبًا أو سطحًا أولًا".into());
    }
    let mut tris: Vec<Tri> = Vec::new();
    if let Some((lo, hi)) = scene_bounds_3d(scene) {
        let (target, cap) = if precise { (0.05, 128) } else { (0.2, 72) };
        tris.extend(marching_tetrahedra(scene, lo, hi, target, cap));
    }
    for drawn in &scene.drawn {
        if let Drawn::Surface { expr, env, .. } = drawn {
            tris.extend(surface_triangles(expr, env, precise));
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

/// تصدير الرسوم ثنائية الأبعاد إلى SVG: حدود تلقائية، شبكة صغرى/كبرى،
/// شرطات وأرقام عربية وصفر، عينات متكيفة مع الانحناء وقطع عند خطوط
/// التقارب، تظليل شفاف بحدود داكنة — قابل للطباعة في أوراق الامتحانات.
fn scene_svg(scene: &Scene) -> Result<String, String> {
    let has2d = scene.drawn.iter().any(|d| !drawn_is_3d(d));
    if !has2d {
        return Err("لا رسم ثنائي الأبعاد في المشهد لتصديره SVG؛ \
                    ارسم منحنى ص = ... أو شكلًا هندسيًا أولًا".into());
    }
    let size = 800.0f64;
    let (cx, cy, range) = scene_bounds_2d(scene);
    let scale = size / (2.0 * range);
    let to_xy = |s: f64, p: f64| -> (f64, f64) {
        (size / 2.0 + (s - cx) * scale, size / 2.0 - (p - cy) * scale)
    };
    let dark = |c: Rgb| svg_color([(c[0] as f64 * 0.55) as u8,
                                    (c[1] as f64 * 0.55) as u8,
                                    (c[2] as f64 * 0.55) as u8]);
    let mut svg = String::new();
    svg.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{0}\" \
         viewBox=\"0 0 {0} {0}\" dir=\"rtl\">\n<title>رسم تبيان</title>\n\
         <desc>رسم رياضي ثنائي الأبعاد من لغة تبيان العربية (.tbn)</desc>\n\
         <defs><marker id=\"arrow\" markerWidth=\"9\" markerHeight=\"9\" refX=\"7\" \
         refY=\"4.5\" orient=\"auto\"><path d=\"M0 0L9 4.5L0 9Z\" \
         fill=\"#444444\"/></marker></defs>\n\
         <rect width=\"{0}\" height=\"{0}\" fill=\"#ffffff\"/>\n", size as i32));
    // شبكة صغرى/كبرى متكيفة مع المقياس + شرطات + أرقام + صفر
    let dq = 2.0 * range / size;
    let major = nice_step(dq * 50.0);
    let minor = major / 5.0;
    let (x_lo, x_hi) = (cx - range, cx + range);
    let (y_lo, y_hi) = (cy - range, cy + range);
    let mut gx = (x_lo / minor).ceil() * minor;
    while gx <= x_hi {
        let (x, _) = to_xy(gx, 0.0);
        let is_major = (gx / major).fract().abs() < 1e-6
            || ((gx / major).fract() - 1.0).abs() < 1e-6;
        svg.push_str(&format!(
            "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{size:.0}\" \
             stroke=\"{}\" stroke-width=\"{}\"/>\n",
            if is_major { "#c9ced6" } else { "#e8eaee" },
            if is_major { 1.1 } else { 0.7 }));
        gx += minor;
    }
    let mut gy = (y_lo / minor).ceil() * minor;
    while gy <= y_hi {
        let (_, y) = to_xy(0.0, gy);
        let is_major = (gy / major).fract().abs() < 1e-6
            || ((gy / major).fract() - 1.0).abs() < 1e-6;
        svg.push_str(&format!(
            "<line x1=\"0\" y1=\"{y:.1}\" x2=\"{size:.0}\" y2=\"{y:.1}\" \
             stroke=\"{}\" stroke-width=\"{}\"/>\n",
            if is_major { "#c9ced6" } else { "#e8eaee" },
            if is_major { 1.1 } else { 0.7 }));
        gy += minor;
    }
    // المحوران بأسهم
    let (axis_x, axis_y) = to_xy(0.0, 0.0);
    if axis_y >= 0.0 && axis_y <= size {
        svg.push_str(&format!(
            "<line x1=\"0\" y1=\"{axis_y:.1}\" x2=\"{:.0}\" y2=\"{axis_y:.1}\" \
             stroke=\"#444444\" stroke-width=\"1.8\" marker-end=\"url(#arrow)\"/>\n",
            size - 4.0));
    }
    if axis_x >= 0.0 && axis_x <= size {
        svg.push_str(&format!(
            "<line x1=\"{axis_x:.1}\" y1=\"{size:.0}\" x2=\"{axis_x:.1}\" y2=\"4\" \
             stroke=\"#444444\" stroke-width=\"1.8\" marker-end=\"url(#arrow)\"/>\n"));
    }
    // شرطات وأرقام عند كل خطوة كبرى
    let label = |v: f64| -> String {
        let raw = if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) }
            else { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string() };
        // شرطة عادية لا U+2212: الأخيرة غير موجودة في خطوط عربية كثيرة
        // فتظهر من خط بديل منخفضة عن منتصف الرقم
        if scene.axis_eastern { localize_digits(&raw, true) } else { raw }
    };
    let mut tx = (x_lo / major).ceil() * major;
    while tx <= x_hi {
        let (x, _) = to_xy(tx, 0.0);
        if tx.abs() > 1e-9 && axis_y >= 0.0 && axis_y <= size {
            svg.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"{:.1}\" x2=\"{x:.1}\" y2=\"{:.1}\" \
                 stroke=\"#444444\" stroke-width=\"1.6\"/>\n\
                 <text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"12.5\" fill=\"#333333\" \
                 text-anchor=\"middle\">{}</text>\n",
                axis_y - 6.0, axis_y + 6.0, axis_y + 21.0, label(tx)));
        }
        tx += major;
    }
    let mut ty = (y_lo / major).ceil() * major;
    while ty <= y_hi {
        let (_, y) = to_xy(0.0, ty);
        if ty.abs() > 1e-9 && axis_x >= 0.0 && axis_x <= size {
            svg.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" \
                 stroke=\"#444444\" stroke-width=\"1.6\"/>\n\
                 <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"12.5\" fill=\"#333333\" \
                 text-anchor=\"start\">{}</text>\n",
                axis_x - 6.0, axis_x + 6.0, axis_x + 11.0, y + 4.0, label(ty)));
        }
        ty += major;
    }
    if axis_x >= 0.0 && axis_x <= size && axis_y >= 0.0 && axis_y <= size {
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"12.5\" fill=\"#333333\" \
             text-anchor=\"middle\">٠</text>\n",
            axis_x - 11.0, axis_y + 20.0));
    }
    svg.push_str(&format!(
        "<text x=\"{:.0}\" y=\"{:.1}\" font-size=\"16\" font-weight=\"bold\" \
         fill=\"#222222\">س</text>\n\
         <text x=\"{:.1}\" y=\"26\" font-size=\"16\" font-weight=\"bold\" \
         fill=\"#222222\">ص</text>\n",
        size - 28.0, (axis_y - 12.0).clamp(24.0, size - 8.0),
        (axis_x + 12.0).clamp(8.0, size - 28.0)));
    let polyline = |pts: &[(f64, f64)], color: Rgb| -> String {
        if pts.len() < 2 { return String::new(); }
        let points: Vec<String> = pts.iter()
            .map(|(x, y)| format!("{:.2},{:.2}", x, y)).collect();
        format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" \
                 stroke-width=\"2.5\" stroke-linejoin=\"round\" \
                 stroke-linecap=\"round\"/>\n",
                points.join(" "), svg_color(color))
    };
    let tol = 0.35 / scale;
    for drawn in &scene.drawn {
        match drawn {
            Drawn::Curve2D { expr, env, color } => {
                let f = |x: f64| Some((x, eval_at(expr, env, x, 0.0, 0.0)));
                for seg in adaptive_segments(&f, x_lo, x_hi, tol, range * 0.9) {
                    let pts: Vec<(f64, f64)> = seg.iter()
                        .filter(|(_, y)| y.is_finite() && (*y - cy).abs() <= range * 1.02)
                        .map(|(x, y)| to_xy(*x, *y)).collect();
                    svg.push_str(&polyline(&pts, *color));
                }
            }
            Drawn::Polar { expr, env, color } => {
                let f = |th: f64| {
                    let r = eval_at(expr, env, th, 0.0, 0.0);
                    Some((r * th.cos(), r * th.sin()))
                };
                for seg in adaptive_segments(&f, 0.0, 2.0 * std::f64::consts::PI,
                                             tol, range * 0.9) {
                    let pts: Vec<(f64, f64)> = seg.iter()
                        .filter(|(x, y)| x.is_finite() && y.is_finite()
                            && x.abs() <= range * 1.5 && y.abs() <= range * 1.5)
                        .map(|(x, y)| to_xy(*x, *y)).collect();
                    svg.push_str(&polyline(&pts, *color));
                }
            }
            Drawn::Implicit2D { expr, env, color } => {
                let segs = marching_squares(expr, env, (cx, cy), range, 320);
                let mut d = String::new();
                for (a, b) in segs {
                    let (x0, y0) = to_xy(a.0, a.1);
                    let (x1, y1) = to_xy(b.0, b.1);
                    d.push_str(&format!("M{x0:.2} {y0:.2}L{x1:.2} {y1:.2}"));
                }
                svg.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" \
                     stroke-width=\"2.5\" stroke-linecap=\"round\"/>\n",
                    d, svg_color(*color)));
            }
            Drawn::Inequality { expr, env, color, strict } => {
                // تظليل بخلايا مدمجة الصفوف + حد (متقطع للصارمة)
                let col = svg_color(*color);
                let cells = 200usize;
                let cell = size / cells as f64;
                for j in 0..cells {
                    let y = cy + range - (j as f64 + 0.5) * 2.0 * range
                        / cells as f64;
                    let mut run_start: Option<usize> = None;
                    for i in 0..=cells {
                        let inside = i < cells && {
                            let x = cx - range + (i as f64 + 0.5)
                                * 2.0 * range / cells as f64;
                            let v = eval_at(expr, env, x, y, 0.0);
                            v.is_finite() && (v < 0.0 || (v == 0.0 && !strict))
                        };
                        if inside && run_start.is_none() { run_start = Some(i); }
                        if !inside {
                            if let Some(a) = run_start.take() {
                                svg.push_str(&format!(
                                    "<rect x=\"{:.1}\" y=\"{:.1}\" \
                                     width=\"{:.1}\" height=\"{:.1}\" \
                                     fill=\"{col}\" fill-opacity=\"0.32\"/>\n",
                                    a as f64 * cell, j as f64 * cell,
                                    (i - a) as f64 * cell, cell));
                            }
                        }
                    }
                }
                let segs = marching_squares(expr, env, (cx, cy), range, 320);
                let mut d = String::new();
                for (a, b) in segs {
                    let (x0, y0) = to_xy(a.0, a.1);
                    let (x1, y1) = to_xy(b.0, b.1);
                    d.push_str(&format!("M{x0:.2} {y0:.2}L{x1:.2} {y1:.2}"));
                }
                svg.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" \
                     stroke-width=\"2.5\" stroke-linecap=\"round\"{}/>\n",
                    d, dark(*color),
                    if *strict { " stroke-dasharray=\"7 6\"" } else { "" }));
            }
            Drawn::Shape(shape, color) => {
                let col = svg_color(*color);
                let dcol = dark(*color);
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
                            format!("{:.2},{:.2}", x, y)
                        }).collect();
                        svg.push_str(&format!(
                            "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"{}\" \
                             stroke=\"{}\" stroke-width=\"2.5\" \
                             stroke-linejoin=\"round\"/>\n",
                            points.join(" "),
                            if *filled { col.as_str() } else { "none" },
                            if *filled { "0.35" } else { "0" },
                            if *filled { dcol.as_str() } else { col.as_str() }));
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
                                if !fx.is_finite() { continue; }
                                let (px, py) = to_xy(x0, fx.max(0.0));
                                let (_, py2) = to_xy(x0, fx.min(0.0));
                                svg.push_str(&format!(
                                    "<rect x=\"{px:.1}\" y=\"{py:.1}\" \
                                     width=\"{:.1}\" height=\"{:.1}\" fill=\"{col}\" \
                                     fill-opacity=\"0.35\" stroke=\"{dcol}\" \
                                     stroke-width=\"1.2\"/>\n",
                                    w * scale, (py2 - py).abs()));
                            }
                        } else {
                            let f = |x: f64| Some((x, eval_at(expr, env, x, 0.0, 0.0)));
                            let mut pts: Vec<(f64, f64)> = Vec::new();
                            for seg in adaptive_segments(&f, *a, *b, tol, range * 0.9) {
                                pts.extend(seg.iter()
                                    .filter(|(_, y)| y.is_finite())
                                    .map(|(x, y)| to_xy(*x, *y)));
                            }
                            if pts.len() >= 2 {
                                let (xa, ya) = to_xy(*a, 0.0);
                                let (xb, _) = to_xy(*b, 0.0);
                                let mut d = format!("M{xa:.2} {ya:.2}");
                                for (x, y) in &pts {
                                    d.push_str(&format!("L{x:.2} {y:.2}"));
                                }
                                d.push_str(&format!("L{xb:.2} {ya:.2}Z"));
                                svg.push_str(&format!(
                                    "<path d=\"{d}\" fill=\"{col}\" \
                                     fill-opacity=\"0.38\" stroke=\"{dcol}\" \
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
    let mut parser = Parser { toks, pos: 0, depth: 0 };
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
    if let Some(a) = overrides.get("@axisdigits") {
        interp.scene.axis_eastern = *a > 0.5;
    }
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
        assert!(matches!(toks[0].tok, Tok::Rat(2, 1)));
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
        assert_eq!(it.output, vec!["1/4", "2"]); // كسر دقيق لا 0.25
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
        assert!(!sh.contains("centroid")); // كلمة محجوزة في GLSL ES 3.00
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
        assert!(!sh.contains("centroid"));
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
    fn axis_numbers_eastern_by_default_like_geogebra() {
        // خاصية أرقام المحاور: مشرقية افتراضيًا في SVG وPNG، وغربية عند الطلب
        let it = eval_src("ارسم ص = س²\n");
        assert!(it.scene.axis_eastern);
        let svg = scene_svg(&it.scene).unwrap();
        assert!(svg.contains(">٥<") && svg.contains(">٠<") || svg.contains('٥'));
        let mut ov = HashMap::new();
        ov.insert("@axisdigits".to_string(), 0.0);
        let it = run_source_params("ارسم ص = س²\n", &ov).unwrap();
        assert!(!it.scene.axis_eastern);
        let svg = scene_svg(&it.scene).unwrap();
        assert!(svg.contains(">5<") && !svg.contains('٥'));
        // في الكود: «الأرقام غربية» تقلب المحاور أيضًا
        let it = eval_src("الأرقام غربية\nارسم ص = س²\n");
        assert!(!it.scene.axis_eastern);
        // PNG: أشكال مشرقية تختلف بكسلاتها عن الغربية
        let east = render_scene(&eval_src("ارسم ص = س²\n").scene).px;
        let west = render_scene(&it.scene).px;
        assert_ne!(east, west);
        // السالب يقابل منتصف الرقم: مركز مخططه = نصف ارتفاع الرقم المشرقي
        // (كان منخفضًا عند خط الأساس لأن U+2212 غير موجود في الخط)
        let bbox = |ch: char| {
            let g = AXIS_FONT.iter().find(|g| g.0 == ch).unwrap();
            let ys: Vec<i16> = g.2.iter().flat_map(|c| c.iter().map(|p| p.1)).collect();
            (*ys.iter().min().unwrap(), *ys.iter().max().unwrap())
        };
        let (d_lo, d_hi) = bbox('١');
        for sign in ['−', '-'] {
            let (s_lo, s_hi) = bbox(sign);
            assert_eq!((s_lo + s_hi) / 2, (d_lo + d_hi) / 2,
                       "مركز السالب لا يقابل منتصف الرقم");
        }
        // مقياس مستقل لكل محور في الشيدرين (سحب المحور كـGeoGebra)
        let gl = scene_glsl(&eval_src("ارسم ص = س²\n").scene).unwrap();
        let wg = scene_wgsl(&eval_src("ارسم ص = س²\n").scene).unwrap();
        assert!(gl.contains("uniform vec2 uScale;"));
        assert!(wg.contains("scale: vec2<f32>"));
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

    #[test]
    fn graphics_quality_upgrade() {
        // ألوان افتراضية متباينة متتالية
        let it = eval_src("ارسم ص = س\nارسم ص = -س\nارسم ص = س²\n");
        let colors: Vec<Rgb> = it.scene.drawn.iter().map(|d| match d {
            Drawn::Curve2D { color, .. } => *color,
            _ => [0, 0, 0],
        }).collect();
        assert!(colors[0] != colors[1] && colors[1] != colors[2]
            && colors[0] != colors[2], "ألوان متباينة: {:?}", colors);
        // قطع عند خط التقارب: ١/س فرعان لا يصلهما خط
        let f = |x: f64| Some((x, 1.0 / x));
        let segs = adaptive_segments(&f, -6.5, 6.5, 0.01, 5.0);
        assert!(segs.len() >= 2, "فرعا ١/س منفصلان: {}", segs.len());
        for seg in &segs {
            assert!(seg.iter().all(|(x, _)| *x > 0.0)
                || seg.iter().all(|(x, _)| *x < 0.0), "لا عبور لخط التقارب");
        }
        // حدود تلقائية تتبع العنصر البعيد
        let it = eval_src("ارسم (س - ١٠)² + ص² = ٤\n");
        let (cx, _cy, range) = scene_bounds_2d(&it.scene);
        assert!(cx > 5.0 && range > 2.0, "auto-fit: cx={} range={}", cx, range);
        // هرم وسهم دقيقان برمجيًا
        let pyr = Solid::Pyramid(4, Dyn::Const(2.0), Dyn::Const(3.0));
        assert!(sdf_solid(&pyr, [0.0, 0.0, 0.0], [0, 0, 0]).0 < 0.0, "داخل الهرم");
        assert!(sdf_solid(&pyr, [0.0, 0.0, 2.5], [0, 0, 0]).0 > 0.9, "فوق القمة");
        assert!(sdf_solid(&pyr, [0.0, 0.0, -1.5], [0, 0, 0]).0.abs() < 1e-9,
            "مركز القاعدة على السطح");
        let arrow = Solid::Arrow([0.0, 0.0, 0.0], [0.0, 0.0, 4.0]);
        assert!(sdf_solid(&arrow, [0.0, 0.0, 1.0], [0, 0, 0]).0 < 0.0, "عمود السهم");
        assert!(sdf_solid(&arrow, [0.0, 0.0, 3.9], [0, 0, 0]).0 < 0.0, "رأس السهم");
        assert!(sdf_solid(&arrow, [1.0, 0.0, 3.5], [0, 0, 0]).0 > 0.5, "بجوار الرأس");
        // الشيدران: جودة تدريجية + بحث ثنائي + ظل/AO + شبكة متكيفة + AABB
        let it = eval_src("د(س) = س²\nارسم ص = س²\n\
            ارسم مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢)\n\
            ارسم هرم(٤، ٢، ٣)\nارسم سهم((٠، ٠، ٠)، (٢، ٢، ٢))\n");
        for lang in [ShaderLang::Glsl, ShaderLang::Wgsl] {
            let sh = scene_shader(&it.scene, lang).unwrap();
            for needle in ["softShadow", "ambientOcclusion", "niceStep",
                           "gridLine", "aabbDist", "sdPyramid", "sdArrow",
                           "bisectSteps", "0.38"] {
                assert!(sh.contains(needle), "الشيدر يحوي {} ({:?})", needle, lang);
            }
            assert!(sh.contains("uQuality") || sh.contains("u.quality"),
                "uniform الجودة ({:?})", lang);
        }
        // STL: دقيق أكثر مثلثات، مغلق مانع للتسرب، رؤوس على السطح
        let it = eval_src("ارسم كرة(٢)\n");
        let fast = scene_stl_bytes_quality(&it.scene, false).unwrap();
        let precise = scene_stl_bytes_quality(&it.scene, true).unwrap();
        let tri_count = |b: &[u8]| u32::from_le_bytes(b[80..84].try_into().unwrap());
        assert!(tri_count(&precise) > tri_count(&fast),
            "الدقيق أكثر مثلثات: {} > {}", tri_count(&precise), tri_count(&fast));
        let mut edges: HashMap<(u32, u32, u32, u32, u32, u32), usize> = HashMap::new();
        let mut max_field = 0.0f64;
        for i in 0..tri_count(&precise) as usize {
            let base = 84 + i * 50 + 12;
            let mut verts = [[0f32; 3]; 3];
            for v in 0..3 { for a in 0..3 {
                let o = base + (v * 3 + a) * 4;
                verts[v][a] = f32::from_le_bytes(precise[o..o + 4].try_into().unwrap());
            }}
            for v in &verts {
                let f = scene_field_3d(&it.scene,
                    [v[0] as f64, v[1] as f64, v[2] as f64]).abs();
                max_field = max_field.max(f);
            }
            for e in 0..3 {
                let (a, b) = (verts[e], verts[(e + 1) % 3]);
                let ka = (a[0].to_bits(), a[1].to_bits(), a[2].to_bits());
                let kb = (b[0].to_bits(), b[1].to_bits(), b[2].to_bits());
                let key = if ka < kb {
                    (ka.0, ka.1, ka.2, kb.0, kb.1, kb.2)
                } else { (kb.0, kb.1, kb.2, ka.0, ka.1, ka.2) };
                *edges.entry(key).or_insert(0) += 1;
            }
        }
        let mut hist: HashMap<usize, usize> = HashMap::new();
        for c in edges.values() { *hist.entry(*c).or_insert(0) += 1; }
        assert!(edges.values().all(|c| *c == 2),
            "كل حافة مشتركة بين مثلثين (manifold مغلق): {:?}", hist);
        assert!(max_field < 0.02, "رؤوس نيوتن على السطح: {}", max_field);
        // SVG: صفر وشبكة وشفافية وأسهم وعينات متكيفة كثيفة
        let it = eval_src("د(س) = س²\nارسم ص = جا(٥س)\n\
            ارسم مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢)\n");
        let svg = scene_svg(&it.scene).unwrap();
        assert!(svg.contains(">٠<"), "صفر عند الأصل");
        assert!(svg.contains("fill-opacity=\"0.38\""), "تظليل ٠٫٣٨");
        assert!(svg.contains("marker-end"), "أسهم المحاور");
        assert!(svg.contains("#e8eaee"), "شبكة صغرى");
        let pts = svg.matches(',').count();
        assert!(pts > 200, "عينات متكيفة كثيفة: {}", pts);
        // تكامل ومشتقة بقيم معلومة
        let it = eval_src("د(س) = س³\nاطبع ميل_المماس(د، عند: ٢)\n\
            هـ(س) = س²\nاطبع تكامل_محدد(هـ، من: ٠، إلى: ٢)\n");
        let slope: f64 = it.output[0].parse().unwrap();
        let area: f64 = it.output[1].parse().unwrap();
        assert!((slope - 12.0).abs() < 1e-6, "مشتقة س³ عند ٢: {}", slope);
        assert!((area - 8.0 / 3.0).abs() < 1e-3, "تكامل س²: {}", area);
        // AA في PNG: بكسلات وسيطة على حافة المنحنى
        let it = eval_src("ارسم ص = س بلون أحمر\n");
        let mut cv = Canvas::new(400, 400, [255, 255, 255]);
        render_2d(&mut cv, &it.scene, 0, 0, 400, 400);
        let mid = cv.px.iter().filter(|px|
            px[0] > 80 && px[0] as i32 - px[1] as i32 > 30
            && **px != [220, 50, 47])
            .count();
        assert!(mid > 20, "بكسلات AA وسيطة: {}", mid);
    }

    #[test]
    fn hardening_regressions() {
        // حدود ذاكرة: رفض فوري برسالة عربية قبل أي تخصيص
        for src in [
            "د(س) = س²\nارسم مساحة_تحت_المنحنى(د، من: ٠، إلى: ٢).مستطيلات(٢٠٠٠٠٠٠)\n",
            "ارسم مضلع_منتظم(١٠٠٠٠٠٠٠٠، ٥)\n",
            "اطبع عاملي(١٠٠٠)\n",
            "اطبع وسيط([١ ÷ ٠، ٢])\n",
        ] {
            let err = run_source(src).err()
                .unwrap_or_else(|| panic!("يجب أن يُرفض: {}", src));
            assert!(err.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c)),
                "رسالة عربية: {}", err);
        }
        assert!(checked_count(1e18, 3, 10_000, "مضلع_منتظم").is_err());
        assert!(checked_count(f64::NAN, 1, 10, "س").is_err());
        assert!(checked_count(f64::INFINITY, 1, 10, "س").is_err());
        assert_eq!(checked_count(8.0, 1, 2_000, "مستطيلات").unwrap(), 8);
        // وسيط سليم لا يزال يعمل، وعاملي صغير يعمل
        let it = eval_src("اطبع وسيط([٣، ١، ٢])\nاطبع عاملي(٥)\n");
        assert_eq!(it.output, vec!["2".to_string(), "120".to_string()]);
        // قصّ اللوحة: دائرة وخط عملاقان ينتهيان فورًا
        let t0 = std::time::Instant::now();
        let mut cv = Canvas::new(100, 100, [0, 0, 0]);
        cv.disc(50.0, 50.0, 1_000_000_000.0, [255, 255, 255]);
        cv.line(-1_000_000_000.0, 0.0, 1_000_000_000.0, 100.0, [255, 0, 0], 1.0);
        cv.disc_aa(50.0, 50.0, 1_000_000_000.0, [0, 255, 0]);
        cv.line_aa(-1_000_000_000.0, 50.0, 1_000_000_000.0, 50.0, [0, 0, 255], 1.0);
        assert!(t0.elapsed().as_millis() < 50,
            "قصّ اللوحة سريع: {:?}", t0.elapsed());
        // تعشيش أقواس عملاق: خطأ عربي فوري لا انهيار مكدس
        let deep = format!("اطبع {}١{}\n", "(".repeat(50_000), ")".repeat(50_000));
        let err = run_source(&deep).err().unwrap();
        assert!(err.contains("تعشيش"), "خطأ تعشيش عربي: {}", err);
        // سقف عناصر المشهد
        let err = run_source("لكل ن في ١..٢٠٠٥:\n    ارسم كرة(٠٫١)\n")
            .err().unwrap();
        assert!(err.contains("الحد الأقصى"), "سقف المشهد: {}", err);
    }

    #[test]
    fn rational_exact_arithmetic() {
        let it = eval_src(
            "اطبع ١ ÷ ٣\nاطبع ١÷٣ + ١÷٦\nاطبع ٠٫١ + ٠٫٢\nاطبع ٢÷٤\n\
             اطبع (١÷٣) × ٣\nاطبع ٣÷٢ - ١÷٢\nاطبع (٢÷٣)²\nاطبع كسر(٦، ٨)\n\
             أ = ١÷٧\nأ += ١÷٧\nاطبع أ\nاطبع معكوس(٢÷٣)\nاطبع مقياس(-٣÷٤)\n");
        assert_eq!(it.output, vec!["1/3", "1/2", "3/10", "1/2", "1", "1",
            "4/9", "3/4", "2/7", "3/2", "3/4"]);
        // مقارنة دقيقة بلا خطأ فاصلة عائمة
        let it = eval_src("اطبع ١÷٣ + ١÷٣ + ١÷٣ == ١\nاطبع ١÷٣ < ١÷٢\n");
        assert_eq!(it.output, vec!["صح", "صح"]);
        // الأرقام المشرقية تعرض الكسر مشرقيًا
        let it = eval_src("الأرقام مشرقية\nاطبع ١ ÷ ٣\n");
        assert_eq!(it.output, vec!["١/٣"]);
    }

    #[test]
    fn rational_overflow_promotes_to_f64() {
        // ناتج يتجاوز i64 يترقى f64 بلا panic ولا التفاف
        let it = eval_src("اطبع ٤٠٠٠٠٠٠٠٠٠ × ٤٠٠٠٠٠٠٠٠٠\n");
        assert_eq!(it.output, vec!["16000000000000000000"]);
        // وقسمة على صفر خطأ عربي
        assert!(run_source("اطبع ١ ÷ ٠\n").is_err());
    }

    #[test]
    fn solver_roots_intersection_asymptote() {
        let it = eval_src(
            "د(س) = س² - ٤\nاطبع جذور(د، من: -٥، إلى: ٥)\n\
             هـ(س) = ٢س\nاطبع تقاطع(د، هـ، -٥، ٥)\n");
        assert_eq!(it.output[0], "(-2، 2)");
        assert!(it.output[1].contains("-1.2361"), "تقاطع: {}", it.output[1]);
        assert!(it.output[1].contains("3.2361"), "تقاطع: {}", it.output[1]);
        // خط تقارب ١/س ليس جذرًا رغم تغيّر الإشارة
        let it = eval_src("ر(س) = ١ ÷ س\nاطبع جذور(ر، -١، ١)\n");
        assert_eq!(it.output, vec!["()"]);
        // جذر مماسي لا يغيّر الإشارة
        let it = eval_src("م(س) = (س - ١٫٣)²\nاطبع جذور(م، ٠، ٣)\n");
        assert!(it.output[0].contains("1.3"), "مماسي: {}", it.output[0]);
        // تعبير مباشر بلا تعريف دالة
        let it = eval_src("اطبع جذور(س² - ٩، -٥، ٥)\n");
        assert_eq!(it.output, vec!["(-3، 3)"]);
    }

    #[test]
    fn solver_extrema_and_inflection() {
        let it = eval_src(
            "ق(س) = س³ - ٣س\nاطبع قيم_قصوى(ق، -٣، ٣)\n\
             اطبع قيم_عظمى(ق، -٣، ٣)\nاطبع قيم_صغرى(ق، -٣، ٣)\n\
             اطبع نقط_انقلاب(ق، -٣، ٣)\n");
        assert_eq!(it.output, vec![
            "[[-1، 2]، [1، -2]]", "[[-1، 2]]", "[[1، -2]]", "[[0، 0]]"]);
    }

    #[test]
    fn matrix_general_solve_inverse_determinant() {
        let it = eval_src(
            "اطبع حل_نظام([[٢، ١]، [١، ٣]]، [٥، ١٠])\n\
             اطبع حل_نظام([[٢، ١، ٠، ٠]، [١، ٣، ١، ٠]، [٠، ١، ٣، ١]، \
             [٠، ٠، ١، ٢]]، [٣، ٥، ٥، ٣])\n\
             اطبع محدد([[١، ٢]، [٣، ٤]])\n");
        assert_eq!(it.output, vec!["(1، 3)", "(1، 1، 1، 1)", "-2"]);
        // معكوس عام ٤×٤: أ × أ⁻¹ = وحدة
        let a = vec![vec![2.0, 1.0, 0.0, 0.0], vec![1.0, 3.0, 1.0, 0.0],
                     vec![0.0, 1.0, 3.0, 1.0], vec![0.0, 0.0, 1.0, 2.0]];
        let inv = matrix_inverse(&a).unwrap();
        for i in 0..4 {
            for j in 0..4 {
                let v: f64 = (0..4).map(|k| a[i][k] * inv[k][j]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((v - want).abs() < 1e-9, "معكوس[{i}][{j}]={v}");
            }
        }
        assert!(determinant(&a).unwrap().abs() > 1.0);
        // منفردة وسقف الأبعاد
        assert!(solve_linear(&vec![vec![1.0, 2.0], vec![2.0, 4.0]],
                              &[1.0, 2.0]).is_err());
        let big: Vec<Vec<f64>> = (0..129).map(|i|
            (0..129).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
            .collect();
        assert!(solve_linear(&big, &vec![1.0; 129])
            .unwrap_err().contains("سقف"));
    }

    #[test]
    fn symbolic_derivative_and_simplify() {
        let it = eval_src(
            "اطبع اشتقاق(س³ + ٢س)\nاطبع اشتقاق(جا(س²))\n\
             اطبع اشتقاق(س ÷ (س + ١))\nاطبع اشتقاق(لو_هـ(س²))\n\
             اطبع اشتقاق(اس(٢س))\nاطبع اشتقاق(جتا(س))\n\
             اطبع تبسيط(٢س + ٣س + ١ + ٢)\nاطبع تبسيط((س + ١)²)\n\
             د(س) = س² - ٤\nاطبع اشتقاق(د)\nاطبع اشتقاق(د، عند: ٣÷٢)\n\
             اطبع اشتقاق(اشتقاق(س³))\n");
        assert_eq!(it.output[0], "3س² + 2");
        assert!(it.output[1].contains("جتا(س²)"), "سلسلة: {}", it.output[1]);
        assert_eq!(it.output[2], "1÷(س² + 2س + 1)");
        assert_eq!(it.output[3], "2÷س");
        assert!(it.output[4].contains("هـ^"), "أسية: {}", it.output[4]);
        assert_eq!(it.output[5], "-جا(س)");
        assert_eq!(it.output[6], "5س + 3");
        assert_eq!(it.output[7], "س² + 2س + 1");
        assert_eq!(it.output[8], "2س");
        assert_eq!(it.output[9], "3");
        assert_eq!(it.output[10], "6س");
        // سقف العقد الرمزية
        let mut deep = Expr::Var("س".into());
        for _ in 0..3_000 {
            deep = bin("+", deep, Expr::Var("س".into()));
        }
        assert!(symbolic_simplify(&deep, false)
            .unwrap_err().contains("عقدة"));
    }

    #[test]
    fn inequality_shading_and_derivative_draw() {
        let it = eval_src(
            "ارسم ص <= س² بلون أزرق\nارسم ص > ٢س بلون أحمر\n\
             د(س) = س³\nارسم اشتقاق(د) بلون أخضر\nارسم ص = اشتقاق(س²)\n");
        assert_eq!(it.scene.drawn.len(), 4);
        assert!(scene_glsl(&it.scene).is_ok());
        assert!(scene_wgsl(&it.scene).is_ok());
        let svg = scene_svg(&it.scene).unwrap();
        assert!(svg.contains("fill-opacity=\"0.32\""), "تظليل SVG");
        assert!(svg.contains("stroke-dasharray"), "حد متقطع للصارمة");
        // منطقة مخزنة ثم مرسومة
        let it = eval_src("منطقة = معادلة س² + ص² <= ٢٥\nارسم منطقة\n");
        assert_eq!(it.scene.drawn.len(), 1);
        assert!(matches!(it.scene.drawn[0], Drawn::Inequality { .. }));
    }

}
