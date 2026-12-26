// main.rs يُضمَّن كاملًا: دوال التنفيذي غير مستعملة في المكتبة والعكس
#![allow(dead_code)]

// تبيان — نواة اللغة كمكتبة: نفس الكود يبني تنفيذي لينكس/ويندوز،
// وWebAssembly للمتصفح (مدارس بلا تثبيت)، وقاعدة للموبايل لاحقًا.
//
// واجهة WASM بلا مكتبات خارجية (std فقط، بلا wasm-bindgen):
//   tibyan_alloc(len) -> ptr            حجز ذاكرة لكتابة مصدر .tbn
//   tibyan_free(ptr, len)               تحرير الحجز
//   tibyan_run(ptr, len) -> ptr         تشغيل: مخرجات نصية + عدد العناصر
//   tibyan_render_png(ptr, len) -> ptr  تشغيل + رسم PNG (محرك SDF البرمجي، احتياطي)
//   tibyan_glsl(ptr, len) -> ptr        تشغيل + Fragment Shader لـ WebGL2 (رسم لحظي GPU)
//   tibyan_wgsl(ptr, len) -> ptr        تشغيل + شيدر WGSL كامل لـ WebGPU (رسم لحظي GPU)
//   tibyan_info(ptr, len) -> ptr        JSON: المنزلقات + «زمن» + المنظور التلقائي view
//   tibyan_glsl_view / tibyan_wgsl_view(ptr, len, view)  شيدر منظور واحد (0=2D، 1=3D)
//   tibyan_run_params / tibyan_render_png_params(ptr, len, pptr, plen)
//                                       مثل run/PNG بقيم منزلقات وزمن لقطة من الواجهة
//                                       (صيغة القيم: سطر «الاسم=القيمة» لكل قيمة)
// الصفحة تختار تلقائيًا حسب دعم الجهاز: WebGPU ثم WebGL2 ثم PNG احتياطي.
//   tibyan_export_stl_params(ptr, len, pptr, plen)  Binary STL للمجسمات
//   tibyan_export_svg_params(ptr, len, pptr, plen)  SVG للرسوم ثنائية الأبعاد
//   tibyan_free_result(ptr)             تحرير نتيجة
// صيغة النتيجة: [طول الحمولة u32 LE][حالة u8: 0 نجاح/1 خطأ][الحمولة]
// الحمولة نص UTF-8 في tibyan_run، وبايتات PNG في tibyan_render_png عند النجاح.
//
// رسم الويب لحظي على GPU بالمحركين معًا (WebGPU/WGSL وWebGL2/GLSL من مولّد
// واحد في النواة)، ومحرك SDF البرمجي PNG احتياطي عند غياب الاثنين.

include!("main.rs");

fn result_buffer(status: u8, payload: &[u8]) -> *mut u8 {
    let mut buf = Vec::with_capacity(4 + 1 + payload.len());
    buf.extend_from_slice(&((1 + payload.len()) as u32).to_le_bytes());
    buf.push(status);
    buf.extend_from_slice(payload);
    Box::leak(buf.into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// يُستدعى من JS فقط؛ المؤشر المُعاد يُحرَّر بـ tibyan_free بنفس الطول.
#[no_mangle]
pub extern "C" fn tibyan_alloc(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// ptr/len يجب أن يكونا من tibyan_alloc ولم يُحرَّرا من قبل.
#[no_mangle]
pub unsafe extern "C" fn tibyan_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Box::from_raw(std::slice::from_raw_parts_mut(ptr, len)));
    }
}

