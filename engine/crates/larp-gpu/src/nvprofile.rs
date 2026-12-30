//! The NVIDIA driver's shader heap setting for this program, written by
//! the program itself.
//!
//! NVIDIA's Windows driver keeps settings per application in profiles (its
//! driver settings database, by the program's file name) and applies a
//! process's profile to it. Setting [`SETTING`] is not in NVAPI's header;
//! with bit [`BIT`] the driver's heap for shaders is larger, and without it
//! the title under the layer is reported to crash on that driver. Until now
//! each user set it by hand with NVIDIA Profile Inspector (a profile, the
//! setting, the program added to it). Those steps are made here through
//! NVAPI's driver settings calls, before the host device is made:
//!
//! - The profile is the one the driver has for this program's path
//!   (`NvAPI_DRS_FindApplicationByName`): one a user made by hand is kept
//!   and used. With none, the program's file name is put into a profile of
//!   our own ([`PROFILE`]), made if it is not there, so a renamed program
//!   gets its own entry in the same profile.
//! - The bit is added to the value the profile has, and the database is
//!   saved only when the profile or the value changed: every start after
//!   the first reads and writes nothing more.
//! - The change is the user's driver configuration: it stays when the
//!   program is gone, and is undone by deleting the profile (Profile
//!   Inspector, or the driver's own settings program).
//!
//! - Writing the database needs administrator rights: NVAPI refuses
//!   `NvAPI_DRS_SetSetting` to a user without them with
//!   `NVAPI_INVALID_USER_PRIVILEGE` (-137, `nvapi_lite_common.h`), and the
//!   game is not started as administrator. So the steps are also the
//!   command `vodka-continued.exe nvprofile` ([`command`]). If it exits with code 2,
//!   run it once as administrator. At each start the game checks the same
//!   setting ([`apply`]) and only writes it if needed.
//!
//! Hotwire: the heap is a size in bytes, not a set of bits: 0x4000_0000 is
//! 1024 MiB and 0x8000_0000 is 2048 MiB (the driver's default, unset, is
//! 512 MiB). A value is only ever raised to the one wanted ([`Wanted`]),
//! never OR-ed: OR-ing 1024 into 2048 would make 0xC000_0000. Hotwire's
//! launcher offers 2048 MiB on cards with 8 GB or more and, with it, the
//! shader cache in a folder of its own (`<engine>\cache\nv-dxcache`,
//! settings 0x0019_9FFF and 0x00AC_8497) so other games can't evict its
//! warm shaders: `hotwire-core.exe nvprofile --heap-mb 2048 --isolate-cache`.
//! `--status` reads without writing. Adapted from Vertex
//! (`crates/vertex-common/src/nvprofile.rs`, GPL-3.0-or-later, Neon and the
//! Vertex Team, adapted by them from larp (CNF) and larp-rtx (Darner)).
//!
//! Not known: whether a write takes effect in the process that made it
//! (the driver may have read the profile already), so the line of a write
//! says that the next start has it for certain. Nothing is done under Wine,
//! whose driver has no such database, nor where the driver is not NVIDIA's.

use std::ffi::c_void;

/// NVAPI's driver settings functions, by their numbers for
/// `nvapi_QueryInterface` (`nvapi_interface.h`).
const CREATE_SESSION: u32 = 0x0694_D52E;
const DESTROY_SESSION: u32 = 0xDAD9_CFF8;
const LOAD_SETTINGS: u32 = 0x375D_BD6B;
const SAVE_SETTINGS: u32 = 0xFCBC_7E14;
const CREATE_PROFILE: u32 = 0xCC17_6068;
const FIND_PROFILE_BY_NAME: u32 = 0x7E4A_9A0B;
const CREATE_APPLICATION: u32 = 0x4347_A9DE;
const FIND_APPLICATION_BY_NAME: u32 = 0xEEE5_66B2;
const SET_SETTING: u32 = 0x577D_D202;
const GET_SETTING: u32 = 0x73BF_8338;

