//! In-process COM factory and system registration. Installation never changes
//! the default language, system layout, or any other text service's registration.
use crate::service::Service;
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*, Registry::*},
        UI::TextServices::*,
    },
};

pub const CLSID: GUID = GUID::from_u128(0x7d7e374d_6d9e_40fb_adaf_ccd3d1606213);
pub const PROFILE: GUID = GUID::from_u128(0x43f31f03_4f25_4bef_a9be_af79edcd7458);
pub const NAME: &str = "Cangjie Flow · 倉頡";
pub const LANG: u16 = 0x0404;
const SERVER: PCWSTR =
    w!("Software\\Classes\\CLSID\\{7D7E374D-6D9E-40FB-ADAF-CCD3D1606213}\\InprocServer32");
const CLASS: PCWSTR = w!("Software\\Classes\\CLSID\\{7D7E374D-6D9E-40FB-ADAF-CCD3D1606213}");
const PREFS: PCWSTR = w!("Software\\CangjieFlow");
const CATEGORIES: [GUID; 4] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
];

pub fn read_setting(name: PCWSTR, fallback: u32) -> u32 {
    let mut value = 0u32;
    let mut n = 4u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PREFS,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut n),
        )
    };
    if ok.is_ok() && n == 4 {
        value
    } else {
        fallback
    }
}
pub fn read_shortcuts() -> crate::hotkeys::Hotkeys {
    let mut keys = [0u16; crate::hotkeys::COUNT];
    let size = std::mem::size_of_val(&keys) as u32;
    let mut bytes = size;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PREFS,
            w!("Shortcuts"),
            RRF_RT_REG_BINARY,
            None,
            Some(keys.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if ok.is_ok() && bytes == size {
        return crate::hotkeys::Hotkeys::parse(keys).unwrap_or_default();
    }
    crate::hotkeys::Hotkeys::default()
}
/// Read only after the user opens Phrases. The keyboard never writes this.
pub fn personal_phrases() -> String {
    let mut data = vec![0u16; 6144];
    let mut bytes = (data.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PREFS,
            w!("QuickPhrases"),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if ok.is_err() || bytes < 2 || bytes as usize > data.len() * 2 {
        return String::new();
    }
    data.truncate(bytes as usize / 2 - 1);
    String::from_utf16(&data).unwrap_or_default()
}
pub fn save_mode(mode: u32) -> bool {
    // Only the two mode bits and their revision. Sandboxed apps may deny this.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PREFS,
            w!("Mode"),
            REG_DWORD.0,
            Some((&mode as *const u32).cast()),
            4,
        )
        .is_ok()
    }
}
pub fn module() -> Result<HMODULE> {
    unsafe {
        let mut m = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(DllGetClassObject as *const () as *const u16),
            &mut m,
        )?;
        Ok(m)
    }
}
pub fn filename() -> Result<Vec<u16>> {
    let mut buf = vec![0; 32768];
    let n = unsafe { GetModuleFileNameW(Some(module()?), &mut buf) } as usize;
    if n == 0 || n >= buf.len() {
        return Err(E_FAIL.into());
    }
    buf.truncate(n);
    Ok(buf)
}
static OBJECTS: AtomicU32 = AtomicU32::new(0);
static LOCKS: AtomicU32 = AtomicU32::new(0);
pub struct Live;
impl Live {
    pub fn new() -> Self {
        OBJECTS.fetch_add(1, Ordering::AcqRel);
        Self
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        OBJECTS.fetch_sub(1, Ordering::AcqRel);
    }
}

#[implement(IClassFactory)]
struct Factory(Live);
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        pp: *mut *mut c_void,
    ) -> Result<()> {
        unsafe {
            if pp.is_null() || iid.is_null() {
                return Err(E_POINTER.into());
            }
            *pp = ptr::null_mut();
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let service: ITfTextInputProcessorEx = Service::new().into();
            service.query(iid, pp).ok()
        }
    }
    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LOCKS.fetch_add(1, Ordering::AcqRel);
        } else {
            let _ = LOCKS.try_update(Ordering::AcqRel, Ordering::Relaxed, |n| n.checked_sub(1));
        }
        Ok(())
    }
}
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    id: *const GUID,
    iid: *const GUID,
    pp: *mut *mut c_void,
) -> HRESULT {
    if pp.is_null() {
        return E_POINTER;
    }
    *pp = ptr::null_mut();
    if id.is_null() || iid.is_null() {
        return E_POINTER;
    }
    if *id != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory(Live::new()).into();
    factory.query(iid, pp)
}
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECTS.load(Ordering::Acquire) == 0 && LOCKS.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
unsafe fn set_text(path: PCWSTR, name: PCWSTR, text: &[u16]) -> Result<()> {
    let mut buf = text.to_owned();
    buf.push(0);
    RegSetKeyValueW(
        HKEY_LOCAL_MACHINE,
        path,
        name,
        REG_SZ.0,
        Some(buf.as_ptr().cast()),
        (buf.len() * 2) as u32,
    )
    .ok()
}
unsafe fn profiles() -> Result<ITfInputProcessorProfileMgr> {
    CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
}
unsafe fn categories() -> Result<ITfCategoryMgr> {
    CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
}
unsafe fn install() -> Result<()> {
    let file = filename()?;
    let label: Vec<_> = NAME.encode_utf16().collect();
    set_text(CLASS, PCWSTR::null(), &label)?;
    set_text(SERVER, PCWSTR::null(), &file)?;
    set_text(
        SERVER,
        w!("ThreadingModel"),
        &"Apartment".encode_utf16().collect::<Vec<_>>(),
    )?;
    // Register using both native TSF managers. x86 and x64 have separate
    // registry views on Windows. The interactive installer enables the user.
    {
        let manager = profiles()?;
        let category = categories()?;
        manager.RegisterProfile(
            &CLSID,
            LANG,
            &PROFILE,
            &label,
            &file,
            0,
            Default::default(),
            0,
            false,
            0,
        )?;
        for cat in CATEGORIES {
            category.RegisterCategory(&CLSID, &cat, &CLSID)?;
        }
    }
    Ok(())
}
unsafe fn remove() -> Result<()> {
    let mut failed = None;
    {
        let manager = profiles()?;
        let categories = categories()?;
        if manager
            .GetProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                LANG,
                &CLSID,
                &PROFILE,
                Default::default(),
                &mut TF_INPUTPROCESSORPROFILE::default(),
            )
            .is_ok()
        {
            if let Err(e) = manager.UnregisterProfile(&CLSID, LANG, &PROFILE, 0) {
                failed = Some(e);
            }
        }
        for cat in CATEGORIES {
            let _ = categories.UnregisterCategory(&CLSID, &cat, &CLSID);
        }
    }
    for key in [SERVER, CLASS] {
        let result = RegDeleteKeyW(HKEY_LOCAL_MACHINE, key);
        if result != ERROR_FILE_NOT_FOUND {
            result.ok()?
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    Ok(())
}
unsafe fn registration(add: bool) -> HRESULT {
    let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    if init.is_err() && init != RPC_E_CHANGED_MODE {
        return init;
    }
    let operation = if add { install() } else { remove() };
    if init.is_ok() {
        CoUninitialize()
    }
    match operation {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}
#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    registration(true)
}
#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    registration(false)
}