/// # Safety
/// ptr/len يشيران إلى مصدر .tbn بصيغة UTF-8 في ذاكرة WASM.
#[no_mangle]
pub unsafe extern "C" fn tibyan_run(ptr: *const u8, len: usize) -> *mut u8 {
    let src = match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => s,
        Err(_) => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source(src) {
        Ok(interp) => {
            let mut out = interp.output.join("\n");
            if !out.is_empty() { out.push('\n'); }
            out.push_str(&localize_digits(&drawn_count_text(interp.scene.drawn.len()), interp.digits_eastern));
            result_buffer(0, out.as_bytes())
        }
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len يشيران إلى مصدر .tbn بصيغة UTF-8 في ذاكرة WASM.
#[no_mangle]
pub unsafe extern "C" fn tibyan_render_png(ptr: *const u8, len: usize) -> *mut u8 {
    let src = match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => s,
        Err(_) => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source(src) {
        Ok(interp) => {
            let cv = render_scene(&interp.scene);
            result_buffer(0, &png_bytes(&cv))
        }
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}


/// # Safety
/// ptr/len يشيران إلى مصدر .tbn بصيغة UTF-8 في ذاكرة WASM.
/// النجاح: نص Fragment Shader (GLSL ES 3.0) جاهز للترجمة في WebGL2.
#[no_mangle]
pub unsafe extern "C" fn tibyan_glsl(ptr: *const u8, len: usize) -> *mut u8 {
    let src = match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => s,
        Err(_) => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source(src).and_then(|interp| scene_glsl(&interp.scene)) {
        Ok(shader) => result_buffer(0, shader.as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr يجب أن يكون نتيجة من tibyan_run/tibyan_render_png ولم تُحرَّر من قبل.
#[no_mangle]
pub unsafe extern "C" fn tibyan_free_result(ptr: *mut u8) {
    if ptr.is_null() { return; }
    let len_bytes = std::slice::from_raw_parts(ptr, 4);
    let payload_len = u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]) as usize;
    drop(Box::from_raw(std::slice::from_raw_parts_mut(ptr, 4 + payload_len)));
}

/// # Safety
/// ptr/len يشيران إلى مصدر .tbn بصيغة UTF-8 في ذاكرة WASM.
/// النجاح: نص شيدر WGSL كامل (vertex + fragment) جاهز لـ WebGPU.
#[no_mangle]
pub unsafe extern "C" fn tibyan_wgsl(ptr: *const u8, len: usize) -> *mut u8 {
    let src = match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => s,
        Err(_) => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source(src).and_then(|interp| scene_wgsl(&interp.scene)) {
        Ok(shader) => result_buffer(0, shader.as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

unsafe fn read_utf8(ptr: *const u8, len: usize) -> Option<String> {
    std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).ok().map(|s| s.to_string())
}

/// # Safety
/// ptr/len يشيران إلى مصدر .tbn بصيغة UTF-8 في ذاكرة WASM.
/// النجاح: JSON فيه sliders (name/min/max/step/value) وusesTime وdrawn.
#[no_mangle]
pub unsafe extern "C" fn tibyan_info(ptr: *const u8, len: usize) -> *mut u8 {
    let src = match read_utf8(ptr, len) {
        Some(s) => s,
        None => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source(&src) {
        Ok(interp) => result_buffer(0, scene_info_json(&interp).as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn وpptr/plen قيم خارجية، كلاهما UTF-8 في ذاكرة WASM.
#[no_mangle]
pub unsafe extern "C" fn tibyan_run_params(
    ptr: *const u8, len: usize, pptr: *const u8, plen: usize) -> *mut u8 {
    let (src, params) = match (read_utf8(ptr, len), read_utf8(pptr, plen)) {
        (Some(a), Some(b)) => (a, b),
        _ => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source_params(&src, &parse_params(&params)) {
        Ok(interp) => {
            let mut out = interp.output.join("\n");
            if !out.is_empty() { out.push('\n'); }
            out.push_str(&localize_digits(&drawn_count_text(interp.scene.drawn.len()), interp.digits_eastern));
            result_buffer(0, out.as_bytes())
        }
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn وpptr/plen قيم خارجية (منزلقات/زمن لقطة/@axes)، UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tibyan_render_png_params(
    ptr: *const u8, len: usize, pptr: *const u8, plen: usize) -> *mut u8 {
    let (src, params) = match (read_utf8(ptr, len), read_utf8(pptr, plen)) {
        (Some(a), Some(b)) => (a, b),
        _ => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source_params(&src, &parse_params(&params)) {
        Ok(interp) => result_buffer(0, &png_bytes(&render_scene(&interp.scene))),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn UTF-8؛ view: 0 منظور 2D، 1 منظور 3D، 2 منقسم.
#[no_mangle]
pub unsafe extern "C" fn tibyan_glsl_view(ptr: *const u8, len: usize, view: u32) -> *mut u8 {
    let src = match read_utf8(ptr, len) {
        Some(s) => s,
        None => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    let kind = match view { 0 => ViewKind::TwoD, 2 => ViewKind::Split, _ => ViewKind::ThreeD };
    match run_source(&src).and_then(|interp|
        scene_shader_view(&interp.scene, ShaderLang::Glsl, kind)) {
        Ok(shader) => result_buffer(0, shader.as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn UTF-8؛ view: 0 منظور 2D، 1 منظور 3D، 2 منقسم.
#[no_mangle]
pub unsafe extern "C" fn tibyan_wgsl_view(ptr: *const u8, len: usize, view: u32) -> *mut u8 {
    let src = match read_utf8(ptr, len) {
        Some(s) => s,
        None => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    let kind = match view { 0 => ViewKind::TwoD, 2 => ViewKind::Split, _ => ViewKind::ThreeD };
    match run_source(&src).and_then(|interp|
        scene_shader_view(&interp.scene, ShaderLang::Wgsl, kind)) {
        Ok(shader) => result_buffer(0, shader.as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn وpptr/plen قيم منزلقات/زمن، UTF-8.
/// النجاح: بايتات Binary STL للمجسمات ثلاثية الأبعاد (طباعة معامل المدارس).
#[no_mangle]
pub unsafe extern "C" fn tibyan_export_stl_params(
    ptr: *const u8, len: usize, pptr: *const u8, plen: usize) -> *mut u8 {
    let (src, params) = match (read_utf8(ptr, len), read_utf8(pptr, plen)) {
        (Some(a), Some(b)) => (a, b),
        _ => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    let parsed = parse_params(&params);
    // جودة STL من الواجهة: @stlQuality=1 هندسية دقيقة، 0 سريعة
    let precise = parsed.get("@stlQuality").map(|v| *v > 0.5).unwrap_or(true);
    match run_source_params(&src, &parsed)
        .and_then(|interp| scene_stl_bytes_quality(&interp.scene, precise)) {
        Ok(bytes) => result_buffer(0, &bytes),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}

/// # Safety
/// ptr/len مصدر .tbn وpptr/plen قيم منزلقات/زمن، UTF-8.
/// النجاح: نص SVG للرسوم ثنائية الأبعاد (طباعة أوراق الامتحانات).
#[no_mangle]
pub unsafe extern "C" fn tibyan_export_svg_params(
    ptr: *const u8, len: usize, pptr: *const u8, plen: usize) -> *mut u8 {
    let (src, params) = match (read_utf8(ptr, len), read_utf8(pptr, plen)) {
        (Some(a), Some(b)) => (a, b),
        _ => return result_buffer(1, "المصدر ليس UTF-8 سليمًا".as_bytes()),
    };
    match run_source_params(&src, &parse_params(&params))
        .and_then(|interp| scene_svg(&interp.scene)) {
        Ok(text) => result_buffer(0, text.as_bytes()),
        Err(e) => result_buffer(1, e.as_bytes()),
    }
}
