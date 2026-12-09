use gtk::prelude::*;
use gtk::gdk;

#[link(name = "epoxy")]
unsafe extern "C" {
    static epoxy_glGetString: unsafe extern "C" fn(u32) -> *const std::ffi::c_char;
}

const GL_RENDERER: u32 = 0x1F01;

fn renderer_name() -> Option<String> {
    //opens a throwaway OpenGL context on the default display and reads which renderer it got
    let display = gdk::Display::default()?;
    let context = display.create_gl_context().ok()?;
    context.realize().ok()?;
    context.make_current();
    let name = unsafe { epoxy_glGetString(GL_RENDERER) };
    let text = (!name.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned());
    gdk::GLContext::clear_current();
    text
}

pub fn software(name: &str) -> bool {
    let name = name.to_lowercase();
    ["llvmpipe", "softpipe", "swrast", "software", "lavapipe"].iter().any(|word| name.contains(word))
}

pub fn choose() {
    //GTK's GPU renderers are very slow on a software rasterizer, so without a real GPU the Cairo renderer is used; must run before any window exists
    if std::env::var_os("GSK_RENDERER").is_none() && gtk::init().is_ok() && renderer_name().is_none_or(|name| software(&name)) {
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_renderers() {
        assert!(software("llvmpipe (LLVM 19.1.7, 256 bits)"));
        assert!(software("Software Rasterizer"));
        assert!(!software("Mesa Intel(R) UHD Graphics 620 (KBL GT2)"));
        assert!(!software("AMD Radeon RX 6600 (radeonsi, navi23, LLVM 19.1.7, DRM 3.61, 6.18.1-arch1-1)"));
    }
}
