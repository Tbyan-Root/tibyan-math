// تبيان — نواة اللغة كمكتبة: نفس الكود يبني تنفيذي لينكس/ويندوز،
// وWebAssembly للمتصفح (مدارس بلا تثبيت)، وقاعدة للموبايل لاحقًا.
//
// واجهة WASM بلا مكتبات خارجية (std فقط، بلا wasm-bindgen):
//   tibyan_alloc(len) -> ptr            حجز ذاكرة لكتابة مصدر .tbn
//   tibyan_free(ptr, len)               تحرير الحجز
//   tibyan_run(ptr, len) -> ptr         تشغيل: مخرجات نصية + عدد العناصر
//   tibyan_render_png(ptr, len) -> ptr  تشغيل + رسم PNG (محرك SDF البرمجي، احتياطي)
//   tibyan_glsl(ptr, len) -> ptr        تشغيل + Fragment Shader لـ WebGL2 (رسم لحظي GPU)
//   tibyan_free_result(ptr)             تحرير نتيجة
// صيغة النتيجة: [طول الحمولة u32 LE][حالة u8: 0 نجاح/1 خطأ][الحمولة]
// الحمولة نص UTF-8 في tibyan_run، وبايتات PNG في tibyan_render_png عند النجاح.
//
// ملحوظة صدق: رسم الويب الحالي هو محرك SDF البرمجي نفسه (PNG)، لا wgpu بعد؛
// wgpu/WebGPU هو خطوة الرسم اللحظي التالية فوق نفس النواة.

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
            out.push_str(&format!("رُسم {} عنصرًا", interp.scene.drawn.len()));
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
