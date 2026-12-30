//! Fast Lighting's forms of the ray tracing replacements (`larp_gpu::hotwire_fast`,
//! `shaders/fast-lighting`), which `build.rs` compiled: the same programs, their rays
//! ending early. In the program and not in `shader-replace`, as `op98.rs` says.

use larp_hle::modules::d3d12x::shader_replace::{FastRays, set_fast_rays};

macro_rules! program {
    ($name:literal) => {
        include_bytes!(concat!(env!("HOTWIRE_FAST_RAYS_DIR"), "/", $name, ".dxil")).as_slice()
    };
}

/// Those of `FAST_RAYS` in `build.rs`, by the hash that names them.
static PROGRAMS: FastRays = &[
    (0xa74a_0746_279f_960d, program!("a74a0746279f960d"), None),
    (0xb58e_b3ca_6ee4_6427, program!("b58eb3ca6ee46427"), None),
    (0x5f13_c955_0dc4_ab39, program!("5f13c9550dc4ab39"), None),
    (0xf607_780a_a8e5_02d0, program!("f607780aa8e502d0"), None),
    (0xaeb9_3e08_8825_0bd3, program!("aeb93e0888250bd3"), None),
    (0x3592_426e_3e91_42d8, program!("3592426e3e9142d8"), None),
    (0x0f93_82de_7390_1605, program!("0f9382de73901605"), None),
    (0xca91_c139_2fd0_98a4, program!("ca91c1392fd098a4"), None),
    (0xf76a_be01_1ea6_78b3, program!("f76abe011ea678b3"), None),
    (0xd5f6_125b_5272_3fc9, program!("d5f6125b52723fc9"), None),
    (0x9ac4_b1d1_24bf_5473, program!("9ac4b1d124bf5473"), None),
    (0xf22a_76fc_b967_ee59, program!("f22a76fcb967ee59"), None),
    (0x3adb_6fc8_6da1_1a5b, program!("3adb6fc86da11a5b"), None),
    (0x306e_8053_bb5c_7b83, program!("306e8053bb5c7b83"), None),
    (0xbe59_cd59_3738_e557, program!("be59cd593738e557"), None),
    (0x08e5_0a38_1bf0_a55d, program!("08e50a381bf0a55d"), Some(program!("08e50a381bf0a55d.op98"))),
    (0x0fa0_a1fc_b90a_8d21, program!("0fa0a1fcb90a8d21"), Some(program!("0fa0a1fcb90a8d21.op98"))),
    (0x381e_f164_94cc_782d, program!("381ef16494cc782d"), Some(program!("381ef16494cc782d.op98"))),
    (0x41d9_4341_5588_0e8a, program!("41d9434155880e8a"), Some(program!("41d9434155880e8a.op98"))),
    (0x6d7f_e774_5ab9_c6d8, program!("6d7fe7745ab9c6d8"), Some(program!("6d7fe7745ab9c6d8.op98"))),
    (0x8e5d_070d_8d47_93ea, program!("8e5d070d8d4793ea"), Some(program!("8e5d070d8d4793ea.op98"))),
    (0x3d12_1c93_c7f9_a057, program!("3d121c93c7f9a057"), None),
    (0x36f0_4a4e_d0ad_1d9b, program!("36f04a4ed0ad1d9b"), None),
];

/// Before the replacements' folder is opened.
pub fn register() {
    set_fast_rays(PROGRAMS);
}