/// The setting and the value set at each start (1024 MiB, in bytes).
const SETTING: u32 = 0x001A_BC0F;
const BIT: u32 = 0x4000_0000;
/// Hotwire: heap sizes in bytes.
pub const HEAP_1024_MIB: u32 = 0x4000_0000;
pub const HEAP_2048_MIB: u32 = 0x8000_0000;
/// Hotwire: the shader disk cache's folder (a WSTRING) and its largest size
/// in MiB (a DWORD; `u32::MAX` is no limit).
const CACHE_PATH: u32 = 0x0019_9FFF;
const CACHE_MAX: u32 = 0x00AC_8497;
const CACHE_UNLIMITED: u32 = u32::MAX;
/// `NVDRS_SETTING_TYPE` values.
const DWORD: u32 = 0;
const WSTRING: u32 = 3;

/// The profile a program with none is put into.
const PROFILE: &str = "larp";

/// `NvAPI_Status` values with a meaning here.
const SETTING_NOT_FOUND: i32 = -160;
const PROFILE_NOT_FOUND: i32 = -163;
const EXECUTABLE_NOT_FOUND: i32 = -166;
const INVALID_USER_PRIVILEGE: i32 = -137;

/// `NvAPI_UnicodeString`.
type Text = [u16; 2048];

/// `NVDRS_PROFILE_V1`.
#[repr(C)]
struct Profile {
    version: u32,
    name: Text,
    gpu_support: u32,
    is_predefined: u32,
    applications: u32,
    settings: u32,
}

/// `NVDRS_APPLICATION_V1`.
#[repr(C)]
struct Application {
    version: u32,
    is_predefined: u32,
    name: Text,
    friendly_name: Text,
    launcher: Text,
}

/// A value of `NVDRS_SETTING_V1`: a union whose largest member is the
/// binary one (a length and 4096 bytes), packed to 4; a DWORD is its first
/// four bytes.
#[repr(C)]
struct Value {
    dword: u32,
    rest: [u8; 4096],
}

impl Value {
    /// Hotwire: the union's bytes (a WSTRING is 2048 UTF-16 units from the start).
    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: two plain fields, 4100 bytes with no padding.
        unsafe { std::slice::from_raw_parts_mut((self as *mut Value).cast::<u8>(), size_of::<Value>()) }
    }

    fn set_text(&mut self, text: &str) -> bool {
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.len() >= 2048 || units.contains(&0) {
            return false;
        }
        let bytes = self.bytes();
        bytes.fill(0);
        for (i, unit) in units.into_iter().enumerate() {
            bytes[i * 2..i * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
        true
    }

    fn text(&mut self) -> Option<String> {
        let units: Vec<u16> = self.bytes()[..4096]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&u| u != 0)
            .collect();
        (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
    }
}

/// `NVDRS_SETTING_V1` (packed to 4, which these fields are without it).
#[repr(C)]
struct Setting {
    version: u32,
    name: Text,
    id: u32,
    /// `NVDRS_SETTING_TYPE`: 0 is a DWORD.
    kind: u32,
    location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: Value,
    current: Value,
}

const _: () = assert!(
    size_of::<Profile>() == 4116 && size_of::<Application>() == 12296 && size_of::<Setting>() == 12320
);

type Handle = *mut c_void;

/// The functions, each with its signature from NVAPI's header.
struct Api {
    create_session: unsafe extern "C" fn(*mut Handle) -> i32,
    destroy_session: unsafe extern "C" fn(Handle) -> i32,
    load_settings: unsafe extern "C" fn(Handle) -> i32,
    save_settings: unsafe extern "C" fn(Handle) -> i32,
    create_profile: unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> i32,
    find_profile_by_name: unsafe extern "C" fn(Handle, *mut u16, *mut Handle) -> i32,
    create_application: unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32,
    find_application_by_name: unsafe extern "C" fn(Handle, *mut u16, *mut Handle, *mut Application) -> i32,
    set_setting: unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32,
    get_setting: unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32,
}

/// A session of the settings database, ended when dropped.
struct Session<'a> {
    api: &'a Api,
    handle: Handle,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: the session this made.
        unsafe { (self.api.destroy_session)(self.handle) };
    }
}

/// What [`write`] found or did.
pub struct Done {
    /// The program was in no profile and was put into [`PROFILE`].
    pub added: bool,
    /// The setting's value in the profile before, and now.
    pub before: u32,
    pub now: u32,
    /// Hotwire: the shader cache's own folder, if the profile has one, and
    /// whether its size has no limit (or is 4 GiB or more).
    pub cache_dir: Option<String>,
    pub cache_unlimited: bool,
    /// Hotwire: the cache settings were written by this call.
    pub cache_written: bool,
}

