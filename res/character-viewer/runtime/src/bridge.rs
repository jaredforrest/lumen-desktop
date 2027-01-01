//! Optional GTK/Wayland input-method-v2 bridge. The Rust plugin owns the protocol role.
use gtk::prelude::ObjectType;
use std::cell::RefCell;
use std::ffi::{CStr,CString,c_char,c_int,c_void};
use std::rc::{Rc,Weak};

#[link(name="dl")]
unsafe extern "C" {
    fn dlopen(path:*const c_char,flags:c_int)->*mut c_void;
    fn dlsym(handle:*mut c_void,name:*const c_char)->*mut c_void;
    fn dlclose(handle:*mut c_void)->c_int;
}
const RTLD_NOW:c_int=2;

type Changed=extern "C" fn();
type Replaced=extern "C" fn(*const c_char,u32,u32,u32);
type Init=extern "C" fn(Changed)->c_int;
type SetReplacement=extern "C" fn(Replaced);
type Flag=extern "C" fn()->c_int;
type Epoch=extern "C" fn()->u32;
type Attach=unsafe extern "C" fn(*mut c_void)->c_int;
type Commit=unsafe extern "C" fn(*const c_char,u32)->c_int;
type Replace=unsafe extern "C" fn(u32,*const c_char,u32,u32)->c_int;
type Hide=extern "C" fn();

pub struct Bridge {
    init:Init,
    set_replacement:SetReplacement,
    active:Flag,
    available:Flag,
    positioned:Flag,
    epoch:Epoch,
    attach:Attach,
    commit:Commit,
    replace:Replace,
    hide:Hide,
}
// Successful initialization registers Wayland dispatchers that can outlive
// the viewer window. Keep the plugin loaded until process exit.

thread_local! {
    static CURRENT:RefCell<Option<Weak<Bridge>>>=const {RefCell::new(None)};
    static ON_CHANGE:RefCell<Option<Box<dyn Fn()>>>=const {RefCell::new(None)};
}

extern "C" fn changed() {
    ON_CHANGE.with(|callback| {if let Some(callback)=callback.borrow().as_ref(){callback();}});
}
extern "C" fn replacement(data:*const c_char,cursor:u32,epoch:u32,serial:u32) {
    if data.is_null() {return;}
    // SAFETY: the input dispatcher holds its surrounding-text CString until this callback returns.
    let bytes=unsafe {CStr::from_ptr(data)}.to_bytes();
    let Some(prefix)=bytes.get(..cursor as usize).and_then(|bytes|std::str::from_utf8(bytes).ok()) else {return};
    let Some((before,value))=character_replacements::replacement_for(prefix) else {return};
    if before>u32::MAX as usize || value.len()>16384 {return;}
    let Ok(value)=CString::new(value) else {return};
    CURRENT.with(|current| {if let Some(bridge)=current.borrow().as_ref().and_then(Weak::upgrade) {
        // SAFETY: cv_replace marshals this live CString synchronously and retains no pointer.
        unsafe {(bridge.replace)(before as u32,value.as_ptr(),epoch,serial);}
    }});
}

unsafe fn symbol<T>(handle:*mut c_void,name:&str)->Result<T,String> {
    let name=CString::new(name).map_err(|error|error.to_string())?;
    // SAFETY: the caller holds an open dlopen handle and name is terminated.
    let raw=unsafe {dlsym(handle,name.as_ptr())};
    if raw.is_null(){return Err(format!("Missing input bridge symbol: {}",name.to_string_lossy()));}
    // SAFETY: all callers request the matching C function pointer type, pointer-sized on Linux.
    Ok(unsafe {std::mem::transmute_copy(&raw)})
}

impl Bridge {
    pub fn load()->Result<Rc<Self>,String> {
        let path=std::env::var("CHARACTER_VIEWER_BRIDGE").map_err(|_|"Input bridge path is unset".to_string())?;
        let path=CString::new(path).map_err(|error|error.to_string())?;
        // SAFETY: the packaged plugin path is a live CString and RTLD_NOW resolves it synchronously.
        let handle=unsafe {dlopen(path.as_ptr(),RTLD_NOW)};
        if handle.is_null(){return Err("Input bridge could not be loaded".into());}
        // SAFETY: types match the cv_* exports in input/src/lib.rs. The handle stays open while in use.
        let load=|| -> Result<Self,String> {unsafe {Ok(Self {
            init:symbol(handle,"cv_init")?,
            set_replacement:symbol(handle,"cv_replacement_callback")?,
            active:symbol(handle,"cv_active")?,
            available:symbol(handle,"cv_available")?,
            positioned:symbol(handle,"cv_positioned")?,
            epoch:symbol(handle,"cv_epoch")?,
            attach:symbol(handle,"cv_attach")?,
            commit:symbol(handle,"cv_commit")?,
            replace:symbol(handle,"cv_replace")?,
            hide:symbol(handle,"cv_hide")?,
        })}};
        // SAFETY: a failed lookup registered no callbacks and owns exactly one open handle.
        let bridge=match load(){Ok(bridge)=>Rc::new(bridge),Err(error)=>{unsafe{dlclose(handle)};return Err(error);}};
        CURRENT.with(|current|*current.borrow_mut()=Some(Rc::downgrade(&bridge)));
        (bridge.set_replacement)(replacement);
        (bridge.init)(changed);
        Ok(bridge)
    }
    pub fn on_change(&self,callback:impl Fn()+'static) {
        ON_CHANGE.with(|slot|*slot.borrow_mut()=Some(Box::new(callback)));}
    pub fn active(&self)->bool {(self.active)()!=0}
    pub fn available(&self)->bool {(self.available)()!=0}
    pub fn positioned(&self)->bool {(self.positioned)()!=0}
    pub fn epoch(&self)->u32 {(self.epoch)()}
    pub fn attach(&self, window: &gtk::Window) -> bool {
        // SAFETY: the realize handler lends this GTK window. Unrealize and destroy both call cv_hide.
        unsafe { (self.attach)(window.as_ptr().cast()) != 0 }
    }
    pub fn hide(&self) {(self.hide)();}
    pub fn commit(&self,text:&str,epoch:u32)->bool {
        let Ok(text)=CString::new(text) else {return false};
        // SAFETY: text remains NUL-terminated and live until cv_commit finishes marshalling.
        unsafe{(self.commit)(text.as_ptr(),epoch)!=0}
    }
}