/// Hotwire: what to have in the profile.
#[derive(Clone, Copy, Debug)]
pub struct Wanted {
    /// The heap in bytes ([`HEAP_1024_MIB`] or [`HEAP_2048_MIB`]); a larger
    /// value already there is kept.
    pub heap: u32,
    /// The shader cache in a folder of its own, with no size limit.
    pub isolate_cache: bool,
    /// Read only: write nothing, add the program to no profile.
    pub read_only: bool,
}

impl Default for Wanted {
    fn default() -> Self {
        Self { heap: HEAP_1024_MIB, isolate_cache: false, read_only: false }
    }
}

/// Hotwire: the heap a value gives, in MiB (unset is the driver's 512).
pub const fn heap_mib(value: u32) -> u32 {
    if value == 0 { 512 } else { value >> 20 }
}

/// Hotwire: the folder for the shader cache of its own: `cache\nv-dxcache`
/// beside the program, on a local fixed drive and at most 230 UTF-16 units.
pub fn isolated_cache_dir() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = std::path::absolute(exe.parent()?.join("cache").join("nv-dxcache")).ok()?;
    let text = dir.to_str()?.trim_start_matches(r"\\?\").to_owned();
    let mut chars = text.chars();
    let (drive, colon, slash) = (chars.next()?, chars.next()?, chars.next()?);
    if !drive.is_ascii_alphabetic() || colon != ':' || slash != '\\' || text.encode_utf16().count() > 230 {
        return None;
    }
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let root = [drive as u16, u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: a terminated drive root (`X:\`).
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    // DRIVE_FIXED or DRIVE_RAMDISK.
    matches!(kind, 3 | 6).then_some(text)
}

/// Why [`write`] did not finish: the step, and NVAPI's status where a call
/// refused (0 otherwise).
struct Refused {
    why: String,
    status: i32,
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Self { why, status: 0 }
    }
}

impl From<&str> for Refused {
    fn from(why: &str) -> Self {
        why.to_owned().into()
    }
}

/// `text` as NVAPI takes a string; `None` if it does not fit.
fn text(text: &str) -> Option<Box<Text>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out: Box<Text> = Box::new([0; 2048]);
    // One unit at least stays the terminator.
    out.get_mut(..units.len()).filter(|_| units.len() < 2048)?.copy_from_slice(&units);
    Some(out)
}

/// A structure of NVAPI's, zeroed.
fn zeroed<T>() -> Box<T> {
    // SAFETY: called for the structures above, plain integers throughout.
    Box::new(unsafe { std::mem::zeroed() })
}

/// The functions; `Err` where NVAPI or its driver is not there.
fn load() -> Result<Api, String> {
    let query = crate::reflex::interface()?;
    let find = |id: u32, name: &str| {
        // SAFETY: NVAPI's one export, which takes a function's number and
        // returns the function or null.
        let f = unsafe { query(id) };
        if f.is_null() { Err(format!("NVAPI has no {name}")) } else { Ok(f) }
    };
    // SAFETY: each is NVAPI's function of that number, with its signature
    // from NVAPI's header.
    let api = unsafe {
        Api {
            create_session: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut Handle) -> i32>(find(
                CREATE_SESSION,
                "NvAPI_DRS_CreateSession",
            )?),
            destroy_session: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> i32>(find(
                DESTROY_SESSION,
                "NvAPI_DRS_DestroySession",
            )?),
            load_settings: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> i32>(find(
                LOAD_SETTINGS,
                "NvAPI_DRS_LoadSettings",
            )?),
            save_settings: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> i32>(find(
                SAVE_SETTINGS,
                "NvAPI_DRS_SaveSettings",
            )?),
            create_profile: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> i32,
            >(find(CREATE_PROFILE, "NvAPI_DRS_CreateProfile")?),
            find_profile_by_name: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, *mut u16, *mut Handle) -> i32,
            >(find(FIND_PROFILE_BY_NAME, "NvAPI_DRS_FindProfileByName")?),
            create_application: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32,
            >(find(CREATE_APPLICATION, "NvAPI_DRS_CreateApplication")?),
            find_application_by_name: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, *mut u16, *mut Handle, *mut Application) -> i32,
            >(find(FIND_APPLICATION_BY_NAME, "NvAPI_DRS_FindApplicationByName")?),
            set_setting: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32>(
                find(SET_SETTING, "NvAPI_DRS_SetSetting")?,
            ),
            get_setting: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32,
            >(find(GET_SETTING, "NvAPI_DRS_GetSetting")?),
        }
    };
    Ok(api)
}

/// `Ok` for status 0, else the call and its status.
fn ok(status: i32, call: &str) -> Result<(), Refused> {
    if status == 0 { Ok(()) } else { Err(Refused { why: format!("{call}: status {status}"), status }) }
}

/// Has `wanted` in this program's profile (the module's comment), through
/// `api`.
fn write(api: &Api, wanted: Wanted) -> Result<Done, Refused> {
    let path = std::env::current_exe().map_err(|e| format!("the program's path: {e}"))?;
    let file = path.file_name().and_then(|n| n.to_str()).ok_or("the program's file name is not text")?;
    let mut full = path.to_str().and_then(text).ok_or("the program's path does not fit an NVAPI string")?;
    let name = text(file).ok_or("the program's file name does not fit an NVAPI string")?;

    let mut handle: Handle = std::ptr::null_mut();
    // SAFETY: an out pointer for the session's handle.
    ok(unsafe { (api.create_session)(&mut handle) }, "NvAPI_DRS_CreateSession")?;
    let session = Session { api, handle };
    // SAFETY: the session.
    ok(unsafe { (api.load_settings)(session.handle) }, "NvAPI_DRS_LoadSettings")?;

    // The profile the driver has for this program, else ours with the
    // program put into it.
    let mut profile: Handle = std::ptr::null_mut();
    let mut application = zeroed::<Application>();
    application.version = crate::reflex::version::<Application>();
    // SAFETY: the session, a terminated string of NVAPI's length, and out
    // pointers for the profile and the application's record.
    let found =
        unsafe { (api.find_application_by_name)(session.handle, full.as_mut_ptr(), &mut profile, &mut *application) };
    let added = found == EXECUTABLE_NOT_FOUND;
    if added && wanted.read_only {
        return Ok(Done { added, before: 0, now: 0, cache_dir: None, cache_unlimited: false, cache_written: false });
    }
    if added {
        let mut ours = text(PROFILE).expect("a short name");
        // SAFETY: the session, a terminated string and an out pointer.
        let status = unsafe { (api.find_profile_by_name)(session.handle, ours.as_mut_ptr(), &mut profile) };
        if status == PROFILE_NOT_FOUND {
            let mut made = zeroed::<Profile>();
            made.version = crate::reflex::version::<Profile>();
            made.name = *ours;
            // SAFETY: the session, the profile's description and an out pointer.
            ok(unsafe { (api.create_profile)(session.handle, &mut *made, &mut profile) }, "NvAPI_DRS_CreateProfile")?;
        } else {
            ok(status, "NvAPI_DRS_FindProfileByName")?;
        }
        let mut application = zeroed::<Application>();
        application.version = crate::reflex::version::<Application>();
        application.name = *name;
        // SAFETY: the session, the profile and the application's record.
        ok(
            unsafe { (api.create_application)(session.handle, profile, &mut *application) },
            "NvAPI_DRS_CreateApplication",
        )?;
    } else {
        ok(found, "NvAPI_DRS_FindApplicationByName")?;
    }

    let mut setting = zeroed::<Setting>();
    setting.version = crate::reflex::version::<Setting>();
    // SAFETY: the session, the profile and an out structure.
    let status = unsafe { (api.get_setting)(session.handle, profile, SETTING, &mut *setting) };
    let before = match status {
        0 if setting.kind == 0 => setting.current.dword,
        0 => return Err(format!("the setting is of type {}, not a DWORD", setting.kind).into()),
        SETTING_NOT_FOUND => 0,
        _ => return Err(Refused { why: format!("NvAPI_DRS_GetSetting: status {status}"), status }),
    };
    // Hotwire: the cache settings as they are.
    let mut cache_dir = {
        let mut setting = zeroed::<Setting>();
        setting.version = crate::reflex::version::<Setting>();
        // SAFETY: the session, the profile and an out structure.
        let status = unsafe { (api.get_setting)(session.handle, profile, CACHE_PATH, &mut *setting) };
        if status == 0 && setting.kind == WSTRING { setting.current.text() } else { None }
    };
    let cache_max = {
        let mut setting = zeroed::<Setting>();
        setting.version = crate::reflex::version::<Setting>();
        // SAFETY: the session, the profile and an out structure.
        let status = unsafe { (api.get_setting)(session.handle, profile, CACHE_MAX, &mut *setting) };
        (status == 0 && setting.kind == DWORD).then_some(setting.current.dword)
    };
    let mut cache_unlimited = cache_max.is_some_and(|max| max == CACHE_UNLIMITED || max >= 4096);
    if wanted.read_only {
        return Ok(Done { added, before, now: before, cache_dir, cache_unlimited, cache_written: false });
    }

    let set = |id: u32, kind: u32, fill: &dyn Fn(&mut Value) -> bool| -> Result<(), Refused> {
        let mut setting = zeroed::<Setting>();
        setting.version = crate::reflex::version::<Setting>();
        setting.id = id;
        setting.kind = kind;
        if !fill(&mut setting.current) {
            return Err(format!("setting {id:#010x}: the value does not fit").into());
        }
        // SAFETY: the session, the profile and the setting.
        ok(unsafe { (api.set_setting)(session.handle, profile, &mut *setting) }, "NvAPI_DRS_SetSetting")
    };
    // Hotwire: raised to the size wanted, never OR-ed, never lowered.
    let now = before.max(wanted.heap);
    if now != before {
        set(SETTING, DWORD, &|v: &mut Value| {
            v.dword = now;
            true
        })?;
    }
    let mut cache_written = false;
    if wanted.isolate_cache {
        if let Some(dir) = isolated_cache_dir() {
            let same = cache_dir.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(&dir));
            if !same && std::fs::create_dir_all(&dir).is_ok() {
                set(CACHE_PATH, WSTRING, &|v: &mut Value| v.set_text(&dir))?;
                cache_dir = Some(dir);
                cache_written = true;
            }
            if !cache_unlimited {
                set(CACHE_MAX, DWORD, &|v: &mut Value| {
                    v.dword = CACHE_UNLIMITED;
                    true
                })?;
                cache_unlimited = true;
                cache_written = true;
            }
        }
    }
    if added || now != before || cache_written {
        // SAFETY: the session.
        ok(unsafe { (api.save_settings)(session.handle) }, "NvAPI_DRS_SaveSettings")?;
    }
    Ok(Done { added, before, now, cache_dir, cache_unlimited, cache_written })
}

/// What [`ensure`] found or did.
pub enum Outcome {
    /// No NVAPI driver settings here (Wine, another card's driver): why.
    NotHere(String),
    /// The bit was in the profile already: the setting's value.
    Set(u32),
    /// Hotwire: read only (`--status`): what the profile has.
    Read(Done),
    /// The bit was written.
    Written(Done),
    /// A step failed: why, and whether it was refused for want of
    /// administrator rights.
    Refused { why: String, needs_administrator: bool },
}

/// Has the bit in this program's profile (the module's comment), saying
/// what was found or done.
pub fn ensure() -> Outcome {
    ensure_with(Wanted::default())
}

/// Hotwire: [`ensure`] with what to have in the profile.
pub fn ensure_with(wanted: Wanted) -> Outcome {
    // GPU unit tests can create a real host. Keep the test executable out
    // of the driver's settings database (hodenbaer #1496, 15fe5a33).
    if cfg!(test) {
        return Outcome::NotHere("driver profile changes disabled in GPU tests".to_owned());
    }
    if crate::host::on_wine() {
        return Outcome::NotHere("under Wine, whose driver has no settings database".to_owned());
    }
    let api = match load() {
        Ok(api) => api,
        Err(why) => return Outcome::NotHere(why),
    };
    match write(&api, wanted) {
        Ok(done) if wanted.read_only => Outcome::Read(done),
        Ok(done) if !done.added && done.before == done.now && !done.cache_written => Outcome::Set(done.now),
        Ok(done) => Outcome::Written(done),
        Err(Refused { why, status }) => Outcome::Refused { why, needs_administrator: status == INVALID_USER_PRIVILEGE },
    }
}

#[test]
fn gpu_tests_leave_the_driver_profile_alone() {
    assert!(matches!(ensure(), Outcome::NotHere(why) if why == "driver profile changes disabled in GPU tests"));
}

/// Before the host device is made: the setting is in this program's driver
/// profile from here on (the module's comment). What was found or done is
/// said in one line; a failure leaves the steps to the user.
pub(crate) fn apply() {
    let setting = format_args!("{SETTING:#010x}");
    match ensure() {
        Outcome::NotHere(why) => tracing::debug!(why, "NVIDIA driver profile: nothing set, no NVAPI driver settings here"),
        Outcome::Set(now) => {
            tracing::info!(%setting, value = format_args!("{now:#010x}"), "NVIDIA driver profile: the shader heap setting is set");
        }
        Outcome::Read(_) => {}
        Outcome::Written(Done { added, before, now, .. }) => tracing::info!(
            %setting,
            before = format_args!("{before:#010x}"),
            now = format_args!("{now:#010x}"),
            program_added_to_profile = added.then_some(PROFILE),
            "NVIDIA driver profile: the shader heap setting was written for this program; the driver may have read \
             the profile before this, the next start has it for certain"
        ),
        Outcome::Refused { why, needs_administrator: true } => tracing::warn!(
            %setting,
            bit = format_args!("{BIT:#010x}"),
            why,
            "NVIDIA driver profile: the shader heap setting is not set, and writing it needs administrator rights: \
             run `vodka-continued.exe nvprofile` as administrator once, or set \
             it by hand in this program's profile (NVIDIA Profile Inspector)"
        ),
        Outcome::Refused { why, needs_administrator: false } => tracing::warn!(
            %setting,
            bit = format_args!("{BIT:#010x}"),
            why,
            "NVIDIA driver profile: the shader heap setting could not be written; set it by hand in this program's \
             profile (NVIDIA Profile Inspector)"
        ),
    }
}

/// `vodka-continued.exe nvprofile`: [`ensure`], said in one line on standard output. The
/// exit code: 0 the setting is set (now or before), 1 a step failed, 2 the
/// write needs administrator rights, 3 nothing to do here (no NVIDIA
/// driver settings).
pub fn command() -> i32 {
    command_with(Wanted::default(), false)
}

/// Hotwire: `hotwire-core.exe nvprofile [--heap-mb 1024|2048] [--isolate-cache] [--status]`.
/// `--status` prints one line for the launcher and writes nothing:
/// `hotwire-nvprofile heap_mib=1024 cache=<folder or -> unlimited=0|1 in_profile=0|1`.
pub fn command_with(wanted: Wanted, status: bool) -> i32 {
    if status {
        let read = Wanted { read_only: true, ..wanted };
        return match ensure_with(read) {
            Outcome::NotHere(why) => {
                println!("hotwire-nvprofile not_here ({why})");
                3
            }
            Outcome::Set(now) => {
                println!("hotwire-nvprofile heap_mib={} cache=- unlimited=0 in_profile=1", heap_mib(now));
                0
            }
            Outcome::Read(done) | Outcome::Written(done) => {
                println!(
                    "hotwire-nvprofile heap_mib={} cache={} unlimited={} in_profile={}",
                    heap_mib(done.now),
                    done.cache_dir.as_deref().unwrap_or("-"),
                    u8::from(done.cache_unlimited),
                    u8::from(!done.added)
                );
                0
            }
            Outcome::Refused { why, .. } => {
                println!("hotwire-nvprofile refused ({why})");
                1
            }
        };
    }
    let path = std::env::current_exe().map_or_else(|_| "this program".to_owned(), |p| p.display().to_string());
    match ensure_with(wanted) {
        Outcome::Read(_) => 0,
        Outcome::NotHere(why) => {
            println!("NVIDIA driver profile: nothing to set here ({why})");
            3
        }
        Outcome::Set(now) => {
            println!("NVIDIA driver profile: the shader heap setting is set for {path} ({SETTING:#010x} = {now:#010x})");
            0
        }
        Outcome::Written(Done { added, before, now, cache_dir, cache_written, .. }) => {
            let profile = if added { format!(" in profile \"{PROFILE}\", the program added to it") } else { String::new() };
            println!(
                "NVIDIA driver profile: the shader heap setting written for {path}{profile} ({SETTING:#010x}: \
                 {before:#010x} -> {now:#010x})"
            );
            if cache_written {
                println!("NVIDIA driver profile: shader cache in {} with no size limit", cache_dir.as_deref().unwrap_or("-"));
            }
            0
        }
        Outcome::Refused { why, needs_administrator } => {
            if needs_administrator {
                println!("NVIDIA driver profile: writing the shader heap setting needs administrator rights ({why})");
                2
            } else {
                println!("NVIDIA driver profile: the shader heap setting could not be written ({why})");
                1
            }
        }
    }
}
